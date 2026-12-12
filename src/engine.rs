use crate::{
    camera::Camera,
    panel::Panel,
    playback::Playback,
    scene::{Gpu, Scene},
    transport::{self, Request},
};
use anyhow::{anyhow, bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::ImageEncoder;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

pub type Window = Arc<Mutex<Panel>>;
pub struct Options {
    pub model: Option<PathBuf>,
    pub session: String,
    pub service: bool,
    pub observer: bool,
    pub port: u16,
    pub pipe: bool,
}

fn local_path(input: &Path) -> Result<PathBuf> {
    let s = input.to_string_lossy();
    ensure!(
        !s.starts_with(r"\\") && !s.starts_with("//"),
        "Only local paths are accepted"
    );
    let path = fs::canonicalize(input)?;
    ensure!(
        !path
            .to_string_lossy()
            .to_ascii_lowercase()
            .starts_with(r"\\?\unc\"),
        "Expected a local model"
    );
    ensure!(
        path.is_file() && path.to_string_lossy().ends_with(".model3.json"),
        "Select a .model3.json"
    );
    Ok(path)
}
fn boolean(req: &Value, key: &str, default: bool) -> Result<bool> {
    req.get(key)
        .map(|v| {
            v.as_bool()
                .with_context(|| format!("{key} must be a boolean"))
        })
        .unwrap_or(Ok(default))
}
fn number(req: &Value, key: &str, default: u32, min: u32, max: u32) -> Result<u32> {
    let value = match req.get(key) {
        None => return Ok(default),
        Some(v) => v.as_u64().context("Expected an unsigned integer")?,
    };
    ensure!(
        (min as u64..=max as u64).contains(&value),
        "{key} outside {min}..{max}"
    );
    Ok(value as u32)
}
fn png(mut pixels: Vec<u8>, width: u32, height: u32, transparent: bool) -> Result<Vec<u8>> {
    if transparent {
        for pixel in pixels.chunks_exact_mut(4) {
            let a = pixel[3] as u32;
            if a > 0 && a < 255 {
                for channel in &mut pixel[..3] {
                    *channel = ((*channel as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
    }
    let mut encoded = Vec::new();
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    PngEncoder::new_with_quality(&mut encoded, CompressionType::Fast, FilterType::Sub)
        .write_image(&pixels, width, height, image::ExtendedColorType::Rgba8)?;
    Ok(encoded)
}
fn inspect(model: &Scene, req: &Value) -> Result<Value> {
    let section = req
        .get("section")
        .map(|v| v.as_str().context("Invalid section"))
        .transpose()?
        .unwrap_or("all");
    ensure!(
        matches!(
            section,
            "all" | "parameters" | "drawables" | "actions" | "parts"
        ),
        "Invalid section"
    );
    let offset = number(req, "offset", 0, 0, i32::MAX as u32)? as usize;
    let limit = number(req, "limit", 60, 1, 250)? as usize;
    let filter = req["filter"].as_str().unwrap_or("").to_lowercase();
    let mut result = json!({"modelId":model.id,"parts":model.parts()});
    if matches!(section, "all" | "actions") {
        result["actions"] = model.play.info()
    }
    for key in ["parameters", "drawables"] {
        if section != "all" && section != key {
            continue;
        }
        let mut rows = if key == "parameters" {
            model.params.as_array().unwrap().clone()
        } else {
            model.drawables()
        };
        rows.retain(|row| {
            row["id"]
                .as_str()
                .unwrap_or("")
                .to_lowercase()
                .contains(&filter)
        });
        if key == "parameters" {
            for row in &mut rows {
                if let Some(value) = row["id"].as_str().and_then(|k| model.values.get(k)) {
                    row["value"] = json!(value);
                }
            }
        }
        result[format!("{key}Total")] = json!(rows.len());
        result[key] = Value::Array(rows.into_iter().skip(offset).take(limit).collect());
    }
    Ok(result)
}
fn replay(model: &mut Scene, gpu: &mut Gpu, req: &Value) -> Result<Value> {
    let input = req["frames"].as_array().context("Expected frames")?;
    ensure!((1..=120).contains(&input.len()), "Expected 1..120 frames");
    let hashes = boolean(req, "hashes", false)?;
    let mut next = Playback::new(&model.path, &model.params)?;
    if model.play.status()["physics"] == true {
        next.command(&json!({"op":"playback","physics":true}))?;
    }
    // Validate the entire sequence without changing the model.
    let mut poses = vec![];
    for frame in input {
        let values = frame["values"]
            .as_object()
            .context("Expected frame values")?;
        let dt = frame
            .get("dt")
            .map(|v| v.as_f64().context("Invalid dt"))
            .transpose()?
            .unwrap_or(0.);
        ensure!((0.0..=1.0).contains(&dt), "Expected dt in 0..1");
        if !values.is_empty() {
            next.command(&json!({"op":"pose","values":values}))?;
        }
        poses.push(next.step(dt as f32));
    }
    let mut results = Vec::new();
    for (index, values) in poses.into_iter().enumerate() {
        let mut row = json!({"index":index,"values":values});
        if hashes {
            model.apply(&values)?;
            let bytes = png(model.pixels(gpu, 768, 768, false)?, 768, 768, false)?;
            row["sha256"] = json!(format!("{:x}", Sha256::digest(&bytes)));
        }
        results.push(row);
    }
    model.play = next;
    model.update(0.)?;
    Ok(json!({"modelId":model.id,"frames":results}))
}

struct Engine {
    opt: Options,
    server: transport::Server,
    gpu: Gpu,
    model: Option<Scene>,
    root: Option<PathBuf>,
    camera: Option<Camera>,
    camera_due: Instant,
    camera_dirty: bool,
    camera_error: Option<String>,
    panel: Option<Window>,
    windows: mpsc::Sender<Window>,
    dirty: bool,
    refresh: bool,
    exit: bool,
}
impl Engine {
    fn status(&self) -> Value {
        let mut state = json!({"app":crate::brand(),"version":1,"runtime":"rust","developmentOnly":true,
            "session":self.opt.session,"pid":std::process::id(),"port":self.server.port,"observer":self.opt.observer,
            "service":self.opt.service,"visible":self.panel.is_some(),"backend":self.gpu.adapter,
            "width":768,"height":768,"modelId":"","name":"","parameters":[],"values":{},
            "camera":{"device":"OBS Virtual Camera","active":self.camera.is_some(),"frames":self.camera.as_ref().map_or(0,Camera::frames),
            "width":1280,"height":720,"fps":30,"error":self.camera_error}});
        if let Some(model) = &self.model {
            let path = model.path.to_string_lossy();
            let extra = json!({"modelId":model.id,"name":model.name,"path":path.strip_prefix(r"\\?\").unwrap_or(&path),
                "drawables":model.count(),"parameters":model.params,"values":model.values,"playback":model.play.status(),
                "actions":model.play.info(),"view":model.view,"layers":{"hidden":model.hidden}});
            state
                .as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
        }
        state
    }

    fn show(&mut self, visible: bool) -> Result<()> {
        if visible == self.panel.is_some() {
            return Ok(());
        }
        if visible {
            let p = Arc::new(Mutex::new(Panel::default()));
            self.panel = Some(p.clone());
            self.dirty = true;
            self.repaint()?;
            self.windows
                .send(p)
                .map_err(|_| anyhow!("Window loop closed"))?;
        } else if let Some(p) = self.panel.take() {
            p.lock().unwrap().close = true;
        }
        Ok(())
    }
    fn repaint(&mut self) -> Result<()> {
        if let Some(panel) = self.panel.as_ref() {
            let image = if self.dirty {
                self.model
                    .as_mut()
                    .map(|m| m.pixels(&mut self.gpu, 768, 768, true))
                    .transpose()?
            } else {
                None
            };
            let mut p = panel.lock().unwrap();
            p.state = self.status();
            if image.is_some() {
                p.pixels = image;
            }
        }
        self.dirty = false;
        self.refresh = false;
        Ok(())
    }
    fn invalidate(&mut self) {
        self.dirty = true;
        self.camera_dirty = true;
    }
    fn load(&mut self, path: &Path, local: bool) -> Result<()> {
        let path = local_path(path)?;
        if !local {
            ensure!(
                self.root.as_ref().is_some_and(|p| path.starts_with(p)),
                "Outside the initial model folder"
            )
        }
        let mut model = Scene::open(&path, &self.gpu)?;
        // Confirm that both parsing and drawing succeed before replacing a live session.
        model.pixels(&mut self.gpu, 128, 128, true)?;
        self.camera = None;
        self.camera_error = None;
        if local {
            self.root = path.parent().map(Path::to_owned);
        }
        self.model = Some(model);
        self.invalidate();
        Ok(())
    }
    fn command(&mut self, req: &Value, local: bool) -> Result<Value> {
        let op = req["op"].as_str().context("Expected an operation")?;
        if let Some(id) = req.get("modelId") {
            ensure!(
                id.as_str()
                    .is_some_and(|id| self.model.as_ref().is_some_and(|m| m.id == id)),
                "Model changed. Check modelId"
            );
        }
        match op {
            "status" => return Ok(self.status()),
            "close" => {
                self.camera = None;
                self.exit = true;
                self.show(false)?;
            }
            "window" => {
                ensure!(self.opt.service, "Window switching requires --service");
                self.show(req["visible"].as_bool().context("Expected visible")?)?;
            }
            "load" | "open" => {
                ensure!(local || op == "open", "Use open for local API requests");
                self.load(
                    Path::new(req["path"].as_str().context("Expected path")?),
                    local,
                )?;
            }
            "camera" => {
                let enabled = req["enabled"].as_bool().context("Expected enabled")?;
                if enabled && self.camera.is_none() {
                    ensure!(
                        req.get("modelId").is_some(),
                        "Confirm modelId to start the camera"
                    );
                    let mut cam = Camera::open()?;
                    let rgba = self.model.as_mut().context("No active model")?.pixels(
                        &mut self.gpu,
                        1280,
                        720,
                        false,
                    )?;
                    cam.publish(Some(&rgba))?;
                    self.camera = Some(cam);
                    self.camera_dirty = false;
                    self.camera_due = Instant::now() + Duration::from_secs_f64(1. / 30.);
                } else if !enabled {
                    self.camera = None;
                }
                self.camera_error = None;
                self.refresh = true;
            }
            _ => {
                let model = self.model.as_mut().context("Open a model first")?;
                match op {
                    "inspect" => return inspect(model, req),
                    "frame" | "capture" | "save" => {
                        ensure!(
                            !boolean(req, "window", false)?,
                            "Use frame for model-only output; window capture is unavailable"
                        );
                        ensure!(op != "save" || local, "Only the desktop can save to disk");
                        let size = if op == "frame" { 512 } else { 768 };
                        let w = number(req, "width", size, 64, 1280)?;
                        let h = number(req, "height", size, 64, 1280)?;
                        let alpha = boolean(req, "transparent", op == "save")?;
                        let bytes = png(model.pixels(&mut self.gpu, w, h, alpha)?, w, h, alpha)?;
                        if op == "save" {
                            let path = req["path"].as_str().context("Select a PNG path")?;
                            fs::File::create_new(path)?.write_all(&bytes)?;
                            return Ok(Value::Null);
                        }
                        return Ok(
                            json!({"png":STANDARD.encode(&bytes),"width":w,"height":h,"transparent":alpha,
                            "modelId":model.id,"sha256":format!("{:x}",Sha256::digest(&bytes))}),
                        );
                    }
                    "view" => model.view.edit(req)?,
                    "layers" => {
                        ensure!(
                            req.get("selected").is_none(),
                            "Selection overlays are not supported"
                        );
                        model.hide(serde_json::from_value(req["hidden"].clone())?)?;
                    }
                    "replay" => {
                        let result = replay(model, &mut self.gpu, req);
                        if result.is_err() {
                            model.update(0.)?;
                        }
                        self.invalidate();
                        return result;
                    }
                    "pose" | "track" | "expression" | "hotkey" | "motion" | "audio"
                    | "playback" | "reset" | "stop" => {
                        model.play.command(req)?;
                        model.update(0.)?;
                    }
                    _ => bail!("Unknown operation"),
                }
                self.invalidate();
            }
        }
        Ok(self.status())
    }
    fn publish(&mut self) -> Result<()> {
        let now = Instant::now();
        if let Some(cam) = &mut self.camera {
            if now >= self.camera_due {
                if self.camera_dirty {
                    let bytes = self.model.as_mut().context("Model closed")?.pixels(
                        &mut self.gpu,
                        1280,
                        720,
                        false,
                    )?;
                    cam.publish(Some(&bytes))?;
                    self.camera_dirty = false;
                } else {
                    cam.publish(None)?;
                }
                if cam.frames() % 15 == 0 {
                    self.refresh = true;
                }
                let step = Duration::from_secs_f64(1. / 30.);
                self.camera_due += step;
                if self.camera_due <= now {
                    self.camera_due = now + step;
                }
            }
        }
        Ok(())
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.camera = None;
        let _ = self.show(false);
    }
}

pub fn run(
    opt: Options,
    windows: mpsc::Sender<Window>,
    actions: mpsc::Receiver<Value>,
) -> Result<()> {
    let (api, rx) = mpsc::channel::<Request>();
    let gpu = Gpu::new()?;
    let model = opt.model.clone();
    let server = transport::serve(&opt.session, opt.port, api.clone())?;
    let mut e = Engine {
        opt,
        server,
        gpu,
        model: None,
        root: None,
        camera: None,
        camera_due: Instant::now(),
        camera_dirty: false,
        camera_error: None,
        panel: None,
        windows,
        dirty: true,
        refresh: true,
        exit: false,
    };
    if let Some(path) = model {
        e.load(&path, true)?;
    }
    e.show(!e.opt.service)?;
    if e.opt.pipe {
        std::thread::Builder::new()
            .name("studio".into())
            .spawn(move || transport::studio_pipe(api))?;
    }
    let mut previous = Instant::now();
    let mut frame = previous;
    while !e.exit {
        let now = Instant::now();
        let running = e.model.as_ref().is_some_and(|m| m.play.running());
        if !running {
            previous = now;
        }
        if running && now >= frame {
            let dt = now.duration_since(previous).as_secs_f32().min(0.1);
            previous = now;
            e.model.as_mut().unwrap().update(dt)?;
            e.invalidate();
            frame = now + Duration::from_secs_f64(1. / 30.);
        }
        for req in actions.try_iter().take(32) {
            if e.opt.observer && !matches!(req["op"].as_str(), Some("window" | "close")) {
                continue;
            }
            let error = e.command(&req, true).err().map(|err| err.to_string());
            if let Some(p) = &e.panel {
                p.lock().unwrap().error = error;
            }
        }
        if e.exit {
            break;
        }
        if let Err(err) = e.publish() {
            e.camera = None;
            e.camera_error = Some(err.to_string());
            e.refresh = true;
        }
        if e.dirty || e.refresh {
            e.repaint()?;
        }
        let mut sleep = if e.panel.is_some() {
            Duration::from_millis(12)
        } else {
            Duration::from_millis(100)
        };
        if e.camera.is_some() {
            sleep = sleep.min(e.camera_due.saturating_duration_since(Instant::now()));
        }
        if e.model.as_ref().is_some_and(|m| m.play.running()) {
            sleep = sleep.min(frame.saturating_duration_since(Instant::now()));
        }
        if let Ok(request) = rx.recv_timeout(sleep) {
            if !running {
                previous = Instant::now();
            }
            let result = e.command(&request.body, false);
            let _ = request.reply.send(result);
        }
    }
    Ok(())
}
