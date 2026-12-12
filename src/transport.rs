//! Authenticated loopback control. Only the viewer thread touches the model.

mod protocol;
mod session;

use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use session::{Endpoint, Lease};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Response};

pub use protocol::mcp;

const MAX_BODY: usize = 1 << 20;
const MAX_REPLY: usize = 96 << 20;

pub struct Request {
    pub body: Value,
    pub reply: mpsc::Sender<Result<Value>>,
}

pub struct Server {
    pub port: u16,
    stopping: Arc<AtomicBool>,
    workers: Vec<thread::JoinHandle<()>>,
    _lease: Lease,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Release);
        // Let the final close acknowledgement flush. A hung client must not hold up the UI.
        let deadline = Instant::now() + Duration::from_millis(500);
        while self.workers.iter().any(|w| !w.is_finished()) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
    }
}

pub fn serve(session: &str, port: u16, tx: mpsc::Sender<Request>) -> Result<Server> {
    session::validate(session)?;
    let http = Arc::new(
        tiny_http::Server::http((Ipv4Addr::LOCALHOST, port))
            .map_err(|e| anyhow::anyhow!("Cannot bind local viewer: {e}"))?,
    );
    let port = http
        .server_addr()
        .to_ip()
        .context("Missing loopback address")?
        .port();
    let endpoint = Endpoint::new(session, port)?;
    let mut server = Server {
        port,
        stopping: Arc::new(AtomicBool::new(false)),
        workers: Vec::new(),
        _lease: Lease::publish(&endpoint)?,
    };
    let bearer = Arc::new(format!("Bearer {}", endpoint.key));
    for _ in 0..3 {
        let (http, bearer, stopping, tx) = (
            http.clone(),
            bearer.clone(),
            server.stopping.clone(),
            tx.clone(),
        );
        server.workers.push(
            thread::Builder::new()
                .name("viewer-api".into())
                .spawn(move || {
                    while !stopping.load(Ordering::Acquire) {
                        match http.recv_timeout(Duration::from_millis(50)) {
                            Ok(Some(req)) => handle(req, port, &bearer, &tx, &stopping),
                            Ok(None) => continue,
                            Err(_) => break,
                        }
                    }
                })?,
        );
    }
    Ok(server)
}

fn header<'a>(headers: &'a [Header], key: &'static str) -> Option<&'a str> {
    let mut matches = headers.iter().filter(|h| h.field.equiv(key));
    let first = matches.next()?.value.as_str();
    matches.next().is_none().then_some(first)
}

fn authorized(headers: &[Header], port: u16, bearer: &str) -> bool {
    let Some(value) = header(headers, "Authorization") else {
        return false;
    };
    !headers.iter().any(|h| h.field.equiv("Origin"))
        && header(headers, "Host").is_some_and(|host| host == format!("127.0.0.1:{port}"))
        && value.len() == bearer.len()
        && value
            .bytes()
            .zip(bearer.bytes())
            .fold(0u8, |diff, (a, b)| diff | (a ^ b))
            == 0
}

fn respond(req: tiny_http::Request, code: u16, body: Value) {
    let response = Response::from_data(body.to_string().into_bytes())
        .with_status_code(code)
        .with_chunked_threshold(usize::MAX)
        .with_header(Header::from_bytes("Content-Type", "application/json; charset=utf-8").unwrap())
        .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap());
    let _ = req.respond(response);
}

