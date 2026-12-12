//! MCP tools share the loopback client used by the command line.

use super::{call, send, session, Endpoint, MAX_BODY};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

fn tools() -> Vec<Value> {
    let string = json!({"type":"string","minLength":1});
    let boolean = json!({"type":"boolean"});
    let ids = json!({"type":"array","items":string});
    let values = json!({"type":"object","additionalProperties":{"type":"number"}});
    let image =
        json!({"type":"boolean","default":true,"description":"Return the PNG to the MCP client."});
    let path = json!({"type":"string","description":"Absolute local path to an authorized .model3.json package."});
    let dim = json!({"type":"integer","minimum":64,"maximum":1280,"default":512});
    let unit = json!({"type":"number","minimum":0,"maximum":1});
    let pan = json!({"type":"number","minimum":-32768,"maximum":32768});
    let frame = json!({"type":"object","properties":{"values":values,"dt":unit},
        "required":["values"],"additionalProperties":false});
    let mut list = Vec::new();
    let mut add = |op: &str, description: &str, mut fields: Value, required: &[&str]| {
        fields["session"] = json!({"type":"string","pattern":"^[a-zA-Z0-9][a-zA-Z0-9_-]{0,47}$"});
        if op != "start" {
            fields["modelId"] = json!({"type":"string","minLength":1,"description":"Expected model ID from viewer_status."});
        }
        list.push(json!({
            "name":format!("viewer_{op}"), "description":description,
            "inputSchema":{"type":"object","properties":fields,"required":required,"additionalProperties":false},
            "annotations":{"readOnlyHint":matches!(op, "status"|"inspect"|"capture"|"frame"),"openWorldHint":false}
        }));
    };
    add(
        "status",
        "Read model ID, parameters, playback and virtual camera state.",
        json!({}),
        &[],
    );
    add(
        "start",
        "Start a new local session. Service mode starts hidden.",
        json!({"path":path,"observer":boolean,"service":boolean}),
        &["path"],
    );
    add(
        "open",
        "Open a package under the original model directory.",
        json!({"path":path}),
        &["path"],
    );
    add(
        "inspect",
        "Find part IDs, parameter ranges, drawables, inputs and playable actions.",
        json!({"section":{"type":"string","enum":["all","parameters","drawables","actions","parts"]},
            "filter":{"type":"string"},"offset":{"type":"integer","minimum":0},
            "limit":{"type":"integer","minimum":1,"maximum":250}}),
        &[],
    );
    add(
        "pose",
        "Set parameter IDs together. Set reset=true to begin in neutral.",
        json!({"values":values,"reset":boolean}),
        &["values"],
    );
    add(
        "track",
        "Inject tracking values by input ID.",
        json!({"values":values}),
        &["values"],
    );
    add(
        "motion",
        "Play a named motion.",
        json!({"name":string,"loop":boolean}),
        &["name"],
    );
    add(
        "expression",
        "Enable, disable or blend a named expression.",
        json!({"name":string,"active":boolean,"weight":unit}),
        &["name"],
    );
    add(
        "hotkey",
        "Run a named model hotkey.",
        json!({"name":string}),
        &["name"],
    );
    add(
        "playback",
        "Control playback, time in seconds, physics or idle.",
        json!({"playing":boolean,"time":{"type":"number","minimum":0},
            "speed":{"type":"number","minimum":0.1,"maximum":4},"physics":boolean,"idle":boolean}),
        &[],
    );
    add(
        "stop",
        "Stop the current motion and idle playback.",
        json!({}),
        &[],
    );
    add("reset", "Restore the neutral pose.", json!({}), &[]);
    add(
        "view",
        "Fit or move the model. Pan in pixels and rotate in degrees.",
        json!({"zoom":{"type":"number","minimum":0.1,"maximum":12},"x":pan,"y":pan,
            "rotation":{"type":"number","minimum":-360,"maximum":360},"mirror":boolean,"fit":boolean,
            "grid":boolean,"background":{"type":"string","pattern":"^#[a-fA-F0-9]{6}$"}}),
        &[],
    );
    add(
        "layers",
        "Hide part IDs listed in viewer_inspect.parts. An empty array restores all parts.",
        json!({"hidden":ids}),
        &["hidden"],
    );
    add(
        "replay",
        "Replay ordered poses with dt in seconds and optional frame hashes.",
        json!({"frames":{"type":"array","items":frame,"minItems":1,"maxItems":120},"hashes":boolean}),
        &["frames"],
    );
    add(
        "capture",
        "Read a model PNG without UI, default 768 × 768. Use image=false for metadata only.",
        json!({"image":image,"transparent":boolean,"window":{"type":"boolean","const":false},
            "width":{"type":"integer","minimum":64,"maximum":1280,"default":768},
            "height":{"type":"integer","minimum":64,"maximum":1280,"default":768}}),
        &[],
    );
    add(
        "frame",
        "Render a model PNG, default 512 × 512. Use image=false for metadata only.",
        json!({"image":image,"transparent":boolean,"width":dim,"height":dim}),
        &[],
    );
    add(
        "window",
        "Show or hide a service session's window.",
        json!({"visible":boolean}),
        &["visible"],
    );
    add(
        "audio",
        "Set the normalized TTS amplitude. Send zero when speech ends.",
        json!({"amplitude":unit}),
        &["amplitude"],
    );
    add(
        "camera",
        "Control local virtual camera output. Enabling requires modelId and explicit permission.",
        json!({"enabled":boolean}),
        &["enabled"],
    );
    list
}

