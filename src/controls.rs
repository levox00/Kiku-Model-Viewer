//! Native controls and the viewport share the API's model state. Only UI preferences live here.
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Button, Color32, ComboBox, Context, FontId, Frame, Key, Label,
    Layout, PointerButton, Rect, RichText, Sense, Shape, Stroke, TextureId, Ui,
};
use serde_json::{json, Value};

const CREAM: Color32 = Color32::from_rgb(241, 240, 235);
const CORAL: Color32 = Color32::from_rgb(255, 137, 119);
const MUTED: Color32 = Color32::from_rgb(171, 174, 183);
const INK: Color32 = Color32::from_rgb(24, 25, 28);
const PANEL: Color32 = Color32::from_rgb(41, 43, 48);
const LIVE: Color32 = Color32::from_rgb(126, 222, 181);
const SIZE: f32 = 768.0;

#[derive(Default)]
pub struct Controls {
    filter: String,
    model: String,
    styled: bool,
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn num(v: &Value, fallback: f32) -> f32 {
    v.as_f64().map_or(fallback, |x| x as f32)
}

fn items(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn color(hex: &str) -> Color32 {
    let rgb = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x23252b);
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

// Gerono's lemniscate, rotated by -30 degrees to match the Kiku mark.
fn mark(ui: &Ui, center: egui::Pos2, size: f32) {
    let points = (0..96)
        .map(|i| {
            let t = i as f32 * std::f32::consts::TAU / 96.0;
            let x = 0.385 * t.cos();
            let y = 0.193 * (2.0 * t).sin();
            center + size * vec2(0.866 * x + 0.5 * y, -0.5 * x + 0.866 * y)
        })
        .collect();
    ui.painter()
        .add(Shape::closed_line(points, Stroke::new(size * 0.056, CREAM)));
}

fn primary(label: &str) -> Button<'static> {
    Button::new(RichText::new(label.to_owned()).strong().color(INK))
        .fill(CORAL)
        .stroke(Stroke::NONE)
}

fn open_model(out: &mut Vec<Value>) {
    if let Some(path) = rfd::FileDialog::new()
        .set_title("Open a Live2D model")
        .add_filter("Live2D model", &["model3.json"])
        .pick_file()
    {
        out.push(json!({"op":"load", "path":path.to_string_lossy()}));
    }
}

impl Controls {
    pub fn show(
        &mut self,
        ctx: &Context,
        state: &Value,
        texture: Option<TextureId>,
        error: Option<&str>,
    ) -> Vec<Value> {
        if !self.styled {
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = INK;
            visuals.window_fill = INK;
            visuals.extreme_bg_color = Color32::from_rgb(16, 17, 20);
            visuals.widgets.inactive.bg_fill = PANEL;
            visuals.widgets.inactive.weak_bg_fill = PANEL;
            visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(59, 61, 68);
            visuals.selection.bg_fill = Color32::from_rgb(111, 58, 52);
            visuals.selection.stroke = Stroke::new(1.0_f32, CORAL);
            visuals.override_text_color = Some(CREAM);
            ctx.set_visuals(visuals);
            self.styled = true;
        }
        let id = text(&state["modelId"]);
        if self.model != id {
            self.model = id.to_owned();
            self.filter.clear();
        }
        let mut out = Vec::new();
        egui::SidePanel::right("inspector")
            .exact_width(if ctx.screen_rect().width() < 960.0 { 302.0 } else { 334.0 })
            .resizable(false)
            .frame(Frame::default().fill(INK).inner_margin(16))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(7.0, 7.0);
                ui.spacing_mut().interact_size.y = 25.0;
                ui.spacing_mut().button_padding = vec2(8.0, 4.0);
                header(ui, state, &mut out);
                let camera = &state["camera"];
                let active = camera["active"] == true;
                let label = if active { "Stop OBS Virtual Camera" } else { "Start OBS Virtual Camera" };
                let button = Button::new(RichText::new(label).strong().color(if active { CORAL } else { CREAM }))
                    .min_size(vec2(ui.available_width(), 33.0))
                    .stroke(Stroke::new(1.0_f32, if active { CORAL } else { Color32::from_gray(74) }));
                if ui.add_enabled(active || !id.is_empty(), button)
                    .on_hover_text("Send the model output to the installed OBS Virtual Camera device")
                    .clicked()
                {
                    out.push(if active { json!({"op":"camera", "enabled":false}) }
                        else { json!({"op":"camera", "enabled":true, "modelId":id}) });
                }
                if active {
                    let frames = camera["frames"].as_u64().unwrap_or(0);
                    ui.label(RichText::new(format!("LIVE    ·    {frames} frames sent")).color(LIVE).small());
                }
                if let Some(message) = error.or_else(|| camera["error"].as_str()).filter(|s| !s.is_empty()) {
                    ui.add(Label::new(RichText::new(message).color(CORAL)).truncate()).on_hover_text(message);
                }
                ui.separator();
                if id.is_empty() {
                    ui.label(RichText::new("No model loaded").strong());
                    ui.label(RichText::new("Open a .model3.json file from a local export. Keep its .moc3 file and textures beside it.").color(MUTED));
                } else {
                    transport(ui, state, &mut out);
                    ui.separator();
                    self.parameters(ui, state, &mut out);
                }
            });
        egui::CentralPanel::default()
            .frame(Frame::default().fill(Color32::from_rgb(15, 16, 19)))
            .show(ctx, |ui| {
                if id.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space((ui.available_height() * 0.5 - 100.0).max(0.0));
                        let (rect, _) = ui.allocate_exact_size(vec2(84.0, 84.0), Sense::hover());
                        mark(ui, rect.center(), 84.0);
                        ui.heading(crate::brand());
                        ui.label(RichText::new("Live2D model viewer").color(MUTED));
                        ui.add_space(16.0);
                        if ui
                            .add_sized([168.0, 35.0], primary("Open model…"))
                            .clicked()
                        {
                            open_model(&mut out);
                        }
                    });
                } else {
                    stage(ui, state, texture, &mut out);
                }
            });
        if !id.is_empty() && !ctx.wants_keyboard_input() {
            ctx.input(|i| {
                if i.modifiers.any() {
                    return;
                }
                for (key, action) in [
                    (Key::F, json!({"op":"view","fit":true})),
                    (
                        Key::M,
                        json!({"op":"view","mirror":state["view"]["mirror"] != true}),
                    ),
                    (Key::R, json!({"op":"reset"})),
                    (Key::S, json!({"op":"save"})),
                    (Key::Space, play(state)),
                ] {
                    if i.key_pressed(key) {
                        out.push(action);
                    }
                }
            });
        }
        out
    }

    fn parameters(&mut self, ui: &mut Ui, state: &Value, out: &mut Vec<Value>) {
        let params = items(&state["parameters"]);
        ui.horizontal(|ui| {
            ui.strong("Parameters");
            ui.label(
                RichText::new(params.len().to_string())
                    .monospace()
                    .color(MUTED),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button("Reset")
                    .on_hover_text("Reset pose and playback  ·  R")
                    .clicked()
                {
                    out.push(json!({"op":"reset"}));
                }
            });
        });
        if params.is_empty() {
            return;
        }
        let changed = ui
            .add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Filter parameters")
                    .desired_width(f32::INFINITY),
            )
            .changed();
        let query = self.filter.trim().to_ascii_lowercase();
        let visible: Vec<_> = params
            .iter()
            .filter(|p| query.is_empty() || text(&p["id"]).to_ascii_lowercase().contains(&query))
            .collect();
        if visible.is_empty() {
            ui.label(RichText::new("No matching parameters").color(MUTED));
            return;
        }
        let mut area = egui::ScrollArea::vertical()
            .id_salt(&self.model)
            .auto_shrink([false, false]);
        if changed {
            area = area.vertical_scroll_offset(0.0);
        }
        area.show_rows(ui, 43.0, visible.len(), |ui, rows| {
            for p in &visible[rows] {
                let name = text(&p["id"]);
                let default = num(&p["default"], 0.0);
                let mut value = num(&state["values"][name], num(&p["value"], default));
                let (min, max) = (num(&p["min"], 0.0), num(&p["max"], 1.0));
                let width = (ui.available_width() - 10.0).max(100.0);
                ui.allocate_ui_with_layout(vec2(width, 43.0), Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.spacing_mut().slider_width = width - 68.0;
                    let tint = if (value - default).abs() > 0.0001 {
                        CORAL
                    } else {
                        CREAM
                    };
                    let reset = ui
                        .add(
                            Label::new(RichText::new(name).color(tint))
                                .truncate()
                                .sense(Sense::click()),
                        )
                        .on_hover_text(format!("{name}    {min} … {max}\nDouble-click to reset"))
                        .double_clicked();
                    // Display rounding must never become a pose edit during playback.
                    let slider = ui.add_enabled(
                        min < max,
                        egui::Slider::new(&mut value, min..=max)
                            .clamping(egui::SliderClamping::Edits)
                            .max_decimals(4)
                            .trailing_fill(true),
                    );
                    if reset || slider.changed() {
                        let target = if reset {
                            default
                        } else {
                            value.clamp(min, max)
                        };
                        out.push(json!({"op":"pose", "values":{(name):target}}));
                    }
                });
            }
        });
    }
}

