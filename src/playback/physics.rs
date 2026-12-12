use super::{Axes, Pose};
use anyhow::{ensure, Result};
use mocari::core::{PhysicsOptions, PhysicsRuntime, Vector2};
use mocari::json::Physics3;
use std::collections::BTreeSet;

pub(super) struct Physics {
    pub groups: usize,
    pub fps: f32,
    runtime: PhysicsRuntime,
    options: PhysicsOptions,
    min: Vec<f32>,
    max: Vec<f32>,
    defaults: Vec<f32>,
    outputs: BTreeSet<String>,
    previous: Pose,
    still: f32,
}

impl Physics {
    pub fn new(source: &str, axes: &Axes) -> Result<Self> {
        let doc = Physics3::from_json_str(source)?;
        let fps = doc.meta().fps();
        let groups = doc.settings().len();
        ensure!(
            (1..=512).contains(&groups) && (fps == 0.0 || (1.0..=240.0).contains(&fps)),
            "Invalid physics group count or frequency"
        );
        let mut outputs = BTreeSet::new();
        for group in doc.settings() {
            ensure!(
                (2..=512).contains(&group.vertices().len()),
                "Invalid particle count"
            );
            for v in group.vertices() {
                ensure!(
                    v.radius().is_finite()
                        && v.radius() >= 0.0
                        && v.mobility().is_finite()
                        && v.delay().is_finite()
                        && v.acceleration().is_finite(),
                    "Invalid particle"
                );
            }
            for n in [
                group.normalization().position(),
                group.normalization().angle(),
            ] {
                ensure!(
                    n.minimum().is_finite()
                        && n.maximum().is_finite()
                        && (n.minimum()..=n.maximum()).contains(&n.default()),
                    "Invalid normalization"
                );
            }
            for i in group.inputs() {
                ensure!(
                    axes.contains_key(i.source().id()) && (0.0..=100.0).contains(&i.weight()),
                    "Invalid physics input {}",
                    i.source().id()
                );
            }
            for o in group.outputs() {
                let id = o.destination().id();
                ensure!(
                    axes.contains_key(id)
                        && o.scale().is_finite()
                        && (0.0..=100.0).contains(&o.weight())
                        && (1..group.vertices().len()).contains(&(o.vertex_index() as usize)),
                    "Invalid physics output {id}"
                );
                outputs.insert(id.to_owned());
            }
        }
        ensure!(!outputs.is_empty(), "No physics outputs");
        let forces = doc.meta().effective_forces();
        let gravity = forces.gravity();
        let wind = forces.wind();
        let options = PhysicsOptions::new(
            Vector2::new(gravity.x(), gravity.y()),
            Vector2::new(wind.x(), wind.y()),
        );
        let mut runtime = PhysicsRuntime::new(&doc, &axes.keys().cloned().collect::<Vec<_>>());
        runtime.set_options(options);
        Ok(Self {
            groups,
            fps,
            runtime,
            options,
            outputs,
            still: 0.0,
            previous: Pose::new(),
            min: axes.values().map(|p| p.min).collect(),
            max: axes.values().map(|p| p.max).collect(),
            defaults: axes.values().map(|p| p.default).collect(),
        })
    }

    pub fn moving(&self) -> bool {
        self.still < 0.5
    }
    pub fn wake(&mut self) {
        self.still = 0.0;
    }
    pub fn reset(&mut self) {
        self.runtime.reset();
        self.runtime.set_options(self.options);
        self.previous.clear();
        self.wake();
    }

    // ID order, range arrays and pose all come from the same sorted axis set.
    // Readbacks with zero elapsed time must not clear the last simulated outputs.
    pub fn apply(&mut self, pose: &mut Pose, dt: f32) {
        if dt > 0.0 {
            let mut values: Vec<_> = pose.values().copied().collect();
            self.runtime
                .evaluate(&mut values, &self.min, &self.max, &self.defaults, dt);
            self.still += dt;
            for (i, (id, value)) in pose.keys().zip(values).enumerate() {
                if self.outputs.contains(id) && value.is_finite() {
                    let actual = value.clamp(self.min[i], self.max[i]);
                    if self
                        .previous
                        .get(id)
                        .is_none_or(|old| (old - actual).abs() > 0.00001)
                    {
                        self.still = 0.0;
                    }
                    self.previous.insert(id.clone(), actual);
                }
            }
        }
        for (id, value) in &self.previous {
            if let Some(slot) = pose.get_mut(id) {
                *slot = *value;
            }
        }
    }
}