fn validate(spec: &Value, value: &Value) -> Result<()> {
    if let Some(expected) = spec.get("const") {
        ensure!(value == expected, "Expected {expected}");
    }
    let valid = match spec["type"].as_str() {
        Some("object") => {
            let obj = value.as_object().context("Expected an object")?;
            if let Some(keys) = spec["required"].as_array() {
                for key in keys.iter().filter_map(Value::as_str) {
                    ensure!(obj.contains_key(key), "Missing {key}");
                }
            }
            for (key, v) in obj {
                let field = spec["properties"]
                    .get(key)
                    .unwrap_or(&spec["additionalProperties"]);
                ensure!(field.is_object(), "Unknown argument {key}");
                validate(field, v).with_context(|| format!("Invalid {key}"))?;
            }
            true
        }
        Some("array") => {
            let a = value.as_array().context("Expected an array")?;
            ensure!(
                (spec["minItems"].as_u64().unwrap_or(0)
                    ..=spec["maxItems"].as_u64().unwrap_or(u64::MAX))
                    .contains(&(a.len() as u64)),
                "Invalid array size"
            );
            for item in a {
                validate(&spec["items"], item)?;
            }
            true
        }
        Some("number" | "integer") => value.as_f64().is_some_and(|x| {
            (spec["type"] != "integer" || value.is_u64())
                && x >= spec["minimum"].as_f64().unwrap_or(f64::NEG_INFINITY)
                && x <= spec["maximum"].as_f64().unwrap_or(f64::INFINITY)
        }),
        Some("boolean") => value.is_boolean(),
        Some("string") => value.as_str().is_some_and(|s| {
            (spec["minLength"].is_null() || !s.is_empty())
                && !spec["enum"]
                    .as_array()
                    .is_some_and(|choices| !choices.contains(value))
        }),
        _ => false,
    };
    ensure!(valid, "Expected {} in the specified range", spec["type"]);
    Ok(())
}