fn header(ui: &mut Ui, state: &Value, out: &mut Vec<Value>) {
    ui.horizontal(|ui| {
        let (logo, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
        mark(ui, logo.center(), 37.0);
        ui.label(RichText::new(crate::brand()).size(18.0).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(port) = state["port"].as_u64().filter(|&p| p > 0) {
                ui.label(
                    RichText::new(format!("API {port}"))
                        .monospace()
                        .small()
                        .color(LIVE),
                )
                .on_hover_text(format!("Local session  ·  {}", text(&state["session"])));
            }
        });
    });
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        let name = text(&state["name"]);
        let title = if name.is_empty() {
            "Model viewer"
        } else {
            name
        };
        ui.add_sized(
            [ui.available_width() - 76.0, 25.0],
            Label::new(RichText::new(title).strong().size(15.0)).truncate(),
        )
        .on_hover_text(title);
        if ui.add_sized([68.0, 26.0], Button::new("Open…")).clicked() {
            open_model(out);
        }
    });
    if let Some(count) = state["drawables"].as_u64().filter(|&n| n > 0) {
        ui.label(
            RichText::new(format!("Live2D    ·    {count} meshes"))
                .small()
                .color(MUTED),
        );
    }
}

fn play(state: &Value) -> Value {
    let p = &state["playback"];
    if p["idle"] == true || !text(&p["motion"]).is_empty() {
        json!({"op":"playback", "playing":p["playing"] != true})
    } else if let Some(first) = items(&state["actions"]["motions"]).first() {
        json!({"op":"motion", "name":first, "loop":true})
    } else {
        json!({"op":"playback", "idle":true})
    }
}

