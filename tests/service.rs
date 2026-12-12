//! Opt-in smoke test of the native executable. Frames stay in memory.
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_kiku-model-viewer");

// Keep ownership of each subprocess across failed assertions and timeouts.
struct Process(Child);

impl Process {
    fn wait(&mut self, timeout: Duration) -> Result<ExitStatus> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = self.0.try_wait()? {
                return Ok(status);
            }
            ensure!(Instant::now() < deadline, "Viewer test process timed out");
            thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}

struct Service {
    name: String,
    process: Process,
    model_id: Option<String>,
}

impl Service {
    fn start() -> Result<Self> {
        let model = PathBuf::from(
            std::env::var_os("KIKU_TEST_MODEL")
                .context("Set KIKU_TEST_MODEL to an authorized .model3.json export")?,
        );
        ensure!(
            model.is_file() && model.to_string_lossy().ends_with(".model3.json"),
            "Invalid test manifest"
        );
        let name = format!("test-{:032x}", rand::random::<u128>());
        let process = Process(
            Command::new(BIN)
                .arg("start")
                .arg(&model)
                .args(["--service", "--session", &name])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?,
        );
        let mut service = Self {
            name,
            process,
            model_id: None,
        };
        let deadline = Instant::now() + Duration::from_secs(60);
        while Instant::now() < deadline {
            ensure!(
                service.process.0.try_wait()?.is_none(),
                "Viewer exited during startup"
            );
            if let Ok(state) = service.call(json!({"op":"status"})) {
                ensure!(
                    state["pid"] == service.process.0.id(),
                    "Unexpected session owner"
                );
                let path = PathBuf::from(state["path"].as_str().context("Missing path")?);
                ensure!(
                    path.canonicalize()? == model.canonicalize()?,
                    "Unexpected active model"
                );
                let id = state["modelId"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .context("Missing model ID")?;
                service.model_id = Some(id.to_owned());
                return Ok(service);
            }
            thread::sleep(Duration::from_millis(100));
        }
        bail!("Viewer did not become ready")
    }

    fn exchange(&self, args: &[&str], input: &[Value]) -> Result<Vec<Value>> {
        let mut child = Process(
            Command::new(BIN)
                .args(args)
                .args(["--session", &self.name])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()?,
        );
        let mut stdout = child.0.stdout.take().unwrap();
        // Drain output while polling for completion. An image can exceed the pipe capacity.
        let reader = thread::spawn(move || {
            let mut data = Vec::new();
            stdout.read_to_end(&mut data).map(|_| data)
        });
        let mut stdin = child.0.stdin.take().unwrap();
        for msg in input {
            serde_json::to_writer(&mut stdin, msg)?;
            stdin.write_all(b"\n")?;
        }
        drop(stdin);
        let status = child.wait(Duration::from_secs(65))?;
        let data = reader
            .join()
            .map_err(|_| anyhow::anyhow!("Failed to read viewer response"))??;
        ensure!(status.success(), "Viewer client exited with {status}");
        Ok(serde_json::Deserializer::from_slice(&data)
            .into_iter()
            .collect::<serde_json::Result<_>>()?)
    }

    fn call(&self, body: Value) -> Result<Value> {
        let mut results = self.exchange(&["call", "-"], &[body])?;
        ensure!(results.len() == 1, "Expected one CLI response");
        Ok(results.remove(0))
    }

    fn first_axis(&self) -> Result<(String, f64, f64)> {
        let mut offset = 0;
        loop {
            let page = self.call(
                json!({"op":"inspect","section":"parameters","modelId":self.model_id,
                "offset":offset,"limit":250}),
            )?;
            let rows = page["parameters"]
                .as_array()
                .context("Missing parameter list")?;
            for p in rows {
                let min = p["min"].as_f64().context("Missing minimum")?;
                let max = p["max"].as_f64().context("Missing maximum")?;
                if max > min {
                    return Ok((
                        p["id"].as_str().context("Missing parameter ID")?.to_owned(),
                        min,
                        max,
                    ));
                }
            }
            offset += rows.len();
            ensure!(
                !rows.is_empty() && (offset as u64) < page["parametersTotal"].as_u64().unwrap_or(0),
                "Choose a test package with a movable parameter"
            );
        }
    }

    fn close(&mut self) -> Result<()> {
        self.call(json!({"op":"close","modelId":self.model_id}))?;
        ensure!(
            self.process.wait(Duration::from_secs(8))?.success(),
            "Viewer failed on shutdown"
        );
        Ok(())
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        if self.model_id.is_some() && matches!(self.process.0.try_wait(), Ok(None)) {
            let _ = self.close();
        }
        // Process::drop also reaps an unresponsive or partially initialized child.
    }
}

fn tool(id: u32, op: &str, args: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"tools/call",
        "params":{"name":format!("viewer_{op}"),"arguments":args}})
}