fn start(session: &str, args: &Value) -> Result<Value> {
    let path = args["path"].as_str().context("Missing path")?;
    ensure!(
        Path::new(path).is_absolute()
            && !path.replace('\\', "/").starts_with("//")
            && path.to_ascii_lowercase().ends_with(".model3.json"),
        "Expected an absolute local .model3.json path"
    );
    let target = Path::new(path).canonicalize()?;
    ensure!(target.is_file(), "Expected an exported model");
    ensure!(
        Endpoint::read(session).is_err(),
        "Session already exists. Inspect viewer_status or choose a new session"
    );
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.args(["start", path, "--session", session]);
    for (field, flag) in [("observer", "--observer"), ("service", "--service")] {
        if args[field] == true {
            cmd.arg(flag);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW for the console, the viewer controls its own UI.
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait()? {
            bail!("Viewer startup failed ({status}). Check the package or start it from the CLI");
        }
        if let Ok(endpoint) = Endpoint::read(session) {
            ensure!(
                endpoint.pid == child.id(),
                "Another viewer owns the session"
            );
            let state = send(&endpoint, &json!({"op":"status"}))?;
            let loaded = state["path"]
                .as_str()
                .context("Missing active model path")?;
            ensure!(
                Path::new(loaded).canonicalize()? == target && state["modelId"].is_string(),
                "Active model does not match the requested export"
            );
            #[cfg(unix)]
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            return Ok(state);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    bail!("Viewer readiness timeout. Check viewer_status before retrying")
}

fn tool_result(mut result: Value, image: bool) -> Result<Value> {
    let png = result.as_object_mut().and_then(|obj| obj.remove("png"));
    let mut content = vec![json!({"type":"text","text":result.to_string()})];
    if image {
        let data = png.context("Viewer returned no PNG")?;
        ensure!(data.is_string(), "Invalid PNG data");
        content.push(json!({"type":"image","mimeType":"image/png","data":data}));
    }
    Ok(json!({"content":content}))
}

fn invoke(default_session: &str, tool: &Value, mut args: Value) -> Result<Value> {
    validate(&tool["inputSchema"], &args)?;
    let op = tool["name"].as_str().unwrap().trim_start_matches("viewer_");
    let obj = args.as_object_mut().unwrap();
    let name = obj.remove("session");
    let session = name
        .as_ref()
        .and_then(Value::as_str)
        .unwrap_or(default_session);
    session::validate(session)?;
    let image =
        matches!(op, "capture" | "frame") && obj.remove("image") != Some(Value::Bool(false));
    let output = if op == "start" {
        start(session, &args)?
    } else {
        args["op"] = json!(op);
        call(session, args)?
    };
    tool_result(output, image)
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

struct Mcp<'a> {
    session: &'a str,
    catalog: Vec<Value>,
    initialized: bool,
}

impl Mcp<'_> {
    fn dispatch(&mut self, msg: &Value) -> Option<Value> {
        if msg["jsonrpc"] != "2.0" || !msg["method"].is_string() {
            return Some(error(&Value::Null, -32600, "Invalid request"));
        }
        let id = msg.get("id")?; // Notifications never execute tools or produce responses.
        if !(id.is_string() || id.is_i64() || id.is_u64()) {
            return Some(error(&Value::Null, -32600, "Invalid request ID"));
        }
        if msg.get("params").is_some_and(|p| !p.is_object()) {
            return Some(error(id, -32602, "Expected object params"));
        }
        let params = &msg["params"];
        let result = match msg["method"].as_str()? {
            "initialize" => {
                let Some(version) = params["protocolVersion"].as_str() else {
                    return Some(error(id, -32602, "Missing protocolVersion"));
                };
                self.initialized = true;
                let version = if VERSIONS.contains(&version) {
                    version
                } else {
                    VERSIONS[0]
                };
                json!({"protocolVersion":version,"capabilities":{"tools":{"listChanged":false}},
                    "serverInfo":{"name":"kiku-model-viewer","version":env!("CARGO_PKG_VERSION")},
                    "instructions":"Call viewer_status first. Use its modelId and session for every action. Enable virtual camera output only on request."})
            }
            "ping" => json!({}),
            _ if !self.initialized => return Some(error(id, -32002, "Initialize first")),
            "tools/list" => json!({"tools":self.catalog}),
            "tools/call" => {
                let Some(tool) = self.catalog.iter().find(|t| t["name"] == params["name"]) else {
                    return Some(error(id, -32602, "Unknown viewer tool"));
                };
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                if !args.is_object() {
                    return Some(error(id, -32602, "Expected object arguments"));
                }
                invoke(self.session, tool, args).unwrap_or_else(
                    |e| json!({"isError":true,"content":[{"type":"text","text":format!("{e:#}")}]}),
                )
            }
            _ => return Some(error(id, -32601, "Method not found")),
        };
        Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
    }

    fn serve(&mut self, mut input: impl BufRead, mut output: impl Write) -> Result<()> {
        let mut line = Vec::new();
        loop {
            line.clear();
            if input
                .by_ref()
                .take(MAX_BODY as u64 + 1)
                .read_until(b'\n', &mut line)?
                == 0
            {
                return Ok(());
            }
            let response = if line.len() > MAX_BODY {
                if !line.ends_with(b"\n") {
                    input.skip_until(b'\n')?;
                }
                error(&Value::Null, -32600, "Frame too large")
            } else if let Ok(msg) = serde_json::from_slice::<Value>(&line) {
                let Some(response) = self.dispatch(&msg) else {
                    continue;
                };
                response
            } else {
                error(&Value::Null, -32700, "Parse error")
            };
            serde_json::to_writer(&mut output, &response)?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
}

pub fn mcp(session: &str) -> Result<()> {
    session::validate(session)?;
    let mut service = Mcp {
        session,
        catalog: tools(),
        initialized: false,
    };
    service.serve(io::stdin().lock(), io::stdout().lock())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stdio_handshake_notifications_and_fault_recovery() {
        let input = br#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","method":"tools/call","params":{"name":"viewer_start"}}
invalid
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"viewer_close"}}
{"jsonrpc":"2.0","id":4,"method":"ping"}
"#;
        let mut server = Mcp {
            session: "test",
            catalog: tools(),
            initialized: false,
        };
        let mut out = Vec::new();
        server.serve(&input[..], &mut out).unwrap();
        let replies: Vec<Value> = serde_json::Deserializer::from_slice(&out)
            .into_iter()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(replies.len(), 5);
        assert_eq!(replies[0]["result"]["protocolVersion"], "2025-11-25");
        assert_eq!(replies[1]["result"]["tools"].as_array().unwrap().len(), 20);
        assert_eq!(replies[2]["error"]["code"], -32700);
        assert_eq!(replies[3]["error"]["code"], -32602);
        assert_eq!(replies[4]["result"], json!({}));
    }

    #[test]
    fn typed_arguments_cannot_override_the_operation() {
        for (name, args) in [
            ("viewer_status", json!({"op":"close"})),
            ("viewer_replay", json!({"frames":[{"values":{"Eye":true}}]})),
            ("viewer_motion", json!({})),
            ("viewer_frame", json!({"height":20})),
            ("viewer_audio", json!({"amplitude":1.1})),
            ("viewer_camera", json!({"enabled":"yes"})),
            ("viewer_layers", json!({"hidden":[],"selected":["id"]})),
            ("viewer_capture", json!({"window":true})),
        ] {
            let tool = tools().into_iter().find(|t| t["name"] == name).unwrap();
            assert!(validate(&tool["inputSchema"], &args).is_err());
        }
    }

    #[test]
    fn png_is_optional_and_never_duplicated_in_text() {
        let data = json!({"png":"encoded","width":512});
        let reply = tool_result(data.clone(), true).unwrap();
        assert_eq!(reply["content"][1]["data"], "encoded");
        assert_eq!(reply["content"][0]["text"], "{\"width\":512}");
        assert!(!tool_result(data, false)
            .unwrap()
            .to_string()
            .contains("encoded"));
    }
}
