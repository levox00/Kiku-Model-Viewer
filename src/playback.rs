//! Shared manual, simulated and audio-driven playback. No camera or microphone access.
mod assets;
mod physics;
#[cfg(test)]
mod tests;

use anyhow::{bail, ensure, Context, Result};
use mocari::json::apply_expression_parameter;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

use assets::Catalog;
use physics::Physics;

type Pose = BTreeMap<String, f32>;
type Axes = BTreeMap<String, Axis>;

#[derive(serde::Deserialize)]
struct Axis {
    min: f32,
    max: f32,
    default: f32,
}

impl Axis {
    fn limit(&self, x: f32) -> f32 {
        if x.is_finite() {
            x.clamp(self.min, self.max)
        } else {
            self.default
        }
    }

    fn from_center(&self, factor: f32) -> f32 {
        let span = if factor < 0.0 {
            self.default - self.min
        } else {
            self.max - self.default
        };
        self.limit(self.default + factor * span)
    }
}

fn name<'a>(obj: &'a Value, field: &str) -> Result<&'a str> {
    obj[field]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .with_context(|| format!("Expected non-empty {field}"))
}

fn number(value: &Value) -> Result<f32> {
    value
        .as_f64()
        .map(|n| n as f32)
        .filter(|n| n.is_finite())
        .context("Expected a finite number")
}

fn optional(req: &Value, key: &str) -> Result<Option<f32>> {
    req.get(key).map(number).transpose()
}

fn flag(req: &Value, key: &str) -> Result<Option<bool>> {
    req.get(key)
        .map(|v| {
            v.as_bool()
                .with_context(|| format!("Expected boolean {key}"))
        })
        .transpose()
}

/// A held envelope lets the caller send TTS levels at a lower rate than the renderer.
/// After the last packet the mouth always returns to the underlying animated pose.
#[derive(Default)]
struct Voice {
    target: f32,
    level: f32,
    hold: f32,
}

impl Voice {
    fn update(&mut self, dt: f32) {
        let active = dt.min(self.hold);
        self.hold -= active;
        let tau = if self.target > self.level {
            0.032
        } else {
            0.085
        };
        self.level += (self.target - self.level) * (1.0 - (-active / tau).exp());
        self.level *= (-(dt - active) / 0.085).exp();
        if self.hold <= 0.0 && self.level < 0.0001 {
            self.level = 0.0;
        }
    }

    fn running(&self) -> bool {
        self.hold > 0.0 || self.level > 0.0
    }
}

#[derive(Default)]
struct Transport {
    motion: Option<String>,
    time: f64,
    playing: bool,
    paused: bool,
    looping: bool,
    idle: bool,
}

/// Commands are validated in full before they can change any playback state.
pub struct Playback {
    axes: Axes,
    catalog: Catalog,
    base: Pose,
    tracked: Pose,
    active: Vec<(String, f32)>,
    transport: Transport,
    speed: f32,
    voice: Voice,
    solver: Option<Physics>,
    physics: bool,
}

impl Playback {
    pub fn new(path: &Path, parameters: &Value) -> Result<Self> {
        let mut axes = Axes::new();
        for row in parameters.as_array().context("Expected parameter list")? {
            let id = name(row, "id")?;
            let a: Axis = serde_json::from_value(row.clone())?;
            ensure!(
                a.min.is_finite() && a.max.is_finite() && (a.min..=a.max).contains(&a.default),
                "Invalid parameter range for {id}"
            );
            ensure!(
                axes.insert(id.to_owned(), a).is_none(),
                "Duplicate parameter {id}"
            );
        }
        let base = axes.iter().map(|(id, a)| (id.clone(), a.default)).collect();
        let (catalog, solver) = Catalog::load(path, &axes)?;
        Ok(Self {
            axes,
            base,
            catalog,
            solver,
            physics: false,
            speed: 1.0,
            voice: Voice::default(),
            tracked: Pose::new(),
            active: Vec::new(),
            transport: Transport::default(),
        })
    }

    fn reset_physics(&mut self) {
        if let Some(solver) = &mut self.solver {
            solver.reset();
        }
    }

    fn select(&mut self, motion: Option<String>, looping: bool, idle: bool) {
        self.transport = Transport {
            playing: motion.is_some() || idle,
            idle,
            motion,
            looping,
            ..Transport::default()
        };
        self.tracked.clear();
        self.reset_physics();
    }

    fn reset(&mut self) {
        self.select(None, false, false);
        self.physics = false;
        self.voice = Voice::default();
        self.speed = 1.0;
        self.active.clear();
        for (id, value) in &mut self.base {
            *value = self.axes[id].default;
        }
    }

