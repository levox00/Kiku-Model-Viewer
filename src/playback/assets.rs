//! Reads only local sidecars explicitly named by this model or its paired VTS profile.
use super::{flag, name, number, Axes, Physics};
use anyhow::{bail, ensure, Context, Result};
use mocari::json::{Expression3, Motion3};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

struct Reader {
    root: PathBuf,
    remaining: u64,
    files: usize,
}

impl Reader {
    fn read(&mut self, file: &str, suffix: &str) -> Result<String> {
        ensure!(
            file.len() <= 1024
                && file.to_ascii_lowercase().ends_with(suffix)
                && !file.contains([':', '\\', '\0']),
            "Invalid {suffix} reference"
        );
        ensure!(self.files < 512 && self.remaining > 0, "Too many sidecars");
        self.files += 1;
        let mut path = self.root.clone();
        for part in file.split('/') {
            ensure!(
                !part.is_empty() && !part.ends_with(['.', ' ']),
                "Invalid resource path"
            );
            path.push(part);
            let meta = fs::symlink_metadata(&path)?;
            ensure!(!meta.is_symlink(), "Resource links are disabled");
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                ensure!(
                    meta.file_attributes() & 0x400 == 0,
                    "Resource redirection is disabled"
                );
            }
        }
        let path = path.canonicalize()?;
        ensure!(
            path.starts_with(&self.root) && path.is_file(),
            "Resource outside model folder"
        );
        let f = fs::File::open(path)?;
        let limit = self.remaining.min(8 * 1024 * 1024);
        ensure!(f.metadata()?.len() <= limit, "Oversize sidecar");
        let mut txt = String::new();
        f.take(limit + 1).read_to_string(&mut txt)?;
        ensure!(txt.len() as u64 <= limit, "Oversize sidecar");
        self.remaining -= txt.len() as u64;
        if txt.starts_with('\u{feff}') {
            txt.remove(0);
        }
        Ok(txt)
    }
}

#[derive(serde::Serialize)]
pub(super) struct Binding {
    input: String,
    pub output: String,
    min: f32,
    max: f32,
    from: f32,
    to: f32,
    clamp: bool,
}

impl Binding {
    pub fn map(&self, x: f32) -> f32 {
        let t = (x - self.min) / (self.max - self.min);
        self.from + (self.to - self.from) * if self.clamp { t.clamp(0.0, 1.0) } else { t }
    }

    fn from_profile(row: &Value, axes: &Axes) -> Result<Self> {
        let output = name(row, "OutputLive2D")?;
        let min = number(&row["InputRangeLower"])?;
        let max = number(&row["InputRangeUpper"])?;
        ensure!(
            min != max && axes.contains_key(output),
            "Invalid mapping for {output}"
        );
        Ok(Self {
            output: output.to_owned(),
            min,
            max,
            input: name(row, "Input")?.to_owned(),
            from: number(&row["OutputRangeLower"])?,
            to: number(&row["OutputRangeUpper"])?,
            clamp: flag(row, "ClampInput")? == Some(true)
                || flag(row, "ClampOutput")? == Some(true),
        })
    }
}

pub(super) struct Hotkey {
    pub motion: bool,
    pub target: String,
    details: Value,
}

#[derive(Default)]
pub(super) struct Catalog {
    pub motions: BTreeMap<String, Motion3>,
    pub expressions: BTreeMap<String, Expression3>,
    pub hotkeys: BTreeMap<String, Hotkey>,
    pub bindings: BTreeMap<String, Vec<Binding>>,
    pub idle: Option<String>,
    pub lips: BTreeSet<String>,
    files: BTreeMap<String, String>,
    warnings: Vec<String>,
}

fn rows<'a>(obj: &'a Value, key: &str) -> &'a [Value] {
    obj[key].as_array().map(Vec::as_slice).unwrap_or_default()
}

impl Catalog {
    fn warn(&mut self, message: impl ToString) {
        if self.warnings.len() < 32 {
            self.warnings
                .push(message.to_string().chars().take(180).collect());
        }
    }

