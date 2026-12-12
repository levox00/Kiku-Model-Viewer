//! The window consumes the most recent worker frame. It never owns the model,
//! camera or HTTP session, so closing a service window can leave them running.
use crate::controls::Controls;
use eframe::egui::{self, ColorImage, Context, TextureHandle, TextureOptions, ViewportCommand};
use serde_json::{json, Value};
use std::sync::{mpsc::Sender, Arc, Mutex};
use std::time::Duration;

const EDGE: usize = 768;

#[derive(Default)]
pub struct Panel {
    pub state: Value,
    pub pixels: Option<Vec<u8>>,
    pub error: Option<String>,
    pub close: bool,
}

fn title(state: &Value) -> String {
    let name = state["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("Model viewer");
    let session = state["session"].as_str().unwrap_or("default");
    let camera = if state["camera"]["active"] == true {
        " [CAM]"
    } else {
        ""
    };
    format!("{} · {name} · {session}{camera}", crate::brand())
}

struct Window {
    panel: Arc<Mutex<Panel>>,
    tx: Sender<Value>,
    controls: Controls,
    texture: Option<TextureHandle>,
    model: String,
    title: String,
    observer: bool,
    closing: bool,
}

impl Window {
    fn finish(&mut self, ctx: &Context) {
        self.closing = true;
        // eframe processes Close on the next input pass. Hiding before it has
        // acknowledged the request suppresses that pass on Windows.
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        ctx.request_repaint();
    }

    fn display(&mut self, ctx: &Context, bytes: Vec<u8>) {
        let image = ColorImage::from_rgba_premultiplied([EDGE, EDGE], &bytes);
        if let Some(texture) = &mut self.texture {
            texture.set(image, TextureOptions::LINEAR);
        } else {
            self.texture = Some(ctx.load_texture("model", image, TextureOptions::LINEAR));
        }
    }
}

impl eframe::App for Window {
    fn raw_input_hook(&mut self, _: &Context, input: &mut egui::RawInput) {
        // In observer mode the API is the only control surface. Keep native
        // viewport close events intact, but do not open dialogs or apply keys.
        if self.observer {
            input.events.clear();
        }
    }

    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let requested = ctx.input(|i| i.viewport().close_requested());
        let (state, pixels, error, close) = {
            let mut panel = self.panel.lock().unwrap_or_else(|e| e.into_inner());
            (
                panel.state.clone(),
                panel.pixels.take(),
                panel.error.clone(),
                panel.close,
            )
        };
        // A close initiated by the worker must not be echoed back as an X
        // click. The same applies to a second egui pass during shutdown.
        if close || self.closing || requested {
            if requested && !close && !self.closing {
                let command = if state["service"] == true {
                    json!({"op":"window","visible":false})
                } else {
                    json!({"op":"close"})
                };
                let _ = self.tx.send(command);
            }
            self.finish(ctx);
            return;
        }

        let next = title(&state);
        if next != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(next.clone()));
            self.title = next;
        }
        let model = state["modelId"].as_str().unwrap_or_default();
        if model != self.model {
            self.texture = None;
            self.model = model.to_owned();
        }
        let fresh = pixels.is_some();
        let mut notice = error.as_deref();
        if let Some(bytes) = pixels {
            if bytes.len() == EDGE * EDGE * 4 {
                self.display(ctx, bytes);
            } else {
                notice = Some("Invalid preview frame size");
            }
        }
        if self.observer && notice.is_none() {
            notice = Some("Observer mode · API controls only");
        }
        let texture = self.texture.as_ref().map(TextureHandle::id);
        let actions = self.controls.show(ctx, &state, texture, notice);
        if !self.observer && !actions.is_empty() {
            // A native file picker may have been open while the worker stopped.
            if self.panel.lock().unwrap_or_else(|e| e.into_inner()).close {
                self.finish(ctx);
                return;
            }
            for mut action in actions {
                if action["op"] == "save" {
                    let Some(path) = rfd::FileDialog::new()
                        .set_file_name("kiku.png")
                        .add_filter("PNG", &["png"])
                        .save_file()
                    else {
                        continue;
                    };
                    action["path"] = json!(path);
                    action["modelId"] = state["modelId"].clone();
                }
                if self.tx.send(action).is_err() {
                    self.finish(ctx);
                    return;
                }
            }
        }
        let active =
            fresh || state["playback"]["playing"] == true || state["camera"]["active"] == true;
        ctx.request_repaint_after(Duration::from_millis(if active { 15 } else { 45 }));
    }
}

/// Run on the main thread. A service may call this again after the user reopens the viewer.
pub fn run(panel: Arc<Mutex<Panel>>, tx: Sender<Value>) -> anyhow::Result<()> {
    let (title, observer) = {
        let shared = panel
            .lock()
            .map_err(|_| anyhow::anyhow!("Viewer state unavailable"))?;
        if shared.close {
            return Ok(());
        }
        (title(&shared.state), shared.state["observer"] == true)
    };
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title.clone())
            .with_icon(icon)
            .with_active(!observer)
            .with_inner_size([1160.0, 800.0])
            .with_min_inner_size([850.0, 560.0]),
        renderer: eframe::Renderer::Glow,
        run_and_return: true,
        persist_window: false,
        ..Default::default()
    };
    let window = Window {
        panel,
        tx,
        controls: Controls::default(),
        texture: None,
        model: String::new(),
        title,
        observer,
        closing: false,
    };
    eframe::run_native(
        crate::brand(),
        options,
        Box::new(move |_| Ok(Box::new(window))),
    )
    .map_err(|e| anyhow::anyhow!("Cannot run viewer window: {e}"))
}