fn text(result: &Value) -> Result<Value> {
    ensure!(result["isError"] != true, "MCP tool failed");
    Ok(serde_json::from_str(
        result["content"][0]["text"]
            .as_str()
            .context("Missing MCP text")?,
    )?)
}

#[test]
#[ignore = "Needs KIKU_TEST_MODEL and a graphics adapter"]
fn service_cli_and_mcp() -> Result<()> {
    let mut service = Service::start()?;
    let identity = json!({"modelId":service.model_id});
    let (axis, min, max) = service.first_axis()?;
    let state = service.call(json!({"op":"status","modelId":service.model_id}))?;
    let initial = state["values"][&axis]
        .as_f64()
        .context("Missing status value")?;
    let target = if initial - min > max - initial {
        min
    } else {
        max
    };
    let replies = service.exchange(&["mcp"], &[
        json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25",
            "capabilities":{},"clientInfo":{"name":"service-test","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        tool(1, "status", identity.clone()),
        tool(2, "inspect", json!({"section":"parameters","modelId":service.model_id})),
        tool(3, "frame", json!({"transparent":true,"modelId":service.model_id})),
        tool(4, "pose", json!({"values":{(axis.clone()):target},"modelId":service.model_id})),
        tool(5, "status", identity.clone()),
        tool(6, "reset", json!({"modelId":"intentionally-wrong-model-id"})),
        tool(7, "status", identity.clone()),
        tool(8, "reset", identity.clone()),
        tool(9, "status", identity),
        tool(10, "frame", json!({"width":64,"height":64,"image":false,"modelId":service.model_id})),
    ])?;
    ensure!(replies.len() == 11, "Unexpected number of MCP replies");
    for (index, reply) in replies.iter().enumerate() {
        ensure!(
            reply["id"] == index && reply["result"].is_object(),
            "Bad MCP response {index}"
        );
        ensure!(
            (reply["result"]["isError"] == true) == (index == 6),
            "Unexpected tool result {index}"
        );
    }
    let result = |i: usize| &replies[i]["result"];
    let inspected = text(result(2))?;
    ensure!(
        inspected["parameters"].is_array() && inspected["parts"].is_array(),
        "Missing inspected axes or parts"
    );
    ensure!(
        result(6)["content"][0]["text"]
            .as_str()
            .is_some_and(|s| s.contains("modelId")),
        "Expected a model identity error"
    );
    for (i, expected) in [(1, initial), (5, target), (7, target), (9, initial)] {
        let status = text(result(i))?;
        ensure!(
            status["pid"] == service.process.0.id() && status["modelId"] == state["modelId"],
            "Session switched during test"
        );
        ensure!(
            status["camera"]["active"] == false
                && status["service"] == true
                && status["visible"] == false,
            "Expected a hidden service with camera off"
        );
        let actual = status["values"][&axis]
            .as_f64()
            .context("Missing pose value")?;
        ensure!(
            (actual - expected).abs() <= 1e-5 * (max - min),
            "Pose mismatch in response {i}"
        );
    }
    let frame = text(result(3))?;
    ensure!(
        frame["transparent"] == true
            && frame["width"] == 512
            && frame["height"] == 512
            && frame["modelId"] == state["modelId"],
        "Unexpected transparent frame"
    );
    let image = &result(3)["content"][1];
    ensure!(
        image["type"] == "image" && image["mimeType"] == "image/png",
        "Expected MCP PNG"
    );
    let png = STANDARD.decode(image["data"].as_str().context("Missing PNG bytes")?)?;
    let decoded = image::load_from_memory_with_format(&png, image::ImageFormat::Png)?;
    ensure!(
        decoded.width() == 512 && decoded.height() == 512 && decoded.color().has_alpha(),
        "Unexpected PNG dimensions or format"
    );
    ensure!(
        result(10)["content"]
            .as_array()
            .is_some_and(|c| c.len() == 1)
            && text(result(10))?.get("png").is_none(),
        "Metadata-only frame included image data"
    );
    service.close()
}
