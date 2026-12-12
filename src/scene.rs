use crate::playback::Playback;
use anyhow::{bail, ensure, Context, Result};
use mocari::{
    assets::{load_model_runtime_from_source, RuntimeModel},
    core::Matrix44,
    render::wgpu::{WgpuLive2dRenderer, WgpuModelRenderer, WgpuTexture},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub zoom: f32,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub mirror: bool,
    pub grid: bool,
    pub background: String,
}
impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 1.,
            x: 0.,
            y: 0.,
            rotation: 0.,
            mirror: false,
            grid: true,
            background: "#23252B".into(),
        }
    }
}
impl View {
    pub fn edit(&mut self, req: &Value) -> Result<()> {
        let fit = req
            .get("fit")
            .map(|v| v.as_bool().context("fit must be boolean"))
            .transpose()?
            .unwrap_or(false);
        let mut next = if fit {
            Self {
                grid: self.grid,
                background: self.background.clone(),
                ..Self::default()
            }
        } else {
            self.clone()
        };
        let mut data = serde_json::to_value(&next)?;
        for (k, v) in req.as_object().context("view object")? {
            if !matches!(k.as_str(), "modelId" | "op" | "fit") {
                data[k] = v.clone();
            }
        }
        next = serde_json::from_value(data)?;
        ensure!(
            (0.1..=12.).contains(&next.zoom)
                && next.x.abs() <= 32768.
                && next.y.abs() <= 32768.
                && next.rotation.abs() <= 360.,
            "Invalid view transform"
        );
        ensure!(
            next.background.len() == 7
                && next.background.starts_with('#')
                && next.background[1..].bytes().all(|b| b.is_ascii_hexdigit()),
            "Use #RRGGBB"
        );
        *self = next;
        Ok(())
    }
    fn clear(&self, alpha: bool) -> wgpu::Color {
        if alpha {
            return wgpu::Color::TRANSPARENT;
        }
        let component =
            |i: usize| u8::from_str_radix(&self.background[i..i + 2], 16).unwrap() as f64 / 255.;
        wgpu::Color {
            r: component(1),
            g: component(3),
            b: component(5),
            a: 1.,
        }
    }
    fn matrix(&self, bounds: [f32; 4], w: u32, h: u32) -> Matrix44 {
        let [left, bottom, right, top] = bounds;
        let (w, h) = (w as f32, h as f32);
        let scale = 0.90 * (w / (right - left)).min(h / (top - bottom)) * self.zoom;
        let (s, c) = (-self.rotation.to_radians()).sin_cos();
        let k = if self.mirror { -1.0 } else { 1.0 };
        let (a, b, u, v) = (
            k * c * scale * 2. / w,
            k * s * scale * 2. / h,
            -s * scale * 2. / w,
            c * scale * 2. / h,
        );
        let (cx, cy) = ((left + right) * 0.5, (bottom + top) * 0.5);
        let unit = w.min(h) / 768.;
        let x = 2. * self.x * unit / w - a * cx - u * cy;
        let y = -2. * self.y * unit / h - b * cx - v * cy;
        Matrix44::from_array([a, b, 0., 0., u, v, 0., 0., 0., 0., 1., 0., x, y, 0., 1.])
    }
}

pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    upload: WgpuLive2dRenderer,
    // At most one screen, one camera and one preview readback allocation.
    targets: Vec<Output>,
    pub adapter: String,
}
struct Output {
    w: u32,
    h: u32,
    tex: wgpu::Texture,
    buf: wgpu::Buffer,
    stride: u32,
}
impl Gpu {
    pub fn new() -> Result<Self> {
        let instance = wgpu::Instance::default();
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .context("No suitable graphics adapter")?;
        let info = adapter.get_info();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("Kiku"),
                required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
                ..Default::default()
            }))?;
        let upload = WgpuLive2dRenderer::new(&device, FORMAT);
        Ok(Self {
            device,
            queue,
            upload,
            targets: Vec::new(),
            adapter: format!("{:?}", info.backend),
        })
    }

    fn target(&mut self, w: u32, h: u32) {
        if let Some(i) = self.targets.iter().position(|o| o.w == w && o.h == h) {
            let recent = self.targets.remove(i);
            self.targets.push(recent);
            return;
        }
        if self.targets.len() >= 3 {
            self.targets.remove(0);
        }
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Model image"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let stride = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Model readback"),
            size: (stride * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        self.targets.push(Output {
            w,
            h,
            tex,
            buf,
            stride,
        });
    }
}

