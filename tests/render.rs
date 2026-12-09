//! Render regression tests for the UI layer.
//!
//! Renders all five views through the real `ui::draw` entry point via a
//! ratatui TestBuffer, across filtering states and empty/populated data, so
//! layout-indexing bugs (e.g. conditional chunks indexed unconditionally)
//! fail `cargo test` instead of panicking in the field.

use basalt_tui::state::{
    App, ConnState, ExpertsInfo, GpuInfo, Instance, LogFilter, RequestInfo, TotalsInfo, View,
};
use basalt_tui::ui;
use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};
use serde_json::json;

/// Render one app state through the full draw path into a TestBuffer.
fn render(app: &App, width: u16, height: u16) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
    term.draw(|f| ui::draw(app, f)).expect("draw");
    term.backend().buffer().clone()
}

/// Flat text of the buffer, for content assertions.
fn buf_text(buf: &Buffer) -> String {
    buf.content().iter().map(|c| c.symbol()).collect()
}

/// One instance, no data at all (the "waiting for data" state).
fn empty_app() -> App {
    App::new(vec![Instance::new("empty", "http://empty.invalid")])
}

/// One instance fully populated: requests, slots, logs, GPUs, totals.
fn populated_app() -> App {
    let mut app = App::new(vec![Instance::new("populated", "http://populated.invalid")]);
    let inst = app.active_instance_mut();
    inst.conn = ConnState::Live;
    inst.loaded = Some(true);
    inst.model = Some("TestModel".into());
    inst.live_state = Some("RUNNING".into());
    inst.decode_tps = Some(250.5);
    inst.prefill_tps = Some(1800.0);
    inst.experts = Some(ExpertsInfo {
        vram: Some(0.6),
        pcie: Some(0.25),
        ram: Some(0.15),
    });
    inst.gpus = vec![
        GpuInfo {
            index: 0,
            util: Some(87.0),
            temp: Some(64.0),
            power: Some(320.0),
            power_limit: Some(400.0),
            mem_used: Some(60_000.0),
            mem_total: Some(80_000.0),
            pcie_rx_mb: Some(120.0),
            pcie_tx_mb: Some(90.0),
            sm_clock: Some(1800),
            mem_clock: Some(1500),
            throttle: String::new(),
        },
        // Second GPU with sparse data: exercises the "—" fallbacks.
        GpuInfo {
            index: 1,
            util: None,
            temp: None,
            power: None,
            power_limit: None,
            mem_used: None,
            mem_total: None,
            pcie_rx_mb: None,
            pcie_tx_mb: None,
            sm_clock: None,
            mem_clock: None,
            throttle: "thermal".into(),
        },
    ];
    inst.cpu_util = Some(35.0);
    inst.ram_used = Some(24_000.0);
    inst.ram_total = Some(64_000.0);
    inst.requests = vec![
        RequestInfo {
            id: "req-aaa".into(),
            path: "/v1/chat/completions".into(),
            slot: Some(0),
            time: 1_733_700_000.0,
            duration_s: Some(12.5),
            output_tokens: Some(256),
            decode_tok_s: Some(20.5),
        },
        RequestInfo {
            id: "req-bbb".into(),
            path: "/v1/completions".into(),
            slot: None,
            time: 1_733_700_060.0,
            duration_s: None,
            output_tokens: None,
            decode_tok_s: None,
        },
    ];
    inst.totals = Some(TotalsInfo {
        requests: 42,
        prompt: 12_345,
        written: 678,
        since: 1_733_600_000,
    });
    inst.slots = Some(json!([
        {
            "id": 0,
            "state": "loading",
            "tok_s": 20.5,
            "ctx_used": 2048.0,
            "n_ctx": 8192.0,
            "drafts_offered": 10,
            "drafts_accepted": 7,
            "hit": { "vram": 0.6, "peer": 0.25, "cpu": 0.15, "lookups_s": 42.0 }
        },
        {
            "id": 1,
            "state": "idle",
            "tok_s": 0.0
        }
    ]));
    inst.logs = Some(json!({"lines": [
        { "t": 1_733_700_000.0, "lvl": "info",  "src": "engine", "msg": "model loaded" },
        { "t": 1_733_700_010.0, "lvl": "warn",  "src": "engine", "msg": "cache evicted" },
        { "t": 1_733_700_020.0, "lvl": "error", "src": "api",    "msg": "request failed" }
    ]}));
    app.rings.push_metrics(&app.instances[0]);
    app
}

/// All five views must render without panicking in both filtering states,
/// with empty and populated data, at normal terminal size.
#[test]
fn every_view_renders_in_both_filtering_states() {
    for view in View::ALL {
        for filtering in [false, true] {
            for app in [empty_app(), populated_app()] {
                let mut app = app;
                app.view = view;
                app.filtering = filtering;
                if filtering {
                    app.filter = "chat".into();
                }
                let buf = render(&app, 120, 32);
                let text = buf_text(&buf);
                assert!(
                    !text.trim().is_empty(),
                    "view {view:?} filtering={filtering} drew nothing"
                );
            }
        }
    }
}

/// Narrow terminals take the compact path; every view must survive it too.
#[test]
fn every_view_renders_narrow() {
    for view in View::ALL {
        for app in [empty_app(), populated_app()] {
            let mut app = app;
            app.view = view;
            let buf = render(&app, 60, 16);
            assert!(
                !buf_text(&buf).trim().is_empty(),
                "view {view:?} drew nothing at narrow width"
            );
        }
    }
}

/// Requests view specifics: panel title reflects the filtered count, and the
/// filter prompt appears only while filtering (the original crash site).
#[test]
fn requests_view_panel_and_filter_prompt() {
    // Non-filtering: table panel shown, no filter prompt row.
    let mut app = populated_app();
    app.view = View::Requests;
    app.filtering = false;
    let text = buf_text(&render(&app, 120, 32));
    assert!(text.contains("Requests — 2 shown"), "panel title missing");
    assert!(text.contains("req-aaa") && text.contains("req-bbb"));
    assert!(!text.contains("chat_"), "filter prompt leaked while not filtering");

    // Filtering with a match: filtered count and prompt row.
    let mut app = populated_app();
    app.view = View::Requests;
    app.filtering = true;
    app.filter = "chat".into();
    let text = buf_text(&render(&app, 120, 32));
    assert!(text.contains("Requests — 1 shown"), "filtered count wrong");
    assert!(text.contains("chat_"), "filter prompt row missing");
    assert!(text.contains("req-aaa"), "matching request row missing");
    assert!(!text.contains("req-bbb"), "non-matching request row leaked");

    // Empty data still renders the panel.
    let mut app = empty_app();
    app.view = View::Requests;
    app.filtering = false;
    let text = buf_text(&render(&app, 120, 32));
    assert!(text.contains("Requests — 0 shown"), "empty-state title missing");
}

/// Logs view specifics: warnings-only filter hides info lines.
#[test]
fn logs_view_respects_log_filter() {
    let mut app = populated_app();
    app.view = View::Logs;
    app.log_filter = LogFilter::Warnings;
    let text = buf_text(&render(&app, 120, 32));
    assert!(text.contains("cache evicted") && text.contains("request failed"));
    assert!(!text.contains("model loaded"), "info line shown under warnings filter");
}
