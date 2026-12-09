//! Hand-rolled hermetic mock Basalt server for integration tests.
//! Binds 127.0.0.1:0, serves sample GETs + action POSTs, records requests.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;

pub struct MockServer {
    pub url: String,
    pub requests: Arc<Mutex<Vec<String>>>,
}

impl MockServer {
    /// Start the mock on an ephemeral port; the listener thread runs for the
    /// life of the test process.
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let addr = listener.local_addr().expect("mock addr");
        let requests: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let reqs = requests.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    continue;
                };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let parts: Vec<&str> = line.trim().split_whitespace().collect();
                if parts.len() < 2 {
                    continue;
                }
                let method = parts[0].to_string();
                let path = parts[1].to_string();
                reqs.lock().unwrap().push(format!("{method} {path}"));
                // Drain headers; bodies are not needed for these routes.
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 {
                        break;
                    }
                    if h.trim().is_empty() {
                        break;
                    }
                }
                let (status, body) = route(&method, &path);
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        MockServer {
            url: format!("http://{addr}"),
            requests,
        }
    }
}

fn route(method: &str, path: &str) -> (&'static str, String) {
    let p = path.split('?').next().unwrap_or(path);
    match (method, p) {
        ("GET", "/metrics") => ("200 OK", sample_metrics()),
        ("GET", "/health") => (
            "200 OK",
            r#"{"status":"ok","loaded":true,"model":"MockModel"}"#.to_string(),
        ),
        ("GET", "/slots") => ("200 OK", sample_slots()),
        ("GET", _) if p.starts_with("/api/logs") => ("200 OK", sample_logs()),
        ("POST", "/unload") => ("200 OK", r#"{"ok":true}"#.to_string()),
        ("POST", "/load") => ("200 OK", r#"{"ok":true}"#.to_string()),
        ("POST", "/sleep") => ("200 OK", r#"{"ok":true}"#.to_string()),
        ("POST", "/wake") => ("200 OK", r#"{"ok":true}"#.to_string()),
        ("POST", "/api/monitor/clear") => ("200 OK", r#"{"ok":true}"#.to_string()),
        _ => ("404 Not Found", "{}".to_string()),
    }
}

fn sample_metrics() -> String {
    r#"{
        "engine": {"model": "MockModel", "expert_slots": 900, "expert_total": 1000},
        "live": {"state": "idle", "tok_s": 250.5, "prefill_tok_s_mean": 1800.0},
        "requests": [
            {"id": "r_10", "path": "/v1/chat/completions", "slot": 0, "time": 100.0,
             "duration_s": 2.5, "output_tokens": 500, "decode_tok_s": 250.5,
             "prompt_tokens": 900, "prompt_ms": 500.0}
        ],
        "totals": {"requests": 10, "prompt": 9000, "written": 500, "since": 50},
        "experts_map": {
            "total": 8, "window_s": 5.0,
            "tier": [0, 1, 2, 3, 0, 1, 2, 0],
            "routed": [12.0, 3.0, 7.0, 1.0, 20.0, 0.5, 4.0, 9.0],
            "recent": [0.5, 2.0, 1.5, 3.0, 0.2, 4.0, 1.0, 2.5]
        },
        "hardware": {
            "cpu": 33.0, "ram_used": 1024.0, "ram_total": 2048.0,
            "gpus": [{
                "index": 0, "util": 42, "temp": 50, "power": 100.0, "power_limit": 300.0,
                "mem_used": 1000.0, "mem_total": 2000.0, "pcie_rx_mb": 10.0,
                "pcie_tx_mb": 5.0, "sm_clock": 2800, "mem_clock": 14000, "throttle": ""
            }]
        }
    }"#
    .to_string()
}

fn sample_slots() -> String {
    r#"[
        {"id": 0, "n_ctx": 4096, "state": "idle", "tok_s": 0.0, "ctx_used": 1024,
         "drafts_offered": 100, "drafts_accepted": 75,
         "hit": {"vram": 0.9, "peer": 0.05, "cpu": 0.05, "lookups_s": 3}}
    ]"#
    .to_string()
}

fn sample_logs() -> String {
    r#"{"lines": [
        {"id": 1, "t": 100.0, "src": "srv", "lvl": "info", "msg": "hello"},
        {"id": 2, "t": 101.0, "src": "eng", "lvl": "warn", "msg": "careful"}
    ], "last": 2}"#
        .to_string()
}