    fn edit(&mut self, req: &Value, tracking: bool) -> Result<()> {
        let values = req["values"]
            .as_object()
            .context("Expected values object")?;
        ensure!(!values.is_empty(), "Expected at least one value");
        let mut patch = Pose::new();
        for (id, raw) in values {
            let value = number(raw)?;
            if tracking {
                let rows = self
                    .catalog
                    .bindings
                    .get(id)
                    .with_context(|| format!("Unknown input {id}"))?;
                for b in rows {
                    let mapped = b.map(value);
                    ensure!(mapped.is_finite(), "Invalid input {id}");
                    patch.insert(b.output.clone(), self.axes[&b.output].limit(mapped));
                }
            } else {
                let p = self
                    .axes
                    .get(id)
                    .with_context(|| format!("Unknown parameter {id}"))?;
                ensure!(
                    (p.min..=p.max).contains(&value),
                    "{id} outside {}..{}",
                    p.min,
                    p.max
                );
                patch.insert(id.clone(), value);
            }
        }
        if flag(req, "reset")?.unwrap_or(false) {
            self.reset();
        }
        if tracking {
            self.tracked.extend(patch);
        } else {
            // Freeze the visible source channels before a manual edit. Keep the
            // expression and physics layers separate so they aren't applied twice.
            if self.transport.motion.is_some() || self.transport.idle || !self.tracked.is_empty() {
                self.base = self.sample_base();
            }
            self.transport = Transport::default();
            self.tracked.clear();
            self.base.extend(patch);
        }
        Ok(())
    }

    fn configure(&mut self, req: &Value) -> Result<()> {
        let idle = flag(req, "idle")?.unwrap_or(self.transport.idle);
        let physics = flag(req, "physics")?.unwrap_or(self.physics);
        let playing = flag(req, "playing")?;
        let speed = optional(req, "speed")?.unwrap_or(self.speed);
        let time = optional(req, "time")?;
        let source = if idle {
            self.catalog.idle.clone()
        } else if self.transport.idle {
            None
        } else {
            self.transport.motion.clone()
        };
        let duration = source
            .as_ref()
            .map(|id| self.catalog.motions[id].meta().duration());
        ensure!((0.1..=4.0).contains(&speed), "Speed outside 0.1..4");
        ensure!(
            !physics || self.solver.is_some(),
            "No usable physics3 settings"
        );
        if let Some(t) = time {
            ensure!(
                (0.0..=duration.unwrap_or(86400.0)).contains(&t),
                "Time outside clip"
            );
        }
        if idle != self.transport.idle {
            self.select(source, idle, idle);
        }
        if physics != self.physics || time.is_some() {
            self.reset_physics();
        }
        self.physics = physics;
        self.speed = speed;
        if let Some(t) = time {
            self.transport.time = t as f64;
        }
        if let Some(play) = playing {
            let t = &mut self.transport;
            if play && time.is_none() && duration.is_some_and(|end| t.time >= end as f64) {
                t.time = 0.0;
            }
            t.playing = play && (t.motion.is_some() || idle);
            t.paused = !play;
        }
        Ok(())
    }

    fn set_expression(&mut self, id: &str, weight: f32) {
        if let Some(i) = self.active.iter().position(|(key, _)| key == id) {
            if weight == 0.0 {
                self.active.remove(i);
            } else {
                self.active[i].1 = weight;
            }
        } else if weight > 0.0 {
            self.active.push((id.to_owned(), weight));
        }
    }

    pub fn command(&mut self, req: &Value) -> Result<()> {
        match name(req, "op")? {
            "pose" => self.edit(req, false)?,
            "track" => self.edit(req, true)?,
            "motion" => {
                let id = name(req, "name")?;
                let clip = self.catalog.motions.get(id).context("Unknown motion")?;
                let looping = flag(req, "loop")?.unwrap_or(clip.meta().is_looping());
                self.select(Some(id.to_owned()), looping, false);
            }
            "expression" => {
                let id = name(req, "name")?;
                ensure!(
                    self.catalog.expressions.contains_key(id),
                    "Unknown expression"
                );
                let weight = optional(req, "weight")?.unwrap_or(1.0);
                ensure!((0.0..=1.0).contains(&weight), "Weight outside 0..1");
                self.set_expression(
                    id,
                    if flag(req, "active")? == Some(false) {
                        0.0
                    } else {
                        weight
                    },
                );
            }
            "hotkey" => {
                let key = self
                    .catalog
                    .hotkeys
                    .get(name(req, "name")?)
                    .context("Unknown hotkey")?;
                let id = key.target.clone();
                if key.motion {
                    self.select(Some(id), false, false);
                } else {
                    let active = self.active.iter().any(|(s, _)| s == &id);
                    self.set_expression(&id, if active { 0.0 } else { 1.0 });
                }
            }
            "playback" => self.configure(req)?,
            "audio" => {
                let amplitude = number(&req["amplitude"])?;
                ensure!((0.0..=1.0).contains(&amplitude), "Amplitude outside 0..1");
                ensure!(!self.catalog.lips.is_empty(), "No lip-sync parameter");
                self.voice.target = amplitude;
                self.voice.hold = if amplitude > 0.0 { 0.1 } else { 0.0 };
            }
            "stop" => {
                self.select(None, false, false);
                self.voice = Voice::default();
            }
            "reset" => self.reset(),
            op => bail!("Unknown playback operation {op}"),
        }
        if let Some(solver) = &mut self.solver {
            solver.wake();
        }
        Ok(())
    }