    pub fn load(path: &Path, axes: &Axes) -> Result<(Self, Option<Physics>)> {
        ensure!(path.is_absolute(), "Expected an absolute model path");
        let file = path
            .file_name()
            .and_then(|s| s.to_str())
            .context("Invalid model name")?;
        let mut reader = Reader {
            root: path
                .parent()
                .context("Missing model root")?
                .canonicalize()?,
            remaining: 32 * 1024 * 1024,
            files: 0,
        };
        let model: Value = serde_json::from_str(&reader.read(file, ".model3.json")?)?;
        let refs = &model["FileReferences"];
        let mut c = Catalog::default();
        for group in rows(&model, "Groups") {
            if group["Name"] == "LipSync" && group["Target"] == "Parameter" {
                for id in rows(group, "Ids").iter().filter_map(Value::as_str) {
                    if axes.contains_key(id) {
                        c.lips.insert(id.to_owned());
                    }
                }
            }
        }
        if c.lips.is_empty() {
            if let Some(id) = ["ParamMouthOpenY", "ParamMouthOpen", "PARAM_MOUTH_OPEN_Y"]
                .into_iter()
                .find(|id| axes.contains_key(*id))
            {
                c.lips.insert(id.to_owned());
            }
        }
        let mut physics = None;
        if let Some(filename) = refs["Physics"].as_str() {
            match reader
                .read(filename, ".physics3.json")
                .and_then(|s| Physics::new(&s, axes))
            {
                Ok(p) => physics = Some(p),
                Err(e) => c.warn(format!("Physics unavailable: {e}")),
            }
        }
        for (group, entries) in refs["Motions"].as_object().into_iter().flatten() {
            for entry in entries.as_array().into_iter().flatten() {
                let res = name(entry, "File")
                    .and_then(|f| c.action(&mut reader, axes, f, entry["Name"].as_str(), true));
                match res {
                    Ok(id) if group.eq_ignore_ascii_case("Idle") && c.idle.is_none() => {
                        c.idle = Some(id)
                    }
                    Ok(_) => {}
                    Err(e) => c.warn(format!("Motion unavailable: {e}")),
                }
            }
        }
        for entry in rows(refs, "Expressions") {
            let res = name(entry, "File")
                .and_then(|f| c.action(&mut reader, axes, f, entry["Name"].as_str(), false));
            if let Err(e) = res {
                c.warn(format!("Expression unavailable: {e}"));
            }
        }
        let profile = format!("{}.vtube.json", &file[..file.len() - ".model3.json".len()]);
        if reader.root.join(&profile).try_exists()? {
            let data: Value = serde_json::from_str(&reader.read(&profile, ".vtube.json")?)?;
            let paired = &data["FileReferences"];
            if let Some(target) = paired["Model"].as_str() {
                ensure!(
                    target.eq_ignore_ascii_case(file),
                    "Tracking profile belongs to a different model"
                );
            }
            if let Ok(idle) = name(paired, "IdleAnimation") {
                match c.action(&mut reader, axes, idle, None, true) {
                    Ok(id) => c.idle = Some(id),
                    Err(e) => c.warn(format!("Idle unavailable: {e}")),
                }
            }
            for row in rows(&data, "Hotkeys") {
                if let Err(e) = c.hotkey(&mut reader, axes, row) {
                    c.warn(format!("Hotkey unavailable: {e}"));
                }
            }
            for row in rows(&data, "ParameterSettings") {
                if name(row, "Input").is_err() {
                    continue;
                }
                match Binding::from_profile(row, axes) {
                    Ok(b) => c.bindings.entry(b.input.clone()).or_default().push(b),
                    Err(e) => c.warn(format!("Tracking input unavailable: {e}")),
                }
            }
        }
        if c.bindings.is_empty() {
            c.default_bindings(axes);
        }
        Ok((c, physics))
    }