// Read only files from this local export, with a bound on both encoded and decoded sizes.
fn package(path: &Path) -> Result<(RuntimeModel, String)> {
    let dir = path.parent().context("No model folder")?;
    let inputs = Mutex::new((0usize, BTreeMap::new()));
    let source = |file: &Path| -> io::Result<Vec<u8>> {
        let deny = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid or oversized model asset",
            )
        };
        let relative = file.strip_prefix(dir).map_err(|_| deny())?;
        if !relative
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        {
            return Err(deny());
        }
        let resolved = file.canonicalize()?;
        if !resolved.starts_with(dir) || !resolved.is_file() {
            return Err(deny());
        }
        let file_name = relative.to_string_lossy().replace('\\', "/");
        let cap = match resolved
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "moc3" => 128 << 20,
            "png" => 64 << 20,
            "json" => 8 << 20,
            _ => return Err(deny()),
        };
        let mut data = Vec::new();
        use io::Read;
        fs::File::open(resolved)?
            .take(cap + 1)
            .read_to_end(&mut data)?;
        if data.len() as u64 > cap {
            return Err(deny());
        }
        let charge = if data.starts_with(b"\x89PNG\r\n\x1a\n") && data.len() >= 24 {
            let width = u32::from_be_bytes(data[16..20].try_into().unwrap());
            let height = u32::from_be_bytes(data[20..24].try_into().unwrap());
            if width > 8192 || height > 8192 || width == 0 || height == 0 {
                return Err(deny());
            }
            data.len() + (width * height * 4) as usize
        } else {
            data.len()
        };
        let mut inputs = inputs.lock().unwrap();
        inputs.0 += charge;
        if inputs.0 > 640 << 20 || inputs.1.len() > 512 {
            return Err(deny());
        }
        inputs.1.insert(file_name, Sha256::digest(&data));
        Ok(data)
    };
    let loaded = load_model_runtime_from_source(path, &source)?;
    let mut hash = Sha256::new();
    for (name, digest) in inputs.into_inner().unwrap().1 {
        hash.update(name);
        hash.update([0]);
        hash.update(digest);
    }
    Ok((loaded, format!("{:x}", hash.finalize())))
}