    fn sample_base(&self) -> Pose {
        let mut pose = self.base.clone();
        let t = self.transport.time as f32;
        if let Some(id) = &self.transport.motion {
            for c in self.catalog.motions[id].curves() {
                if c.target() != "Parameter" {
                    continue;
                }
                if let (Some(slot), Some(value)) = (pose.get_mut(c.id()), c.sample(t)) {
                    *slot = self.axes[c.id()].limit(value);
                }
            }
        } else if self.transport.idle {
            let blink = (((t % 3.8) - 3.5).abs() / 0.1).min(1.0);
            for (id, slot) in &mut pose {
                let p = &self.axes[id];
                *slot = match id.as_str() {
                    "ParamBreath" => p.min + (p.max - p.min) * (0.5 - 0.5 * (t * 1.6).cos()),
                    "ParamAngleX" => p.from_center(0.13 * (t * 1.1).sin()),
                    "ParamAngleY" => p.from_center(0.07 * (t * 0.84).sin()),
                    "ParamEyeBallX" | "ParamEyeBallLX" | "ParamEyeBallRX" => {
                        p.from_center(0.21 * (t * 1.8).sin())
                    }
                    "ParamEyeBallY" | "ParamEyeBallLY" | "ParamEyeBallRY" => {
                        p.from_center(0.1 * (t * 1.2).sin())
                    }
                    "ParamEyeLOpen" | "ParamEyeROpen" => p.from_center(blink - 1.0),
                    _ => *slot,
                };
            }
        }
        pose.extend(self.tracked.clone());
        pose
    }

    fn sample(&self) -> Pose {
        let mut pose = self.sample_base();
        for (id, weight) in &self.active {
            for param in self.catalog.expressions[id].parameters() {
                if let Some(slot) = pose.get_mut(param.id()) {
                    *slot = self.axes[param.id()]
                        .limit(apply_expression_parameter(*slot, param, *weight));
                }
            }
        }
        if self.voice.level > 0.0 {
            for id in &self.catalog.lips {
                let slot = pose.get_mut(id).expect("validated lip-sync axis");
                *slot += (self.axes[id].max - *slot) * self.voice.level;
            }
        }
        pose
    }

    fn advance(&mut self, delta: f32) {
        let tr = &mut self.transport;
        if !tr.playing || delta <= 0.0 {
            return;
        }
        tr.time += delta as f64;
        if let Some(id) = &tr.motion {
            let length = self.catalog.motions[id].meta().duration() as f64;
            if tr.looping {
                tr.time %= length;
            } else if tr.time >= length {
                tr.time = length;
                tr.playing = false;
            }
        }
    }

    pub fn step(&mut self, dt: f32) -> BTreeMap<String, f32> {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let elapsed = if self.transport.paused {
            0.0
        } else {
            dt * self.speed
        };
        // Feed motion to the solver at short intervals even when rendering slowly.
        let steps = if self.physics {
            (elapsed * 60.0).ceil().max(1.0) as usize
        } else {
            1
        };
        let delta = elapsed / steps as f32;
        let mut pose = Pose::new();
        for _ in 0..steps {
            self.voice.update(dt / steps as f32);
            self.advance(delta);
            pose = self.sample();
            if self.physics {
                if let Some(solver) = &mut self.solver {
                    solver.apply(&mut pose, delta);
                }
            }
        }
        pose
    }

    pub fn running(&self) -> bool {
        self.transport.playing
            || self.voice.running()
            || (self.physics
                && !self.transport.paused
                && self.solver.as_ref().is_some_and(Physics::moving))
    }

    pub fn status(&self) -> Value {
        let tr = &self.transport;
        let duration = tr
            .motion
            .as_ref()
            .map(|id| self.catalog.motions[id].meta().duration())
            .unwrap_or(0.0);
        let expressions: Pose = self.active.iter().cloned().collect();
        json!({
            "playing":tr.playing, "idle":tr.idle, "physics":self.physics, "time":tr.time,
            "speed":self.speed, "motion":tr.motion.as_deref().unwrap_or(""), "duration":duration,
            "loop":tr.looping, "expressions":expressions, "amplitude":self.voice.level
        })
    }

    pub fn info(&self) -> Value {
        let mut info = self.catalog.info();
        info["physicsAvailable"] = json!(self.solver.is_some());
        info["physicsGroups"] = json!(self.solver.as_ref().map_or(0, |p| p.groups));
        info["physicsFps"] = json!(self.solver.as_ref().map_or(0.0, |p| p.fps));
        info
    }
}