fn transport(ui: &mut Ui, state: &Value, out: &mut Vec<Value>) {
    let a = &state["actions"];
    let p = &state["playback"];
    let motions = items(&a["motions"]);
    let expressions = items(&a["expressions"]);
    let playing = p["playing"] == true;
    ui.horizontal(|ui| {
        if ui
            .add_sized(
                [62.0, 29.0],
                primary(if playing { "Pause" } else { "Play" }),
            )
            .on_hover_text("Play or pause  ·  Space")
            .clicked()
        {
            out.push(play(state));
        }
        if ui.add_sized([48.0, 29.0], Button::new("Stop")).clicked() {
            out.push(json!({"op":"stop"}));
        }
        if motions.is_empty() {
            ui.label(RichText::new("Idle").color(MUTED));
        } else {
            let current = text(&p["motion"]);
            let label = if current.is_empty() {
                text(&motions[0])
            } else {
                current
            };
            ComboBox::from_id_salt("motion")
                .width(ui.available_width())
                .truncate()
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for m in motions {
                        if ui.selectable_label(current == text(m), text(m)).clicked() {
                            out.push(json!({"op":"motion", "name":m, "loop":true}));
                        }
                    }
                });
        }
    });
    ui.horizontal(|ui| {
        if ui.selectable_label(p["idle"] == true, "Idle").clicked() {
            out.push(json!({"op":"playback", "idle":p["idle"] != true}));
        }
        if a["physicsAvailable"] == true
            && ui
                .selectable_label(p["physics"] == true, "Physics")
                .clicked()
        {
            out.push(json!({"op":"playback", "physics":p["physics"] != true}));
        }
        let speed = num(&p["speed"], 1.0);
        ComboBox::from_id_salt("rate")
            .width(59.0)
            .selected_text(format!("{speed}×"))
            .show_ui(ui, |ui| {
                for rate in [0.25, 0.5, 1.0, 1.5, 2.0] {
                    if ui
                        .selectable_label(rate == speed, format!("{rate}×"))
                        .clicked()
                    {
                        out.push(json!({"op":"playback", "speed":rate}));
                    }
                }
            });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{:.2} s", num(&p["time"], 0.0)))
                    .monospace()
                    .color(MUTED),
            );
        });
    });
    if !expressions.is_empty() {
        let count = p["expressions"].as_object().map_or(0, |e| e.len());
        ComboBox::from_id_salt("expression")
            .width(ui.available_width())
            .selected_text(format!("Expressions    ·    {count} active"))
            .show_ui(ui, |ui| {
                for e in expressions {
                    let enabled = num(&p["expressions"][text(e)], 0.0) > 0.0;
                    if ui.selectable_label(enabled, text(e)).clicked() {
                        out.push(json!({"op":"expression", "name":e, "active":!enabled}));
                    }
                }
            });
    }
}