pub struct Scene {
    pub path: PathBuf,
    pub id: String,
    pub name: String,
    pub play: Playback,
    pub params: Value,
    pub values: BTreeMap<String, f32>,
    pub view: View,
    pub hidden: Vec<String>,
    loaded: RuntimeModel,
    renderer: WgpuModelRenderer,
    textures: Vec<WgpuTexture>,
    bounds: [f32; 4],
}
impl Scene {
    pub fn open(path: &Path, gpu: &Gpu) -> Result<Self> {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_suffix(".model3.json"))
            .context("Select a .model3.json file")?
            .to_owned();
        let (loaded, id) = package(path)?;
        let runtime = loaded.runtime();
        let params=Value::Array(runtime.parameter_infos().map(|p|json!({
            "id":p.id(),"min":p.minimum(),"max":p.maximum(),"default":p.default(),"value":p.value()
        })).collect());
        let mut play = Playback::new(path, &params)?;
        let values = play.step(0.);
        let (mut l, mut b, mut r, mut t) = (
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        );
        for vertex in runtime
            .meshes()
            .iter()
            .filter(|m| m.opacity() > 0.)
            .flat_map(|m| m.vertices())
        {
            let [x, y] = vertex.position();
            l = l.min(x);
            b = b.min(y);
            r = r.max(x);
            t = t.max(y);
        }
        ensure!(
            r > l && t > b && (r - l).is_finite() && (t - b).is_finite(),
            "Model has no visible mesh bounds"
        );
        let textures = loaded
            .textures()
            .iter()
            .map(|img| {
                gpu.upload.create_rgba8_texture(
                    &gpu.device,
                    &gpu.queue,
                    img.width(),
                    img.height(),
                    img.rgba(),
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let renderer = WgpuModelRenderer::new(&gpu.device, runtime, FORMAT, 768, 768)?;
        let mut scene = Self {
            path: path.to_owned(),
            name,
            id,
            play,
            params,
            values,
            view: View::default(),
            hidden: vec![],
            loaded,
            renderer,
            textures,
            bounds: [l, b, r, t],
        };
        scene.update(0.)?;
        Ok(scene)
    }
    pub fn update(&mut self, dt: f32) -> Result<()> {
        let next = self.play.step(dt);
        self.apply(&next)?;
        self.values = next;
        Ok(())
    }
    pub fn apply(&mut self, values: &BTreeMap<String, f32>) -> Result<()> {
        let rt = self.loaded.runtime_mut();
        for (id, value) in values {
            rt.set_parameter(id, *value);
        }
        rt.update_meshes().context("Could not solve meshes")?;
        Ok(())
    }
    pub fn parts(&self) -> &[String] {
        self.loaded.runtime().part_ids()
    }
    pub fn hide(&mut self, ids: Vec<String>) -> Result<()> {
        ensure!(
            ids.iter().all(|id| self.parts().contains(id)),
            "Use part IDs from inspect.parts"
        );
        let rt = self.loaded.runtime_mut();
        rt.reset_part_opacities();
        for id in &ids {
            rt.set_part_opacity(id, 0.);
        }
        self.hidden = ids;
        self.update(0.)
    }
    pub fn count(&self) -> usize {
        self.loaded.runtime().meshes().len()
    }
    pub fn drawables(&self) -> Vec<Value> {
        let rt = self.loaded.runtime();
        rt.drawable_ids().iter().zip(rt.meshes()).map(|(id,m)|json!({
            "id":id,"opacity":m.opacity(),"visible":m.opacity()>0.,"triangles":m.indices().len()/3,
            "vertices":m.vertices().len(),"texture":m.texture_index()
        })).collect()
    }
    pub fn pixels(&mut self, gpu: &mut Gpu, w: u32, h: u32, alpha: bool) -> Result<Vec<u8>> {
        if !(64..=1280).contains(&w) || !(64..=1280).contains(&h) {
            bail!("Dimensions must be 64..1280")
        }
        gpu.target(w, h);
        let out = gpu.targets.last().unwrap();
        self.renderer.resize(&gpu.device, w, h)?;
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let view = out.tex.create_view(&Default::default());
        self.renderer.render(
            &gpu.queue,
            &mut encoder,
            self.loaded.runtime(),
            &self.textures,
            &self.view.matrix(self.bounds, w, h),
            &view,
            Some(self.view.clear(alpha)),
        )?;
        encoder.copy_texture_to_buffer(
            out.tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &out.buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(out.stride),
                    rows_per_image: None,
                },
            },
            out.tex.size(),
        );
        gpu.queue.submit([encoder.finish()]);
        let slice = out.buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |ok| {
            let _ = tx.send(ok);
        });
        gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
        rx.recv()??;
        let mut data = Vec::with_capacity((w * h * 4) as usize);
        {
            let bytes = slice.get_mapped_range()?;
            for row in bytes.chunks_exact(out.stride as usize) {
                data.extend_from_slice(&row[..(w * 4) as usize]);
            }
        }
        out.buf.unmap();
        Ok(data)
    }
}
