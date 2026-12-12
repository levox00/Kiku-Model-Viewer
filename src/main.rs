mod camera;
mod controls;
mod engine;
mod panel;
mod playback;
mod scene;
mod transport;

use anyhow::{anyhow, bail, ensure, Context, Result};
use std::{io::Read, sync::mpsc};

fn brand() -> &'static str {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../brand.json")).expect("Invalid brand.json");
        config["name"]
            .as_str()
            .filter(|n| !n.trim().is_empty())
            .expect("Expected brand name")
            .to_owned()
    })
}

const HELP: &str = "Kiku Model Viewer
  kiku-model-viewer [start] [PATH.model3.json] [--session NAME] [--port N] [--service] [--observer]
  kiku-model-viewer call JSON_OR_DASH [--session NAME]
  kiku-model-viewer mcp [--session NAME]
  kiku-model-viewer status|close [--session NAME]";

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mut opt = engine::Options {
        session: "default".into(),
        port: 0,
        model: None,
        service: false,
        observer: false,
        pipe: false,
    };
    let mut words = vec![];
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--session" => opt.session = args.next().context("Missing session")?,
            "--port" => opt.port = args.next().context("Missing port")?.parse()?,
            "--service" => opt.service = true,
            "--studio-pipe" => opt.pipe = true,
            "--observer" => opt.observer = true,
            "--help" | "-h" => {
                println!("{HELP}");
                return Ok(());
            }
            "--version" | "-V" => {
                println!("Kiku Model Viewer {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            _ if arg.starts_with("--") => bail!("Unknown option {arg}"),
            _ => words.push(arg),
        }
    }
    let verb = words.first().map(String::as_str).unwrap_or("start");
    match verb {
        "mcp" => return transport::mcp(&opt.session),
        "status" | "close" | "call" => {
            let body = if verb == "call" {
                let raw = words.get(1).context("Expected JSON or - for stdin")?;
                let mut input = String::new();
                if raw == "-" {
                    std::io::stdin()
                        .take(1_048_577)
                        .read_to_string(&mut input)?;
                } else {
                    input = raw.clone();
                }
                serde_json::from_str(input.trim_start_matches('\u{feff}'))?
            } else {
                serde_json::json!({"op":verb})
            };
            println!("{}", transport::call(&opt.session, body)?);
            return Ok(());
        }
        "start" => {
            ensure!(words.len() <= 2, "{HELP}");
            opt.model = words.get(1).map(Into::into);
        }
        _ => {
            ensure!(words.len() == 1 && verb.ends_with(".model3.json"), "{HELP}");
            opt.model = Some(verb.into());
        }
    }
    ensure!(
        opt.model.is_some() || (!opt.service && !opt.observer),
        "Supply a model for background or observer mode"
    );
    ensure!(
        !opt.pipe || (opt.service && !opt.observer),
        "Studio requires a dedicated service session"
    );
    let (windows, rx) = mpsc::channel();
    let (tx, actions) = mpsc::channel();
    let worker = std::thread::Builder::new()
        .name("model".into())
        .stack_size(8 << 20)
        .spawn(move || engine::run(opt, windows, actions))?;
    let mut window_error = None;
    for window in rx {
        if let Err(error) = panel::run(window, tx.clone()) {
            let _ = tx.send(serde_json::json!({"op":"close"}));
            window_error = Some(error);
            break;
        }
    }
    worker
        .join()
        .map_err(|_| anyhow!("Rendering thread failed"))??;
    if let Some(error) = window_error {
        return Err(error);
    }
    Ok(())
}