fn stage(ui: &mut Ui, state: &Value, texture: Option<TextureId>, out: &mut Vec<Value>) {
    let view = &state["view"];
    let zoom = num(&view["zoom"], 1.0).clamp(0.1, 12.0);
    let bg = color(text(&view["background"]));
    let (area, _) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            (ui.available_height() - 50.0).max(1.0),
        ),
        Sense::hover(),
    );
    let side = area.width().min(area.height()).max(1.0);
    let rect = Rect::from_center_size(area.center(), vec2(side, side));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, bg);
    if view["grid"] == true {
        let dark = u16::from(bg.r()) + u16::from(bg.g()) + u16::from(bg.b()) < 380;
        for i in 1..24 {
            let a = if i % 4 == 0 { 23 } else { 9 };
            let line = Stroke::new(
                1.0_f32,
                if dark {
                    Color32::from_white_alpha(a)
                } else {
                    Color32::from_black_alpha(a)
                },
            );
            let d = side * i as f32 / 24.0;
            painter.vline(rect.left() + d, rect.y_range(), line);
            painter.hline(rect.x_range(), rect.top() + d, line);
        }
    }
    if let Some(tex) = texture {
        painter.image(
            tex,
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Loading model…",
            FontId::proportional(16.0),
            MUTED,
        );
    }
    let response = ui
        .interact(rect, ui.id().with("stage"), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::Grab);
    let x = num(&view["x"], 0.0);
    let y = num(&view["y"], 0.0);
    if response.dragged_by(PointerButton::Primary) {
        let delta = response.drag_delta() * (SIZE / side);
        out.push(json!({"op":"view", "x":(x+delta.x).clamp(-32768.0,32768.0), "y":(y+delta.y).clamp(-32768.0,32768.0)}));
    } else if response.double_clicked() {
        out.push(json!({"op":"view","fit":true}));
    } else if response.dragged_by(PointerButton::Secondary) || response.secondary_clicked() {
        if let Some(point) = response.interact_pointer_pos() {
            let d = (point - rect.center()) * (2.0 / side);
            let mut values = json!({});
            for p in items(&state["parameters"]) {
                let name = text(&p["id"]);
                let t = match name {
                    "ParamAngleX" | "ParamEyeBallX" => {
                        if view["mirror"] == true {
                            -d.x
                        } else {
                            d.x
                        }
                    }
                    "ParamAngleY" | "ParamEyeBallY" => -d.y,
                    _ => continue,
                }
                .clamp(-1.0, 1.0);
                let origin = num(&p["default"], 0.0);
                let extent = num(&p[if t >= 0.0 { "max" } else { "min" }], origin);
                values[name] = json!(origin + (extent - origin) * t.abs());
            }
            if values.as_object().is_some_and(|m| !m.is_empty()) {
                out.push(json!({"op":"pose", "values":values}));
            }
        }
    } else if let Some(pos) = response.hover_pos() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            let z = (zoom * (scroll * 0.003).exp()).clamp(0.1, 12.0);
            let anchor = (pos - rect.center()) * (SIZE / side);
            let pan = anchor - (anchor - vec2(x, y)) * (z / zoom);
            out.push(json!({"op":"view", "zoom":z, "x":pan.x.clamp(-32768.0,32768.0), "y":pan.y.clamp(-32768.0,32768.0)}));
        }
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 28.0;
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add_space(9.0);
        if ui.button("Fit").on_hover_text("Fit model  ·  F").clicked() {
            out.push(json!({"op":"view","fit":true}));
        }
        if ui
            .selectable_label(view["mirror"] == true, "Mirror")
            .on_hover_text("Mirror  ·  M")
            .clicked()
        {
            out.push(json!({"op":"view", "mirror":view["mirror"] != true}));
        }
        if ui.selectable_label(view["grid"] == true, "Grid").clicked() {
            out.push(json!({"op":"view", "grid":view["grid"] != true}));
        }
        ui.separator();
        for (hex, name) in [
            ("#23252B", "Slate"),
            ("#ECECEC", "Studio white"),
            ("#101010", "Black"),
            ("#00FF00", "Chroma green"),
        ] {
            let swatch = color(hex);
            let (r, hit) = ui.allocate_exact_size(vec2(22.0, 28.0), Sense::click());
            ui.painter().circle_filled(r.center(), 8.0, swatch);
            ui.painter().circle_stroke(
                r.center(),
                9.0,
                if bg == swatch || hit.hovered() {
                    Stroke::new(2.0_f32, CORAL)
                } else {
                    Stroke::new(1.0_f32, Color32::from_gray(90))
                },
            );
            if hit.on_hover_text(name).clicked() {
                out.push(json!({"op":"view", "background":hex}));
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(9.0);
            if ui
                .button("Save PNG")
                .on_hover_text("Capture model only  ·  S")
                .clicked()
            {
                out.push(json!({"op":"save"}));
            }
            ui.label(
                RichText::new(format!("{:.0}%", zoom * 100.0))
                    .monospace()
                    .color(MUTED),
            )
            .on_hover_text("Drag to pan  ·  Scroll to zoom  ·  Right-drag for gaze");
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rendering_the_inspector_does_not_send_commands() {
        let ctx = Context::default();
        let mut controls = Controls::default();
        let sample = json!({
            "modelId":"fixture", "name":"Test", "port":12345, "drawables":1,
            "parameters":[{"id":"axis","min":-1,"max":1,"default":0,"value":0.356289}],
            "actions":{"physicsAvailable":true,"motions":["Turn"],"expressions":["Smile"]},
            "playback":{"playing":true,"motion":"Turn","time":0.5},
            "camera":{"active":true,"frames":60}
        });
        for state in [Value::Null, sample] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(850.0, 560.0))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                assert!(controls.show(ctx, &state, None, None).is_empty());
            });
        }
    }

    #[test]
    fn play_starts_available_motion_or_idle_and_toggles_active_clip() {
        let mut state = json!({"actions":{"motions":["Turn"]}});
        assert_eq!(
            play(&state),
            json!({"op":"motion","name":"Turn","loop":true})
        );
        state["playback"] = json!({"playing":true,"motion":"Turn"});
        assert_eq!(play(&state), json!({"op":"playback","playing":false}));
        assert_eq!(play(&Value::Null), json!({"op":"playback","idle":true}));
    }
}