fn handle(
    mut req: tiny_http::Request,
    port: u16,
    bearer: &str,
    tx: &mpsc::Sender<Request>,
    stopping: &AtomicBool,
) {
    let fail = |req, code, error: &str| respond(req, code, json!({"ok":false, "error":error}));
    if req.method() != &Method::Post || req.url() != "/v1" {
        return fail(req, 405, "POST /v1 required");
    }
    if !req.remote_addr().is_some_and(|a| a.ip().is_loopback())
        || !authorized(req.headers(), port, bearer)
    {
        return fail(req, 403, "Unauthorized");
    }
    if !header(req.headers(), "Content-Type").is_some_and(|s| {
        s.split(';')
            .next()
            .unwrap_or("")
            .trim()
            .eq_ignore_ascii_case("application/json")
    }) {
        return fail(req, 415, "Expected application/json");
    }
    if req.body_length().is_some_and(|n| n > MAX_BODY) {
        return fail(req, 413, "Request too large");
    }
    let mut bytes = Vec::new();
    if req
        .as_reader()
        .take(MAX_BODY as u64 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return fail(req, 400, "Invalid request body");
    }
    if bytes.len() > MAX_BODY {
        return fail(req, 413, "Request too large");
    }
    let Ok(body) = serde_json::from_slice::<Value>(&bytes) else {
        return fail(req, 400, "Invalid JSON");
    };
    if let Err(e) = check_body(&body) {
        return fail(req, 400, &e.to_string());
    }
    let (reply, result) = mpsc::channel();
    if stopping.load(Ordering::Acquire) || tx.send(Request { body, reply }).is_err() {
        return fail(req, 503, "Viewer closed");
    }
    match result.recv_timeout(Duration::from_secs(50)) {
        Ok(Ok(value)) => respond(req, 200, json!({"ok":true, "result":value})),
        Ok(Err(e)) => fail(req, 400, &e.to_string()),
        Err(mpsc::RecvTimeoutError::Disconnected) => fail(req, 503, "Viewer closed"),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            fail(req, 504, "Viewer timed out. Check status before retrying")
        }
    }
}

/// A studio owns this process. Losing the private pipe also stops its camera.
pub fn studio_pipe(tx: mpsc::Sender<Request>) {
    use std::io::BufRead;
    let mut input = std::io::stdin().lock();
    let mut out = std::io::stdout().lock();
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        let Ok(n) = input
            .by_ref()
            .take(MAX_BODY as u64 + 1)
            .read_until(b'\n', &mut bytes)
        else {
            break;
        };
        if n == 0 || n > MAX_BODY || !bytes.ends_with(b"\n") {
            break;
        }
        let mut closing = false;
        let result = (|| -> Result<Value> {
            let body: Value = serde_json::from_slice(&bytes)?;
            check_body(&body)?;
            closing = body["op"] == "close";
            let (reply, rx) = mpsc::channel();
            tx.send(Request { body, reply })
                .map_err(|_| anyhow::anyhow!("Viewer closed"))?;
            rx.recv_timeout(Duration::from_secs(30))
                .context("Studio request timed out")?
        })();
        let response = match result {
            Ok(value) => json!({"ok":true,"result":value}),
            Err(error) => {
                closing = false;
                json!({"ok":false,"error":error.to_string()})
            }
        };
        if writeln!(out, "{response}")
            .and_then(|_| out.flush())
            .is_err()
        {
            break;
        }
        if closing {
            return;
        }
    }
    let _ = tx.send(Request {
        body: json!({"op":"close"}),
        reply: mpsc::channel().0,
    });
}

fn check_body(body: &Value) -> Result<()> {
    let op = body["op"].as_str().context("Expected an operation")?;
    let identity = body.get("modelId");
    if identity.is_some() || (op == "camera" && body["enabled"] == true) {
        ensure!(
            identity
                .and_then(Value::as_str)
                .is_some_and(|id| !id.trim().is_empty()),
            "Pass modelId from status before enabling the camera"
        );
    }
    match op {
        "camera" => ensure!(body["enabled"].is_boolean(), "Expected enabled"),
        "capture" if body["window"] == true => {
            bail!("Only model captures without UI are supported")
        }
        "audio" => ensure!(
            body["amplitude"]
                .as_f64()
                .is_some_and(|v| (0.0..=1.0).contains(&v)),
            "Expected amplitude between 0 and 1"
        ),
        "start" => bail!("Start is a local launcher action"),
        _ => {}
    }
    Ok(())
}