    fn action(
        &mut self,
        reader: &mut Reader,
        axes: &Axes,
        file: &str,
        label: Option<&str>,
        motion: bool,
    ) -> Result<String> {
        let ext = if motion {
            ".motion3.json"
        } else {
            ".exp3.json"
        };
        ensure!(
            file.to_ascii_lowercase().ends_with(ext),
            "Expected {ext} file"
        );
        if let Some(id) = self.files.get(file) {
            return Ok(id.clone());
        }
        let id = label
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&file[..file.len() - ext.len()]);
        ensure!(!id.is_empty() && id.len() <= 1024, "Invalid action name");
        let text = reader.read(file, ext)?;
        if motion {
            ensure!(!self.motions.contains_key(id), "Ambiguous motion {id}");
            let clip = Motion3::from_json_str(&text)?;
            ensure!(
                (0.001..=86400.0).contains(&clip.meta().duration()),
                "Invalid motion duration"
            );
            let usable = clip
                .curves()
                .iter()
                .filter(|c| c.target() == "Parameter" && axes.contains_key(c.id()))
                .count();
            ensure!(usable > 0, "No matching curves in {id}");
            if usable != clip.curves().len() {
                self.warn(format!("{id} skips unsupported or missing channels"));
            }
            self.motions.insert(id.to_owned(), clip);
        } else {
            ensure!(
                !self.expressions.contains_key(id),
                "Ambiguous expression {id}"
            );
            let expression = Expression3::from_json_str(&text)?;
            let usable = expression
                .parameters()
                .iter()
                .filter(|p| axes.contains_key(p.id()))
                .count();
            ensure!(usable > 0, "No matching parameters in {id}");
            if usable != expression.parameters().len() {
                self.warn(format!("{id} skips missing parameters"));
            }
            self.expressions.insert(id.to_owned(), expression);
        }
        self.files.insert(file.to_owned(), id.to_owned());
        Ok(id.to_owned())
    }

    fn hotkey(&mut self, reader: &mut Reader, axes: &Axes, row: &Value) -> Result<()> {
        if flag(row, "IsActive")? == Some(false) {
            return Ok(());
        }
        let id = name(row, "Name")?;
        let kind = name(row, "Action")?;
        let motion = match kind {
            "TriggerAnimation" => true,
            "ToggleExpression" => false,
            _ => bail!("Unsupported action {kind}"),
        };
        ensure!(!self.hotkeys.contains_key(id), "Ambiguous hotkey {id}");
        let file = name(row, "File")?;
        let target = self.action(reader, axes, file, None, motion)?;
        let details = json!({"name":id, "hotkeyID":row["HotkeyID"].as_str().unwrap_or(id), "type":kind, "file":file});
        self.hotkeys.insert(
            id.to_owned(),
            Hotkey {
                motion,
                target,
                details,
            },
        );
        Ok(())
    }

    fn default_bindings(&mut self, axes: &Axes) {
        let mut bind = |input: &str, id: &str, min: f32, max: f32| {
            if let Some(a) = axes.get(id) {
                self.bindings
                    .entry(input.to_owned())
                    .or_default()
                    .push(Binding {
                        input: input.to_owned(),
                        output: id.to_owned(),
                        min,
                        max,
                        from: a.min,
                        to: a.max,
                        clamp: true,
                    });
            }
        };
        for axis in ['X', 'Y', 'Z'] {
            bind(
                &format!("FaceAngle{axis}"),
                &format!("ParamAngle{axis}"),
                -30.0,
                30.0,
            );
        }
        for (side, letter) in [("Left", "L"), ("Right", "R")] {
            bind(
                &format!("EyeOpen{side}"),
                &format!("ParamEye{letter}Open"),
                0.0,
                1.0,
            );
            bind(
                &format!("Brow{side}Y"),
                &format!("ParamBrow{letter}Y"),
                0.0,
                1.0,
            );
            for axis in ['X', 'Y'] {
                bind(
                    &format!("Eye{side}{axis}"),
                    &format!("ParamEyeBall{letter}{axis}"),
                    -1.0,
                    1.0,
                );
            }
        }
        bind("EyeRightX", "ParamEyeBallX", -1.0, 1.0);
        bind("EyeRightY", "ParamEyeBallY", -1.0, 1.0);
        bind("MouthOpen", "ParamMouthOpenY", 0.0, 1.0);
        bind("MouthSmile", "ParamMouthForm", 0.0, 1.0);
    }

    pub fn info(&self) -> Value {
        let details: Vec<_> = self
            .files
            .iter()
            .filter(|(file, _)| file.to_ascii_lowercase().ends_with(".exp3.json"))
            .map(|(file, id)| {
                let params: Vec<_> = self.expressions[id]
                    .parameters()
                    .iter()
                    .map(|p| {
                        json!({
                            "name":p.id(), "value":p.value(), "blend":format!("{:?}",p.blend())
                        })
                    })
                    .collect();
                json!({"name":id, "file":file, "parameters":params})
            })
            .collect();
        json!({
            "motions":self.motions.keys().collect::<Vec<_>>(),
            "expressions":self.expressions.keys().collect::<Vec<_>>(),
            "hotkeys":self.hotkeys.keys().collect::<Vec<_>>(),
            "hotkeyDetails":self.hotkeys.values().map(|h| &h.details).collect::<Vec<_>>(),
            "expressionDetails":details, "inputs":self.bindings.keys().collect::<Vec<_>>(),
            "mappings":self.bindings.values().flatten().collect::<Vec<_>>(),
            "lipSync":self.lips, "warnings":self.warnings
        })
    }
}