/// Returns the unwrapped result of a command to the named local viewer.
pub fn call(session: &str, body: Value) -> Result<Value> {
    send(&Endpoint::read(session)?, &body)
}

fn send(endpoint: &Endpoint, body: &Value) -> Result<Value> {
    check_body(body)?;
    let status = body["op"] == "status";
    let body = serde_json::to_vec(body)?;
    ensure!(body.len() <= MAX_BODY, "Request too large");
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, endpoint.port));
    // A numeric address and a direct socket keep credentials out of proxies and redirects.
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))?;
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    stream.set_nodelay(true)?;
    write!(
        stream,
        "POST /v1 HTTP/1.0\r\nHost: {addr}\r\nAuthorization: Bearer {}\r\n\
        Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        endpoint.key,
        body.len()
    )?;
    stream.write_all(&body)?;
    let mut reply = Vec::new();
    stream.take(MAX_REPLY as u64 + 1).read_to_end(&mut reply)?;
    ensure!(reply.len() <= MAX_REPLY, "Reply too large");
    let result = parse_reply(&reply)?;
    if status {
        ensure!(result["pid"] == endpoint.pid, "Unexpected viewer process");
    }
    Ok(result)
}

fn parse_reply(reply: &[u8]) -> Result<Value> {
    let end = reply
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .context("Invalid viewer HTTP reply")?;
    let status = std::str::from_utf8(&reply[..end])?
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .context("Missing HTTP status")?;
    let mut value: Value =
        serde_json::from_slice(&reply[end + 4..]).context("Invalid viewer JSON reply")?;
    if status != "200" || value["ok"] != true {
        bail!(
            "{}",
            value["error"].as_str().unwrap_or("Viewer request failed")
        );
    }
    Ok(value.get_mut("result").context("No viewer result")?.take())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_browser_and_ambiguous_headers() {
        let mut headers = vec![
            Header::from_bytes("host", "127.0.0.1:42").unwrap(),
            Header::from_bytes("Authorization", "Bearer fixture").unwrap(),
        ];
        assert!(authorized(&headers, 42, "Bearer fixture"));
        assert!(!authorized(&headers, 43, "Bearer fixture"));
        assert!(!authorized(&headers, 42, "Bearer changed"));
        headers.push(headers[1].clone());
        assert!(!authorized(&headers, 42, "Bearer fixture"));
        headers.pop();
        headers.push(Header::from_bytes("origin", "null").unwrap());
        assert!(!authorized(&headers, 42, "Bearer fixture"));
    }

    #[test]
    fn validates_camera_and_audio_before_dispatch() {
        assert!(check_body(&json!({"op":"camera","enabled":true})).is_err());
        assert!(check_body(&json!({"op":"camera","enabled":true,"modelId":"id"})).is_ok());
        assert!(check_body(&json!({"op":"camera","enabled":false})).is_ok());
        for bad in [json!(-1), json!(1.1), json!(false), json!("1")] {
            assert!(check_body(&json!({"op":"audio","amplitude":bad})).is_err());
        }
        assert!(check_body(&json!({"op":"audio","amplitude":0.5})).is_ok());
    }

    #[test]
    fn only_a_success_envelope_yields_a_result() {
        let good = b"HTTP/1.0 200 OK\r\n\r\n{\"ok\":true,\"result\":{\"a\":1}}";
        assert_eq!(parse_reply(good).unwrap(), json!({"a":1}));
        let bad = b"HTTP/1.1 403 Forbidden\r\n\r\n{\"ok\":false,\"error\":\"Denied\"}";
        assert_eq!(parse_reply(bad).unwrap_err().to_string(), "Denied");
        assert!(parse_reply(b"HTTP/1.1 200 OK\r\n\r\n{}").is_err());
    }
}
