//! Render regression tests for the v2 dense single-view dashboard.
//!
//! Renders the dashboard through the real `ui::draw` entry point via a
//! ratatui TestBuffer: with/without the logs panel, with/without the
//! requests filter, empty and populated data, and the narrow-width paths,
//! so layout-indexing bugs (e.g. conditional chunks indexed unconditionally)
//! fail `cargo test` instead of panicking in the field.

use basalt_tui::state::{
    App, ConnState, ExpertsInfo, ExpertsMap, GpuInfo, Instance, LogFilter, RequestInfo, TotalsInfo,
    View,
};
use basalt_tui::ui;
use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};
use serde_json::json;

/// Render one app state through the full draw path into a TestBuffer.
fn render(app: &mut App, width: u16, height: u16) -> Buffer {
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
    // v2.1: 640 sampled experts (stride-sampling path in the map panel).
    let n = 640usize;
    inst.experts_map = Some(ExpertsMap {
        total: 640,
        window_s: 5.0,
        tier: (0..n).map(|i| (i % 4) as i64).collect(),
        routed: (0..n).map(|i| (i % 17) as f64).collect(),
        recent: (0..n).map(|i| if i % 5 == 0 { 0.5 } else { 3.0 }).collect(),
    });
    inst.gpus = vec![
        GpuInfo {
            index: 0,
            // r11: head/sub slots — model name + architecture; fan is
            // the dynamic slot the engine may not report.
            name: Some("Test GPU 0".into()),
            arch: Some("TestArch".into()),
            fan: Some(42.0),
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
            // r11: every slot degrades to placeholders.
            name: None,
            arch: None,
            fan: None,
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
    // r11: host statics + experts head-sub inputs for the fixture.
    inst.cpu_name = Some("Test CPU".into());
    inst.cores = Some(8);
    inst.threads = Some(16);
    inst.driver = Some("555.00".into());
    inst.cuda = Some("12.9".into());
    inst.expert_resident = Some(600);
    inst.expert_total = Some(640);
    inst.metrics_at = Some(std::time::Instant::now());
    inst.requests = vec![
        RequestInfo {
            id: "req-aaa".into(),
            path: "/v1/chat/completions".into(),
            slot: Some(0),
            time: 1_733_700_000.0,
            duration_s: Some(12.5),
            output_tokens: Some(256),
            decode_tok_s: Some(20.5),
            prompt_tokens: Some(117898),
            reused: Some(117608),
            ttft_s: Some(0.34),
            hit_rate: Some(0.889),
            finish: Some("stop".into()),
        },
        RequestInfo {
            id: "req-bbb".into(),
            path: "/v1/completions".into(),
            slot: None,
            time: 1_733_700_060.0,
            duration_s: None,
            output_tokens: None,
            decode_tok_s: None,
            prompt_tokens: None,
            reused: None,
            ttft_s: None,
            hit_rate: None,
            finish: None,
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

/// Task 1: the View enum is four drill-down tabs defaulting to Requests,
/// with wrap-around next/prev navigation and non-empty labels.
#[test]
fn view_is_four_drilldowns_defaulting_to_requests() {
    assert_eq!(
        View::ALL,
        [View::Requests, View::Slots, View::Hardware, View::Logs]
    );
    assert_eq!(View::default(), View::Requests);
    assert_eq!(View::Requests.next(), View::Slots);
    assert_eq!(View::Logs.next(), View::Requests); // wraps
    assert_eq!(View::Requests.prev(), View::Logs); // wraps back
    for v in View::ALL {
        assert!(!v.label().is_empty());
    }
}

/// Task 2: draw renders the persistent chrome (pinned hero + tab bar)
/// and switches the content band per view.
#[test]
fn draw_renders_hero_tabbar_and_active_content() {
    let mut app = populated_app();
    for view in View::ALL {
        app.view = view;
        let text = buf_text(&render(&mut app, 100, 30));
        // Pinned hero: all four tiles on every tab.
        for tile in ["DECODE", "PREFILL", "EXPERTS", "GPU"] {
            assert!(text.contains(tile), "hero tile {tile} missing for {view:?}");
        }
        // Tab bar: all four tab labels.
        for label in ["Requests", "Slots", "Hardware", "Logs"] {
            assert!(
                text.contains(label),
                "tab label {label:?} missing for {view:?}"
            );
        }
        // Content band: the active tab's own panel renders.
        match view {
            View::Requests => assert!(text.contains("RECENT REQUESTS"), "requests content missing"),
            View::Slots => assert!(text.contains("Slot summary"), "slots content missing"),
            View::Hardware => assert!(text.contains("Test GPU 0"), "hardware content missing"),
            View::Logs => assert!(text.contains("warnings-only"), "logs content missing"),
        }
    }
}

/// Task 3 + r5: the tab bar shows all four labels on its own row, with
/// the active tab highlighted the mockup way — accent fg, bold +
/// underline (the accent border-bottom) — not an accent-bg chip.
#[test]
fn tab_bar_marks_active_tab() {
    let mut app = populated_app();
    app.view = View::Hardware;
    let buf = render(&mut app, 100, 30);
    // Tab-bar row: root inset(1) + title(1) + stats(1) + hero(4) => row 7.
    let row = 7 * 100;
    let row_text: String = buf.content()[row..row + 100]
        .iter()
        .map(|c| c.symbol())
        .collect();
    for label in ["Requests", "Slots", "Hardware", "Logs"] {
        assert!(
            row_text.contains(label),
            "tab label {label:?} missing from tab bar: {row_text:?}"
        );
    }
    // The active tab (Hardware) carries the highlight: accent fg with
    // bold + underline on its cells (mockup `.tab.on`).
    let t = basalt_tui::ui::theme::theme(0);
    let highlighted = buf.content()[row..row + 100]
        .iter()
        .filter(|c| {
            c.fg == t.accent
                && c.modifier.contains(ratatui::style::Modifier::BOLD)
                && c.modifier.contains(ratatui::style::Modifier::UNDERLINED)
        })
        .count();
    assert!(
        highlighted >= 4,
        "active-tab highlight missing ({highlighted} accent bold+underlined cells)"
    );
    // r10: the Hardware tab is badge-free — no badge chip (dimmer bg)
    // may sit between the Hardware and Logs tab labels.
    let hw_start = row_text.find("Hardware").expect("Hardware tab label");
    let logs_start = hw_start + row_text[hw_start..].find("Logs").expect("Logs tab label");
    let gap_cells = &buf.content()[row + hw_start..row + logs_start];
    // Plain tab-bar cells carry the band bg (t.bar); a badge chip would
    // ride the dimmer chip bg instead.
    assert!(
        gap_cells.iter().all(|c| c.bg == t.bar),
        "Hardware tab carries a badge chip: {row_text:?}"
    );
}

/// r5: the sticky-header bands follow the mockup frame — title row
/// (brand left, endpoint + status dot right), four-row hero tiles
/// (label / value+unit / sub-line / sparkline), data-driven tab
/// badges, and the footer keymap strip.
#[test]
fn sticky_header_matches_mockup_frame() {
    let mut app = populated_app();
    let buf = render(&mut app, 140, 40);
    let rows = buf_rows(&buf, 140);
    // Title row (mockup `.titlebar`): brand left, endpoint + bracketed
    // [LIVE] state right (r15: replaces the status dot).
    let title = &rows[1];
    assert!(
        title.starts_with(" \u{25cf} basalt-tui"),
        "title brand: {title:?}"
    );
    assert!(
        title.contains("populated.invalid"),
        "title endpoint: {title:?}"
    );
    assert!(
        title.trim_end().ends_with("[LIVE]"),
        "title [LIVE] state: {title:?}"
    );
    // Hero rows 3..6 (mockup `.hero-tile`): label / value+unit / sub /
    // sparkline, one element per row, four tiles wide.
    let label_row = &rows[3];
    for tile in ["DECODE", "PREFILL", "EXPERTS", "GPU"] {
        assert!(label_row.contains(tile), "hero label {tile}: {label_row:?}");
    }
    assert!(
        !label_row.contains("PINNED"),
        "decode pinned tag removed (r15): {label_row:?}"
    );
    let value_row = &rows[4];
    assert!(
        value_row.contains("250.5 tok/s"),
        "decode value+unit: {value_row:?}"
    );
    assert!(
        value_row.contains("1,800 tok/s"),
        "prefill value+unit: {value_row:?}"
    );
    assert!(
        value_row.contains("600/640 experts"),
        "experts count value+unit: {value_row:?}"
    );
    assert!(value_row.contains("64\u{b0}C"), "gpu value: {value_row:?}");
    let sub_row = &rows[5];
    assert!(sub_row.contains("RUNNING"), "decode sub: {sub_row:?}");
    assert!(
        !sub_row.contains("last:"),
        "prefill model sub removed (r15): {sub_row:?}"
    );
    assert!(
        sub_row.contains("VRAM"),
        "experts sub keeps VRAM %: {sub_row:?}"
    );
    assert!(
        sub_row.contains("58.6 / 78.1KiB"),
        "gpu sub carries VRAM: {sub_row:?}"
    );
    assert!(
        sub_row.contains("320 / 400W · 87%"),
        "gpu sub power+util tail: {sub_row:?}"
    );
    // r15: DECODE/PREFILL values ride the accent colour, and the
    // DECODE activity sub is colour-coded by state (RUNNING => good).
    let t0 = ui::theme::theme(0);
    assert_eq!(
        buf[(2, 4)].fg,
        t0.good,
        "decode value accent: {value_row:?}"
    );
    assert_eq!(buf[(2, 5)].fg, t0.good, "decode sub colour: {sub_row:?}");
    let spark_row = &rows[6];
    let blocks = spark_row
        .chars()
        .filter(|c| '\u{2581}' <= *c && *c <= '\u{2588}')
        .count();
    assert!(blocks >= 4, "sparkline row: {spark_row:?}");
    // Tab row 7 (mockup `.tabbar`): r10 calm tab bar — only Logs keeps
    // a data-driven badge (warn/error count); Requests (r6), Slots and
    // Hardware (r10 owner directive) stay badge-free; right-edge quick
    // hints present at 140 cols.
    let tab_row = &rows[7];
    assert!(tab_row.contains("Requests"), "tab row: {tab_row:?}");
    assert!(
        tab_row.contains("2\u{26a0}"),
        "logs warn badge: {tab_row:?}"
    );
    assert!(
        tab_row.contains("freeze: Space"),
        "tab right hint: {tab_row:?}"
    );
    assert!(
        tab_row.contains("refresh: r"),
        "tab right hint: {tab_row:?}"
    );
    // Footer (mockup `.footer`): keymap strip with accent keys — the
    // last inner row (root inset + bands above).
    let footer = &rows[38];
    for key in ["1-4", "Tab", "u", "x", "b", "Space", "?", "q"] {
        assert!(footer.contains(key), "footer key {key:?}: {footer:?}");
    }
    assert!(footer.contains("unload/load"), "footer u label: {footer:?}");
}

/// Task 7 acceptance: width smoke check — at ~100×30 and ~140×40 the
/// fixed chrome must not clip: the 4 hero tiles and 4 tab labels render
/// fully (no truncation) and stay aligned (left-to-right order) on every
/// tab.
#[test]
fn width_smoke_check_hero_and_tabbar_unclipped() {
    for (width, height) in [(100u16, 30u16), (140, 40)] {
        let mut app = populated_app();
        // r15: a second metrics push so every hero sparkline carries
        // >=2 blocks (real shape, not a single sample).
        app.rings.push_metrics(&app.instances[0]);
        for view in View::ALL {
            app.view = view;
            let buf = render(&mut app, width, height);
            let rows = buf_rows(&buf, width);
            // Title row (identity only): root inset(1) => row 1.
            let title_row = &rows[1];
            assert!(
                title_row.contains("basalt-tui"),
                "title row missing brand at {width}x{height}: {title_row:?}"
            );
            // Stats row (r3): directly beneath the title, row 2 — the
            // lifetime-totals segments render unclipped at both widths
            // (r15: no idle/generating state prefix — activity lives on
            // the DECODE tile).
            let stats = &rows[2];
            assert!(
                !stats.contains("RUNNING"),
                "stats state prefix leaked at {width}x{height}: {stats:?}"
            );
            for seg in ["req", "prompt", "cache", "up"] {
                assert!(
                    stats.contains(seg),
                    "stats segment {seg:?} clipped at {width}x{height} ({view:?}): {stats:?}"
                );
            }
            // Hero strip (r5, mockup composition): title(1) + stats(1)
            // => hero rows 3..6 — label row, value+unit row, sub-line
            // row, sparkline row; tiles stay in order on every row.
            let hero_row = &rows[3];
            let mut last = 0usize;
            for tile in ["DECODE", "PREFILL", "EXPERTS", "GPU"] {
                let pos = hero_row.find(tile).unwrap_or_else(|| {
                    panic!("hero tile {tile} missing at {width}x{height} ({view:?}): {hero_row:?}")
                });
                assert!(
                    pos >= last,
                    "hero tiles out of order at {width}x{height} ({view:?}): {hero_row:?}"
                );
                last = pos + tile.chars().count();
            }
            // Value row (r5): prominent value + dim unit per tile.
            let value_row = &rows[4];
            for expected in ["250.5", "1,800"] {
                assert!(
                    value_row.contains(expected),
                    "hero value {expected:?} missing at {width}x{height} ({view:?}): {value_row:?}"
                );
            }
            assert!(
                value_row.contains("tok/s"),
                "hero unit missing at {width}x{height} ({view:?}): {value_row:?}"
            );
            // Sub-line row (r5): data-driven sub-lines present (r15:
            // EXPERTS sub keeps the VRAM %; the PREFILL model sub is
            // gone).
            let sub_row = &rows[5];
            assert!(
                sub_row.contains("VRAM"),
                "hero sub-line missing at {width}x{height} ({view:?}): {sub_row:?}"
            );
            // Sparkline row (r5): block sparklines per tile.
            let spark_row = &rows[6];
            let blocks = spark_row
                .chars()
                .filter(|c| '\u{2581}' <= *c && *c <= '\u{2588}')
                .count();
            assert!(
                blocks >= 4,
                "hero sparkline missing at {width}x{height} ({view:?}): {spark_row:?}"
            );
            // Tab bar row: inset(1) + title(1) + stats(1) + hero(4) => row 7.
            let tab_row = &rows[7];
            let mut last = 0usize;
            for label in ["Requests", "Slots", "Hardware", "Logs"] {
                let pos = tab_row.find(label).unwrap_or_else(|| {
                    panic!(
                        "tab label {label:?} missing at {width}x{height} ({view:?}): {tab_row:?}"
                    )
                });
                assert!(
                    pos >= last,
                    "tab labels out of order at {width}x{height} ({view:?}): {tab_row:?}"
                );
                last = pos + label.chars().count();
            }
        }
    }
}

/// Requests tab (the default): pinned hero + tab bar + the requests
/// table; other tabs' panels stay out of the content band.
#[test]
fn dashboard_requests_tab_renders_chrome() {
    let mut app = populated_app(); // default view: Requests
    let buf = render(&mut app, 120, 32);
    let text = buf_text(&buf);
    // Pinned hero tiles with live values.
    for expected in [
        "DECODE",
        "PREFILL",
        "EXPERTS",
        "GPU",
        "250.5 tok/s",
        "1,800 tok/s",
        "VRAM",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in hero");
    }
    // Tab bar: all four labels.
    for expected in ["Requests", "Slots", "Hardware", "Logs"] {
        assert!(text.contains(expected), "missing tab label {expected:?}");
    }
    // Requests content + the totals on the dedicated stats row.
    for expected in ["RECENT REQUESTS", "req-aaa", "req-bbb", "42 req"] {
        assert!(text.contains(expected), "missing {expected:?}");
    }
    // r3 bottom band: Last request + Session totals panels.
    for expected in ["Last request", "Session totals"] {
        assert!(text.contains(expected), "missing {expected:?} panel");
    }
    // Colour-coded status pills: done (finished) + queued (not started).
    assert!(text.contains("done"), "done status pill missing");
    assert!(text.contains("queued"), "queued status pill missing");
    // Other tabs' panels stay out of the content band.
    assert!(
        !text.contains("SLOTS"),
        "slots panel leaked into the requests tab"
    );
    assert!(
        !text.contains("HARDWARE"),
        "hardware panel leaked into the requests tab"
    );
    assert!(
        !text.contains("LOGS —"),
        "logs panel leaked into the requests tab"
    );
}

/// The Logs tab: LOGS panel + log lines render inside the persistent
/// chrome; other tabs' content stays out of the band.
#[test]
fn dashboard_logs_tab_renders() {
    let mut app = populated_app();
    app.view = View::Logs;
    let buf = render(&mut app, 120, 32);
    let text = buf_text(&buf);
    assert!(text.contains("warnings-only"), "logs status bar missing");
    for expected in ["model loaded", "cache evicted", "request failed"] {
        assert!(text.contains(expected), "log line {expected:?} missing");
    }
    // Pinned chrome persists on the Logs tab.
    for expected in ["DECODE", "PREFILL", "Requests", "Slots", "Hardware", "Logs"] {
        assert!(
            text.contains(expected),
            "{expected:?} missing with the logs tab active"
        );
    }
    // Other tabs' content stays out of the band.
    assert!(
        !text.contains("RECENT REQUESTS"),
        "requests panel leaked into the logs tab"
    );
}

/// Logs panel honors the warnings-only filter (`w` toggle state).
#[test]
fn dashboard_logs_warnings_filter() {
    let mut app = populated_app();
    app.view = View::Logs;
    app.log_filter = LogFilter::Warnings;
    let text = buf_text(&render(&mut app, 120, 32));
    assert!(text.contains("warnings-only"), "mode label missing");
    assert!(text.contains("cache evicted") && text.contains("request failed"));
    assert!(
        !text.contains("model loaded"),
        "info line shown under warnings filter"
    );
}

// ---------------------------------------------------------------------------
// r12 — LOGS tab: bordered panels + mockup column alignment.
// ---------------------------------------------------------------------------

/// Symbols of one buffer row (x = 0..width), for column-level asserts.
fn row_at(buf: &Buffer, y: u16, width: u16) -> String {
    (0..width).map(|x| buf[(x, y)].symbol()).collect()
}

/// r12: the stream and the status bar are bordered panels — the mockup
/// `.loglist` / `.logbar` framing (1px border around the content), not a
/// bare paragraph.
#[test]
fn dashboard_logs_tab_has_bordered_panels() {
    let mut app = populated_app();
    app.view = View::Logs;
    let buf = render(&mut app, 120, 32);
    let rows = buf_rows(&buf, 120);
    // Top + bottom border rows of both framed panels.
    assert!(
        rows.iter().any(|r| r.contains('┌')),
        "panel top borders missing (┌)"
    );
    assert!(
        rows.iter().any(|r| r.contains('└')),
        "panel bottom borders missing (└)"
    );
    // Vertical border runs down both panels (logbar + stream).
    let vbars = rows.iter().map(|r| r.matches('│').count()).sum::<usize>();
    assert!(vbars >= 10, "expected framed panels, got {vbars} │ cells");
    // The stream content sits inside the frame — the content band
    // insets by 1 via inner(), so the panel borders flank the row at
    // x=1 (left) and x=118 (right).
    let y = find_row(&rows, "model loaded").expect("log line missing");
    let row = row_at(&buf, y as u16, 120);
    assert_eq!(
        row.chars().nth(1),
        Some('│'),
        "stream row missing the panel's left border: {row}"
    );
    assert_eq!(
        row.chars().nth_back(1),
        Some('│'),
        "stream row missing the panel's right border: {row}"
    );
}

/// r12: columns per the mockup `.logline` — fixed 8-col dim timestamp |
/// fixed severity field with severity colours | message filling the rest
/// (src folded in as a dim prefix).
#[test]
fn dashboard_logs_tab_column_alignment() {
    let mut app = populated_app();
    app.view = View::Logs;
    let buf = render(&mut app, 120, 32);
    let t = ui::theme::theme(0);
    let rows = buf_rows(&buf, 120);
    // Content band insets by 1 (inner()), then border + 1-col inner
    // padding: ts at x=3..11 (+1-col gap), sev at x=12..18, msg from
    // x=18.
    for (msg, sev, sev_color, src) in [
        ("model loaded", "INFO", t.accent2, "engine"),
        ("cache evicted", "WARN", t.warn, "engine"),
        ("request failed", "ERROR", t.bad, "api"),
    ] {
        let y = find_row(&rows, msg).unwrap_or_else(|| panic!("log row {msg:?} missing")) as u16;
        let row = row_at(&buf, y, 120);
        // Fixed ts column: HH:MM:SS clock, dimmer tier.
        let ts: String = row.chars().take(11).skip(3).collect();
        assert!(
            ts.len() == 8 && ts.chars().all(|c| c.is_ascii_digit() || c == ':'),
            "ts column not a fixed clock field: {ts:?}"
        );
        for x in 3..11 {
            let cell = &buf[(x, y)];
            assert_eq!(cell.fg, t.dimmer, "ts column must be dimmer");
        }
        // Fixed severity column: label left-aligned, severity colour.
        let sev_field: String = row.chars().take(18).skip(12).collect();
        assert_eq!(
            sev_field,
            format!("{sev:<6}"),
            "sev column width/label wrong: {sev_field:?}"
        );
        for (i, c) in sev.chars().enumerate() {
            let cell = &buf[(12 + i as u16, y)];
            assert_eq!(cell.fg, sev_color, "sev {sev} colour wrong");
            assert_eq!(cell.symbol(), c.to_string());
        }
        // Message: src folded in as a dim prefix, then the fg message.
        let msg_field: String = row.chars().skip(18).take(30).collect();
        assert!(
            msg_field.starts_with(&format!("[{src}] {msg}")),
            "msg column missing dim src prefix: {msg_field:?}"
        );
        let cell = &buf[(18, y)];
        assert_eq!(cell.fg, t.dim, "src prefix must be dim");
    }
}

/// r12: status bar layout — filter left, buffered count, warnings-only
/// toggle RIGHT-aligned (mockup `.logbar`).
#[test]
fn dashboard_logs_status_bar_toggle_right() {
    let mut app = populated_app();
    app.view = View::Logs;
    let buf = render(&mut app, 120, 32);
    let rows = buf_rows(&buf, 120);
    let y = find_row(&rows, "warnings-only").expect("status bar missing");
    let row = &rows[y];
    assert!(row.contains("filter: /"), "filter text left missing");
    assert!(row.contains("lines buffered"), "buffered count missing");
    // Toggle hugs the right inner edge (char-based: border + padding
    // = 2 cols; find() is byte-based, so count chars before it).
    let toggle_at = row.find("warnings-only").unwrap();
    let pos = row[..toggle_at].chars().count();
    assert!(
        pos >= 120 - 2 - 18 - 2,
        "toggle not right-aligned at char pos {pos}: {row}"
    );
    assert!(
        row.trim_end().ends_with('│'),
        "status bar not framed: {row}"
    );
    // ON state: the toggle carries the warn colour.
    let mut app2 = populated_app();
    app2.view = View::Logs;
    app2.log_filter = LogFilter::Warnings;
    let buf2 = render(&mut app2, 120, 32);
    let rows2 = buf_rows(&buf2, 120);
    let y2 = find_row(&rows2, "warnings-only: on").expect("toggle-on missing");
    let warn_cells = (100..118)
        .filter(|x| buf2[(*x, y2 as u16)].fg == ui::theme::theme(0).warn)
        .count();
    assert!(warn_cells >= 1, "toggle-on state not warn-coloured");
}

/// r12: the no-match placeholder keeps the framed-panel treatment
/// (borders flank the placeholder row) and reports the buffered count.
#[test]
fn dashboard_logs_no_match_placeholder_in_panel() {
    let mut app = populated_app();
    app.view = View::Logs;
    // Warnings-only over an info-only fixture: nothing matches, so the
    // placeholder (with the buffered count) renders in the panel.
    app.log_filter = LogFilter::Warnings;
    app.active_instance_mut().logs = Some(json!({"lines": [
        { "t": 1_733_700_000.0, "lvl": "info", "src": "engine", "msg": "model loaded" },
        { "t": 1_733_700_010.0, "lvl": "info", "src": "engine", "msg": "cache ok" },
        { "t": 1_733_700_020.0, "lvl": "info", "src": "api",    "msg": "request ok" }
    ]}));
    let buf = render(&mut app, 120, 32);
    let rows = buf_rows(&buf, 120);
    let y = find_row(&rows, "No lines match").expect("no-match placeholder missing");
    let row = &rows[y];
    // Framed panel: borders flank the placeholder row (band insets 1).
    assert_eq!(
        row.chars().nth(1),
        Some('│'),
        "placeholder not inside the framed panel: {row}"
    );
    assert!(row.contains("3 buffered"), "buffered count missing: {row}");
}

/// r12 width smoke: the framed Logs tab (logbar + stream panel) must not
/// clip at narrow and wide widths.
#[test]
fn logs_tab_width_smoke_100x30_and_140x40() {
    for (width, height) in [(100u16, 30u16), (140u16, 40u16)] {
        let mut app = populated_app();
        app.view = View::Logs;
        let buf = render(&mut app, width, height);
        let rows = buf_rows(&buf, width);
        let w = width as usize;
        // Status bar: filter left + toggle right, both inside the frame.
        let y = find_row(&rows, "warnings-only")
            .unwrap_or_else(|| panic!("status bar clipped at {width}x{height}"));
        let row = &rows[y];
        assert!(
            row.contains("filter: /"),
            "filter clipped at {width}x{height}"
        );
        // Char-based position (find() is byte-based; the row carries
        // multi-byte border/dot/dash glyphs).
        let toggle_at = row.find("warnings-only").unwrap();
        let pos = row[..toggle_at].chars().count();
        assert!(
            pos + 18 <= w - 2,
            "toggle clipped at {width}x{height}: {row}"
        );
        // Stream: bordered panel with the log lines inside.
        assert!(
            rows.iter().any(|r| r.contains('┌')),
            "stream frame missing at {width}x{height}"
        );
        for msg in ["model loaded", "cache evicted", "request failed"] {
            assert!(
                rows.iter().any(|r| r.contains(msg)),
                "{msg:?} clipped at {width}x{height}"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// r13 — LOGS tab: scroll window (indicator + keys + clamp).
// ---------------------------------------------------------------------------

/// r13: one instance with `n` synthetic log lines (stream line 00..),
/// for logs-scroll tests (mirrors `n_requests_app`).
fn n_logs_app(n: usize) -> App {
    let mut app = populated_app();
    let lines: Vec<serde_json::Value> = (0..n)
        .map(|i| {
            let lvl = match i % 3 {
                0 => "info",
                1 => "warn",
                _ => "error",
            };
            json!({
                "t": 1_733_700_000.0 + i as f64,
                "lvl": lvl,
                "src": "engine",
                "msg": format!("stream line {i:02}"),
            })
        })
        .collect();
    app.active_instance_mut().logs = Some(json!({"lines": lines}));
    app
}

/// r13: the logs stream scrolls like the requests table — the panel
/// title carries the position indicator, the same keys move the window
/// (the main.rs wiring drives these state methods), and the offset stays
/// clamped to a real line.
#[test]
fn logs_scroll_window_and_indicator() {
    let mut app = n_logs_app(30);
    app.view = View::Logs;
    // 120x34: content band 24 rows => logbar 3 + stream 21 => interior
    // 19 => viewport 19 lines.
    let buf = render(&mut app, 120, 34);
    let text = buf_text(&buf);
    assert!(
        text.contains("LOGS — 1–19 of 30 · ↑/↓ scroll"),
        "scroll-window title missing: {text}"
    );
    for i in 0..19 {
        assert!(
            text.contains(&format!("stream line {i:02}")),
            "stream line {i:02} missing from the initial window"
        );
    }
    assert!(
        !text.contains("stream line 19"),
        "lines beyond the viewport must not render"
    );
    // Keyboard scroll: Down moves the window one line at a time
    // (toward newer; the stream keeps newest-last).
    app.scroll_logs(1);
    let text = buf_text(&render(&mut app, 120, 34));
    assert!(
        text.contains("LOGS — 2–20 of 30 · ↑/↓ scroll"),
        "scrolled-window title missing: {text}"
    );
    // Page scroll + jump-to-bottom stay clamped to the buffer.
    app.scroll_logs(basalt_tui::state::LOG_PAGE as isize);
    app.scroll_logs_bottom();
    let text = buf_text(&render(&mut app, 120, 34));
    assert!(
        text.contains("LOGS — 12–30 of 30 · ↑/↓ scroll"),
        "bottom-window title missing: {text}"
    );
    assert!(
        text.contains("stream line 29"),
        "last line missing at the bottom"
    );
    // Home jumps back to the top; over-scroll clamps at the first line.
    app.scroll_logs_top();
    app.scroll_logs(-5);
    let text = buf_text(&render(&mut app, 120, 34));
    assert!(
        text.contains("LOGS — 1–19 of 30 · ↑/↓ scroll"),
        "top-window title missing after Home"
    );
}

/// r13: the indicator degrades gracefully when the stream fits the
/// viewport — full range in the title, no scroll hint.
#[test]
fn logs_title_without_overflow() {
    let mut app = populated_app(); // 3 log lines — fits any viewport
    app.view = View::Logs;
    let text = buf_text(&render(&mut app, 120, 32));
    assert!(
        text.contains("LOGS — 1–3 of 3"),
        "fitting-stream title missing: {text}"
    );
    assert!(
        !text.contains("↑/↓ scroll"),
        "scroll hint on a stream that fits the viewport"
    );
}

/// r13: the scroll keys are documented — the Logs-tab footer carries a
/// scroll hint (other tabs keep the base keymap) and the help overlay
/// covers both scrollable lists.
#[test]
fn logs_scroll_keys_documented() {
    let mut app = n_logs_app(30);
    app.view = View::Logs;
    let buf = render(&mut app, 120, 34);
    let rows = buf_rows(&buf, 120);
    let footer = find_row(&rows, "quit").expect("footer keymap missing");
    assert!(
        rows[footer].contains("PgUp/PgDn"),
        "logs footer scroll hint missing: {}",
        rows[footer]
    );
    // Other tabs: no logs scroll hint in the footer.
    let mut app_req = n_logs_app(30);
    let rows_req = buf_rows(&render(&mut app_req, 120, 34), 120);
    let footer_req = find_row(&rows_req, "quit").expect("footer keymap missing");
    assert!(
        !rows_req[footer_req].contains("PgUp/PgDn"),
        "scroll hint leaked into another tab's footer: {}",
        rows_req[footer_req]
    );
    // Help overlay: both scrollable lists documented.
    let mut app2 = n_logs_app(30);
    app2.view = View::Logs;
    app2.help = true;
    let text = buf_text(&render(&mut app2, 120, 34));
    assert!(
        text.contains("scroll requests / logs list"),
        "help overlay scroll line missing: {text}"
    );
    assert!(
        text.contains("requests + logs: top / bottom"),
        "help overlay Home/End line missing: {text}"
    );
}

/// Filter active: prompt row + filtered count + only matching rows.
#[test]
fn dashboard_with_filter() {
    let mut app = populated_app();
    app.filtering = true;
    app.filter = "chat".into();
    let text = buf_text(&render(&mut app, 120, 32));
    assert!(text.contains("chat_"), "filter prompt row missing");
    assert!(
        text.contains("RECENT REQUESTS — 1–1 of 1"),
        "filtered window title wrong"
    );
    assert!(text.contains("req-aaa"), "matching request row missing");
    assert!(!text.contains("req-bbb"), "non-matching request row leaked");
}

/// No filter: table panel shown, no filter prompt row leaked.
#[test]
fn dashboard_without_filter() {
    let mut app = populated_app();
    app.filtering = false;
    let text = buf_text(&render(&mut app, 120, 32));
    assert!(
        text.contains("RECENT REQUESTS — 1–2 of 2"),
        "panel title missing"
    );
    assert!(text.contains("req-aaa") && text.contains("req-bbb"));
    assert!(
        !text.contains("chat_"),
        "filter prompt leaked while not filtering"
    );
}

/// Empty data: the chrome + Requests tab still draw (pending
/// placeholders, no panic).
#[test]
fn dashboard_empty_data() {
    let mut app = empty_app();
    let text = buf_text(&render(&mut app, 120, 32));
    assert!(!text.trim().is_empty(), "empty dashboard drew nothing");
    for expected in [
        "empty",
        "DECODE",
        "PREFILL",
        "RECENT REQUESTS — no requests yet",
        // Hero pending states (label + pending value + sub-line).
        "pending... experts",
        "awaiting data",
    ] {
        assert!(
            text.contains(expected),
            "missing {expected:?} for empty data"
        );
    }
    // Tab bar present even with no data.
    for expected in ["Requests", "Slots", "Hardware", "Logs"] {
        assert!(text.contains(expected), "missing tab label {expected:?}");
    }
}

/// Empty data on the Logs tab also renders cleanly.
#[test]
fn dashboard_empty_data_with_logs() {
    let mut app = empty_app();
    app.view = View::Logs;
    let text = buf_text(&render(&mut app, 120, 32));
    assert!(
        text.contains("No log lines (waiting for /api/logs...)"),
        "logs pending placeholder missing"
    );
}

/// Mid width (80..=99): the chrome persists — hero tiles + tab bar +
/// the active tab's content all render (no stacked zones).
#[test]
fn dashboard_mid_width_renders_chrome() {
    let mut app = populated_app();
    let text = buf_text(&render(&mut app, 90, 30));
    for expected in ["DECODE", "PREFILL", "EXPERTS", "GPU", "RECENT REQUESTS"] {
        assert!(text.contains(expected), "missing {expected:?} at 90 cols");
    }
    for label in ["Requests", "Slots", "Hardware", "Logs"] {
        assert!(
            text.contains(label),
            "tab label {label:?} missing at 90 cols"
        );
    }
}

/// Narrow (<80 cols): compact single-column fallback.
#[test]
fn dashboard_narrow_compact_fallback() {
    for mut app in [empty_app(), populated_app()] {
        let text = buf_text(&render(&mut app, 60, 16));
        assert!(!text.trim().is_empty(), "compact fallback drew nothing");
        assert!(text.contains("q/^C quit"), "compact keymap hint missing");
    }
    // Populated compact shows the hero metrics in single column.
    let mut app = populated_app();
    let text = buf_text(&render(&mut app, 60, 16));
    assert!(
        text.contains("DECODE 250.5 tok/s"),
        "compact decode line missing"
    );
    assert!(text.contains("GPU0"), "compact gpu line missing");
}

/// Multi-instance header dots + help overlay render without panicking.
#[test]
fn dashboard_multi_instance_and_help() {
    let mut app = App::new(vec![
        Instance::new("desktop", "http://desktop.invalid"),
        Instance::new("laptop", "http://laptop.invalid"),
    ]);
    app.apply_metrics(
        0,
        &serde_json::json!({"engine": {"model": "M1"}, "totals": {"requests": 1, "prompt": 2, "written": 3, "since": 4}}),
    );
    app.cycle_instance(1);
    let text = buf_text(&render(&mut app, 120, 32));
    assert!(
        text.contains("desktop") && text.contains("laptop"),
        "instance dots missing"
    );
    assert!(text.contains("laptop"), "active instance name missing");

    app.help = true;
    let text = buf_text(&render(&mut app, 120, 32));
    assert!(text.contains("basalt-tui keys"), "help overlay missing");
    assert!(text.contains("switch tabs"), "help keymap outdated");
}

/// v14.2: the help popup interior must carry an explicit solid background
/// (theme `t.bg`) on every cell, so dashboard content cannot bleed through.
/// Mirrors the popup rect math from `ui::help()` and samples the interior
/// (1-col border ring excluded); the first paragraph line carries the
/// intentional accent "basalt-tui keys" chip, which may differ. Run on two
/// palettes to prove the fill derives from the theme, not a hard-coded hue.
#[test]
fn help_popup_interior_solid_bg_two_palettes() {
    for theme_idx in [0usize, 1] {
        let mut app = App::new(vec![
            Instance::new("desktop", "http://desktop.invalid"),
            Instance::new("laptop", "http://laptop.invalid"),
        ]);
        app.apply_metrics(
            0,
            &serde_json::json!({"engine": {"model": "M1"}, "totals": {"requests": 3, "prompt": 40, "written": 12, "since": 7}}),
        );
        app.theme_idx = theme_idx;
        app.help = true;
        let buf = render(&mut app, 120, 30);
        let t = basalt_tui::ui::theme::THEMES[theme_idx];

        // Popup rect math — must mirror ui::help() exactly.
        let (w, h) = (120u16, 30u16);
        let pw = (w * 3 / 5).clamp(44, 72);
        let ph = (h * 2 / 3).clamp(12, 20);
        let px = (w - pw) / 2;
        let py = (h - ph) / 2;

        let mut checked = 0usize;
        let mut spaces = 0usize;
        for y in (py + 1)..(py + ph - 1) {
            for x in (px + 1)..(px + pw - 1) {
                let cell = &buf[(x, y)];
                let bg_ok = if y == py + 1 {
                    // First interior line: accent chip + theme fill.
                    cell.bg == t.bg || cell.bg == t.accent
                } else {
                    cell.bg == t.bg
                };
                assert!(
                    bg_ok,
                    "theme {}: popup interior cell ({x},{y}) lacks explicit bg == t.bg",
                    t.name
                );
                // Symbols: help text (ASCII + the \u{00b7} status separator
                // + the \u{2191}/\u{2193} scroll-key glyphs) or cleared
                // spaces — dashboard glyphs (hexes, bars, block shades)
                // must not bleed through the overlay.
                let sym = cell.symbol();
                assert!(
                    sym.chars().all(|c| c.is_ascii_graphic()
                        || c == ' '
                        || c == '\u{00b7}'
                        || c == '\u{2191}'
                        || c == '\u{2193}'),
                    "theme {}: popup interior cell ({x},{y}) carries non-help symbol {sym:?}",
                    t.name
                );
                if sym == " " {
                    spaces += 1;
                }
                checked += 1;
            }
        }
        assert!(
            checked > 200,
            "theme {}: popup interior too small to be meaningful: {checked} cells",
            t.name
        );
        assert!(
            spaces > 100,
            "theme {}: popup interior not cleared to spaces: only {spaces} space cells",
            t.name
        );
    }
}

/// v11: grid renders with the adaptive stride-sampling caption and the
/// inline legend strip at full width (120 cols >= 62 inner).
#[test]
fn experts_map_grid_and_stride_caption() {
    let mut app = populated_app();
    app.view = View::Hardware; // the mosaic lives in the Hardware tab
    let text = buf_text(&render(&mut app, 120, 32));
    assert!(text.contains("Experts in VRAM"), "map panel title missing");
    // r11 head-sub: resident/total + pct + looked-up recency.
    assert!(
        text.contains("600 / 640 resident") && text.contains("93.8%"),
        "head-sub missing: {:?}",
        text.lines().find(|l| l.contains("resident"))
    );
    assert!(
        text.contains("looked up"),
        "head-sub recency missing: {:?}",
        text.lines().find(|l| l.contains("resident"))
    );
    // v12 self-explaining caption: "N of TOTAL experts sampled" +
    // grid dims + hot/shades legend.
    assert!(
        text.contains("of 640 experts sampled"),
        "stride caption wrong: {:?}",
        text.lines().find(|l| l.contains("experts sampled"))
    );
    assert!(text.contains("grid"), "caption grid dims missing");
    assert!(
        text.contains("hot (<1s, top decile)"),
        "caption hot info missing"
    );
    assert!(
        text.contains("shades = routed"),
        "caption shades info missing"
    );
    // Inline legend strip: dot markers per cell state (r10).
    for expected in [
        "\u{25cf} recent lookup",
        "\u{25cf} in VRAM",
        "\u{25cf} offloaded / RAM",
    ] {
        assert!(text.contains(expected), "legend strip {expected:?} missing");
    }
    // The grid itself drew hex glyphs far beyond the caption's marker.
    let hexes = text.matches('\u{2b22}').count();
    assert!(hexes > 20, "grid did not render (only {hexes} hex marks)");
}

/// v11: grid rows adapt to the panel zone height (min 3, max 8), with the
/// inline legend strip (wide) folded into the row budget.
#[test]
fn experts_map_rows_adapt_to_height() {
    // map_grid_rows(area_height, inner_width): r11 head-sub + legend
    // strip (wide) budget two zone rows.
    use basalt_tui::ui::experts_map::map_grid_rows;
    // Wide (inner 118 >= 60): head-sub + legend row budget zone rows.
    assert_eq!(map_grid_rows(12, 118), 7, "tall wide panel -> 7 rows");
    assert_eq!(map_grid_rows(8, 118), 3, "medium wide panel -> 3 rows");
    assert_eq!(map_grid_rows(6, 118), 3, "short wide panel -> min 3 rows");
    // Narrow (inner 40 < 60): no legend row, more grid rows fit.
    assert_eq!(map_grid_rows(12, 40), 8, "tall narrow panel -> 8 rows");
    assert_eq!(map_grid_rows(7, 40), 3, "medium narrow panel -> 3 rows");
    assert_eq!(map_grid_rows(5, 40), 3, "short narrow panel -> min 3 rows");
    // The cap holds on very tall panels.
    assert_eq!(map_grid_rows(40, 118), 8, "very tall panel caps at 8");
    // Rendered through the Hardware tab at a height that fits the map
    // zone shows the adaptive grid + caption.
    let mut app = experts_fixture(10240, 10240);
    app.view = View::Hardware;
    let text = buf_text(&render(&mut app, 120, 30));
    assert!(text.contains("experts sampled"), "adaptive caption missing");
}

/// v11: empty experts_map degrades to caption-only without panicking.
#[test]
fn experts_map_empty_caption_only() {
    let mut app = empty_app(); // no experts_map at all
    app.view = View::Hardware; // the mosaic lives in the Hardware tab
    let text = buf_text(&render(&mut app, 120, 32));
    assert!(text.contains("Experts in VRAM"), "map panel missing");
    assert!(
        text.contains("no sampled experts yet..."),
        "empty placeholder missing"
    );
    assert!(
        text.contains("0 of 0 experts sampled"),
        "empty count caption missing"
    );
    // Wide: the inline legend strip still shows above the caption.
    assert!(
        text.contains("\u{25cf} recent lookup"),
        "empty legend strip missing"
    );
}

/// v7 + r5: tight units propagate to the hero GPU tile — `\u{b0}C`
/// without a preceding space (shared formatters, every view). The tile
/// label carries "GPU"; the value is the prominent temperature and the
/// sub-line carries the power · util grammar (the GPU index lives in
/// the Hardware tab's full panel).
#[test]
fn hero_gpu_tile_tight_units() {
    let text = buf_text(&render(&mut populated_app(), 120, 32));
    // GPU tile: prominent temp value via the shared formatter…
    assert!(
        text.contains("64\u{b0}C"),
        "hero tight temp missing: {text:?}"
    );
    // …and the VRAM · power · util sub-line (r15: the GPU tile owns
    // the hardware VRAM segment; at 120 cols the sub truncates
    // gracefully inside the tile, so assert the fitting segments).
    for seg in ["58.6 / 78.1KiB", "320 / 400W"] {
        assert!(
            text.contains(seg),
            "hero GPU sub segment {seg:?} missing: {text:?}"
        );
    }
    // No spaced-unit leftovers on the hero tile.
    assert!(
        !text.contains(" \u{b0}C"),
        "spaced temp leaked to hero: {text:?}"
    );
}

/// v3 + r5: DECODE/PREFILL + GPU-util hero tiles render single-line
/// block sparklines (mockup `.spark`) over ring-buffer history — real
/// shape, not one flat sample.
#[test]
fn hero_tiles_render_history_graphs() {
    let mut app = populated_app();
    // Feed a varied history so the sparkline shows real shape.
    for i in 0..30 {
        app.rings.decode.push(50.0 + (i % 10) as f64 * 20.0);
        app.rings.prefill.push(500.0 + (i % 7) as f64 * 100.0);
    }
    let text = buf_text(&render(&mut app, 120, 32));
    // Distinct ramp blocks across the sparkline rows (shape, not flat).
    let distinct: std::collections::HashSet<char> = text
        .chars()
        .filter(|c| ('\u{2581}'..='\u{2588}').contains(c))
        .collect();
    assert!(
        distinct.len() >= 3,
        "sparkline shape missing ({} distinct blocks): {text:?}",
        distinct.len()
    );
}

/// r11: hardware panel — mockup composition: model-name head + sub-line,
/// labelled meter bars, stats grid (tight units); cube meters throughout.
#[test]
fn hardware_panel_renders_mockup_composition_r11() {
    let buf = render_hardware(120, 12, &populated_app());
    let text = buf_text(&buf);
    // Head carries the GPU model name (owner r11 ask) + sub-line.
    assert!(
        text.contains("Test GPU 0"),
        "GPU model-name head missing: {text:?}"
    );
    assert!(
        text.contains("driver 555.00 · CUDA 12.9"),
        "GPU sub-line missing: {text:?}"
    );
    // Labelled meter bars.
    assert!(
        text.contains("GPU utilization") && text.contains("87%"),
        "util meter missing: {text:?}"
    );
    assert!(
        text.contains("VRAM — 58.6 / 78.1KiB") && text.contains("75%"),
        "VRAM meter missing: {text:?}"
    );
    // r13: gauges use the Slots-tab bracketed fluid bar pattern.
    assert!(
        text.contains('\u{2588}') && text.contains('\u{2591}'),
        "fluid bar meters missing"
    );
    // Stats grid: resolved stats only (Temp / Power / Core clock); the
    // engine reports no fan field, so the fan segment drops (r13).
    assert!(text.contains("64\u{b0}C"), "tight temp missing: {text:?}");
    assert!(text.contains("320 / 400W"), "tight power missing: {text:?}");
    assert!(
        text.contains("Core clock 1800 MHz"),
        "core clock stat missing: {text:?}"
    );
    assert!(
        !text.contains("Fan"),
        "unresolvable fan stat leaked: {text:?}"
    );
    // Tight units: no spaced value-unit leaks.
    assert!(!text.contains(" \u{b0}C"), "spaced temp leaked: {text:?}");
}

/// r11: width-smoke — the mockup composition (heads, labelled meters,
/// stats grid) never overflows the panel at 90/120/140 cols; every row
/// stays within the dashboard width (tight units throughout).
#[test]
fn hardware_width_smoke_no_overflow_dashboard() {
    let mut app = populated_app();
    app.view = View::Hardware; // the gauges live in the Hardware tab
    for i in 0..30 {
        app.rings.gpu_util.push(5.0 + (i % 9) as f64 * 3.0);
        app.rings.cpu_util.push(10.0 + (i % 12) as f64 * 5.0);
        app.rings.ram_util.push(30.0 + (i % 5) as f64 * 8.0);
    }
    for width in [90u16, 120, 140] {
        let buf = render(&mut app, width, 40);
        // buf_text is flat: chunk it back into dashboard rows of `width`.
        for row in buf_text(&buf)
            .chars()
            .collect::<Vec<_>>()
            .chunks(width as usize)
        {
            let line: String = row.iter().collect();
            assert!(
                line.chars().count() <= width as usize,
                "dashboard row overflow at {width} cols: {line:?}"
            );
        }
        let text = buf_text(&buf);
        assert!(
            text.contains("Test GPU 0"),
            "hardware panel missing at {width} cols"
        );
        // r13 fluid bracketed bars + values render at every width.
        assert!(
            text.contains('\u{2588}'),
            "fluid bars missing at {width} cols"
        );
        // Worst-case value strings render fully at every width (tight units).
        assert!(text.contains("87%"), "util percent lost at {width} cols");
        assert!(
            text.contains("64\u{b0}C"),
            "temp value lost at {width} cols"
        );
        assert!(
            text.contains("320 / 400W"),
            "power value lost at {width} cols"
        );
        // v7: merged rows stack without blank spacing at every width.
        assert!(text.contains("VRAM"), "VRAM row lost at {width} cols");
    }
}

/// r11: render only the HARDWARE panel (full-area) into a TestBackend.
fn render_hardware(width: u16, height: u16, app: &App) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
    term.draw(|f| {
        let area = ratatui::layout::Rect::new(0, 0, width, height);
        ui::hardware::render(app, area, f, ui::theme::theme(0), height);
    })
    .expect("draw");
    term.backend().buffer().clone()
}

/// r11: mockup meter grammar — a labelled row (dim label + right value)
/// followed by the full-width cube-meter bar row.
#[test]
fn hardware_mockup_meters_and_stats_grid() {
    let buf = render_hardware(120, 12, &populated_app());
    let lines = buf_rows(&buf, 120);
    // Each labelled meter row is followed by its fluid-bar row (r13:
    // Slots-tab bracketed style).
    for label in ["GPU utilization", "VRAM — 58.6 / 78.1KiB"] {
        let row = lines
            .iter()
            .find(|l| l.contains(label))
            .unwrap_or_else(|| panic!("{label} row missing"));
        let idx = lines.iter().position(|l| l == row).expect("row index");
        assert!(
            !row.contains('\u{2588}') && !row.contains('\u{2591}'),
            "{label} label row must not carry meter glyphs: {row:?}"
        );
        let bar = &lines[idx + 1];
        assert!(
            bar.contains('\u{2588}') && bar.contains('\u{2591}'),
            "{label} meter bar missing: {bar:?}"
        );
    }
    // Values ride the label row (right-aligned), not the bar row.
    let util_row = lines
        .iter()
        .find(|l| l.contains("GPU utilization"))
        .expect("util row");
    assert!(util_row.contains("87%"), "util value missing: {util_row:?}");
    // Stats grid: one row, column-aligned cells (resolved stats only —
    // r13: the fan segment drops), tight units.
    let stats = lines
        .iter()
        .find(|l| l.contains("Temp"))
        .expect("stats row");
    assert!(
        stats.contains("320 / 400W") && stats.contains("Core clock 1800 MHz"),
        "stats grid incomplete: {stats:?}"
    );
    assert!(
        !stats.contains("Fan"),
        "unresolvable fan stat leaked: {stats:?}"
    );
    // Tight units: no spaced value-unit leaks.
    let text = buf_text(&buf);
    assert!(!text.contains(" \u{b0}C"), "spaced temp leaked: {text:?}");
    assert!(
        text.contains("58.6 / 78.1KiB"),
        "tight mem pair missing: {text:?}"
    );
}

/// r11: narrow mode (90 cols) keeps the full composition — head, sub,
/// labelled meters and stats grid — with no row overflowing the panel.
#[test]
fn hardware_narrow_keeps_composition() {
    let buf = render_hardware(90, 12, &populated_app());
    let lines = buf_rows(&buf, 90);
    let text = buf_text(&buf);
    assert!(text.contains("Test GPU 0"), "narrow: head lost: {text:?}");
    assert!(
        text.contains("GPU utilization") && text.contains("VRAM"),
        "narrow: meters lost: {text:?}"
    );
    assert!(
        text.contains("Temp") && text.contains('\u{2588}'),
        "narrow: stats/meter lost: {text:?}"
    );
    for line in &lines {
        assert!(
            line.chars().count() <= 90,
            "narrow row overflow at 90 cols: {line:?}"
        );
    }
}

/// Hardware tab (r11): the GPU panel keeps priority above the CPU/Memory
/// side panels and the experts mosaic — all render inside the content
/// band.
#[test]
fn hardware_tab_gauges_and_mosaic_share_band() {
    let mut app = twelve_requests_app();
    app.view = View::Hardware;
    let buf = render(&mut app, 120, 34);
    let text = buf_text(&buf);
    assert!(text.contains("Test GPU 0"), "GPU head missing");
    assert!(text.contains("CPU"), "CPU panel missing");
    assert!(text.contains("Memory"), "Memory panel missing");
    assert!(text.contains("Experts in VRAM"), "experts mosaic missing");
    // r10 mockup composition: full-width GPU panel on top, CPU + Memory
    // side by side below it, experts mosaic at the bottom — all inside
    // the content band (root inset 1).
    let rows = buf_rows(&buf, 120);
    let hw = find_row(&rows, "\u{250c}GPU").expect("GPU panel title row");
    // The GPU panel spans the FULL band width: \u{250c} at col 1,
    // \u{2510} at col 118 (inner(root) = cols 1..=118 at 120 cols).
    let gpu_top: Vec<char> = rows[hw].chars().collect();
    assert_eq!(
        gpu_top[1], '\u{250c}',
        "GPU panel must start at the band's left edge: {:?}",
        rows[hw]
    );
    assert_eq!(
        gpu_top[118], '\u{2510}',
        "GPU panel must span the full band width: {:?}",
        rows[hw]
    );
    // CPU + Memory panels side by side: both top borders on ONE row,
    // CPU left, Memory right, the CPU panel closing before Memory opens.
    let cpu = find_row(&rows, "\u{250c}CPU").expect("CPU panel title row");
    let mem = find_row(&rows, "\u{250c}Memory").expect("Memory panel title row");
    assert_eq!(cpu, mem, "CPU + Memory must share one row (side by side)");
    assert!(cpu > hw, "side panels must sit below the GPU panel");
    let side = &rows[cpu];
    let cpu_at = side.find("\u{250c}CPU").expect("CPU title");
    let mem_at = side.find("\u{250c}Memory").expect("Memory title");
    assert!(mem_at > cpu_at, "CPU must sit left of Memory: {side:?}");
    assert!(
        side[cpu_at..mem_at].contains('\u{2510}'),
        "CPU panel must close before Memory opens: {side:?}"
    );
    // GPU panel flexes to fill the band: its bottom border closes flush
    // right above the side-panel row (\u{2514} col 1, \u{2518} col 118).
    let gpu_bottom: Vec<char> = rows[cpu - 1].chars().collect();
    assert_eq!(
        gpu_bottom[1],
        '\u{2514}',
        "GPU panel bottom-left border: {:?}",
        rows[cpu - 1]
    );
    assert_eq!(
        gpu_bottom[118],
        '\u{2518}',
        "GPU panel bottom-right border: {:?}",
        rows[cpu - 1]
    );
    // Mosaic sits below the side panels; the requests table stays in its tab.
    let map = find_row(&rows, "Experts in VRAM").expect("mosaic title row");
    assert!(map > cpu, "mosaic must sit below the side panels");
    assert_eq!(
        request_row_count(&buf, 120),
        0,
        "requests table belongs to its own tab"
    );
}

/// v3/v11: `map_glyphs = "blocks"` uses the v2 tier symbols in the grid;
/// the inline legend strip shows dot markers per tier (v13).
#[test]
fn experts_map_blocks_glyph_mode() {
    let mut app = populated_app();
    app.view = View::Hardware; // the mosaic lives in the Hardware tab
    assert_eq!(app.map_glyphs, widgets_hex_default());
    app.map_glyphs = basalt_tui::ui::widgets::MapGlyphs::Blocks;
    let text = buf_text(&render(&mut app, 120, 32));
    // Inline legend strip: dot markers per cell state (r10).
    for expected in [
        "\u{25cf} recent lookup",
        "\u{25cf} in VRAM",
        "\u{25cf} offloaded / RAM",
    ] {
        assert!(text.contains(expected), "legend strip {expected:?} missing");
    }
    // Grid drew tier blocks (peer/ram/ssd symbols) beyond the strip marks.
    let tier_blocks = text.matches('\u{2593}').count()
        + text.matches('\u{2592}').count()
        + text.matches('\u{2591}').count();
    assert!(
        tier_blocks > 20,
        "blocks grid did not render ({tier_blocks} marks)"
    );
    // Hex glyphs absent in blocks mode.
    assert!(
        !text.contains('\u{2b22}') && !text.contains('\u{2b21}'),
        "hex glyphs leaked into blocks mode"
    );
}

/// Convenience: the default glyph mode is hex.
fn widgets_hex_default() -> basalt_tui::ui::widgets::MapGlyphs {
    basalt_tui::ui::widgets::MapGlyphs::default()
}

/// v8: RECENT REQUESTS width tiers — columns append rightward per width and
/// the numeric block stays left-aligned at a FIXED inner column (48 with
/// SLOT/ENDPOINT shown, 26 without).
#[test]
fn requests_table_width_tiers() {
    let mut app = twelve_requests_app();
    // r7: the full mock column set (# / Model / Endpoint / Prompt / Compl /
    // Total / Decode / TTFT / Status) renders from 100-col terminals up —
    // MODEL flexes with the available width instead of dropping, and the
    // Endpoint column goes full-width at 124+ (inner >= 120, the owner's
    // width), ellipsizes at 100-123, and drops only at 80 where the width
    // genuinely cannot carry it (the endpoint stays visible in the Last
    // request panel at every tier).
    for cols in [140usize, 120, 100, 80] {
        let buf = render(&mut app, cols as u16, 34);
        let lines = buf_rows(&buf, cols as u16);
        let header = lines
            .iter()
            .find(|l| l.contains("MODEL"))
            .unwrap_or_else(|| panic!("{cols} cols: header row missing"));
        let with_endpoint = cols >= 100;
        let mut expect = vec!["#", "MODEL"];
        if with_endpoint {
            expect.push("ENDPOINT");
        }
        expect.extend(["PROMPT", "COMPL", "TOTAL", "DECODE", "TTFT", "STATUS"]);
        for col in expect.clone() {
            assert!(
                header.contains(col),
                "{cols} cols missing {col}: {header:?}"
            );
        }
        if !with_endpoint {
            assert!(
                !header.contains("ENDPOINT"),
                "{cols} cols: endpoint must drop at narrow widths: {header:?}"
            );
        }
        let row = lines
            .iter()
            .find(|l| l.contains("req-00"))
            .unwrap_or_else(|| panic!("{cols} cols: req-00 row missing"));
        // Mock-true data values at every tier (comma counts, one-decimal
        // decode, TTFT with unit suffix).
        for val in ["117,898", "100", "200.0", "0.34s"] {
            assert!(
                row.contains(val),
                "{cols} cols: value {val:?} missing: {row:?}"
            );
        }
        // r7: the endpoint rides after MODEL — full path at 124+,
        // ellipsized at 100-123, absent from the row at 80.
        if cols >= 124 {
            assert!(
                row.contains("/v1/chat/completions"),
                "{cols} cols: full endpoint missing: {row:?}"
            );
        } else if with_endpoint {
            assert!(
                row.contains('\u{2026}'),
                "{cols} cols: ellipsized endpoint missing: {row:?}"
            );
        } else {
            assert!(
                !row.contains("/v1/chat"),
                "{cols} cols: endpoint must not render when dropped: {row:?}"
            );
        }
        // MODEL flex: PROMPT starts right after the flexed model column
        // (plus the endpoint block when present) — model_w = inner -
        // (fixed block + spacing), inner = cols - 4.
        let inner = cols - 4;
        let (fixed, ep_w) = if cols >= 124 {
            (82, 28)
        } else if with_endpoint {
            (68, 14)
        } else {
            (54, 0)
        };
        let model_w = inner.saturating_sub(fixed + expect.len() - 1).max(15);
        let prompt_at = if with_endpoint {
            model_w + ep_w + 10
        } else {
            model_w + 9
        };
        assert!(
            numeric_block_starts_at(header, prompt_at),
            "{cols} cols: PROMPT column must start at inner col {prompt_at}: {header:?}"
        );
    }
}

/// r7: the endpoint rides both the table's ENDPOINT column (100+ cols)
/// and the Last request panel — a long path there truncates with an
/// ellipsis.
#[test]
fn endpoint_truncates_with_ellipsis() {
    let mut app = twelve_requests_app();
    app.active_instance_mut().requests[0].path =
        "/v1/chat/completions/very/long/path/example/here".into();
    let buf = render(&mut app, 120, 34);
    let lines = buf_rows(&buf, 120);
    let row = lines
        .iter()
        .find(|l| l.contains("endpoint"))
        .expect("Last request endpoint row missing");
    assert!(
        row.contains('\u{2026}'),
        "endpoint ellipsis missing: {row:?}"
    );
}

/// v8: true when the row's numeric block starts at inner column `col`
/// (measured from the panel's inner content, leading `\u{2502}` border
/// excluded): the gap before the block is blank and the block's first
/// char is not.
fn numeric_block_starts_at(line: &str, col: usize) -> bool {
    let cols: Vec<char> = line.chars().collect();
    // The panel border may sit at a chrome inset — inner content starts
    // right after it.
    let off = cols
        .iter()
        .position(|c| *c == '\u{2502}')
        .map_or(0, |p| p + 1);
    cols.get(off + col - 1).is_some_and(|c| c.is_whitespace())
        && cols.get(off + col).is_some_and(|c| !c.is_whitespace())
}

/// v6: one instance with a full 12-request ring buffer (the fill ceiling).
fn twelve_requests_app() -> App {
    n_requests_app(12)
}

/// r6: one instance with `n` synthetic requests (ids req-00..), for
/// scroll-window and cap tests.
fn n_requests_app(n: usize) -> App {
    let mut app = populated_app();
    app.active_instance_mut().requests = (0..n as i64)
        .map(|i| RequestInfo {
            id: format!("req-{i:02}"),
            path: "/v1/chat/completions".into(),
            slot: Some(i % 2),
            time: 1_733_700_000.0 + i as f64 * 6.0,
            duration_s: Some(3.5 + i as f64),
            output_tokens: Some(100 + i * 50),
            decode_tok_s: Some(200.0 + i as f64),
            prompt_tokens: Some(117_898 - i * 1_000),
            reused: Some(117_608 - i * 1_000),
            ttft_s: Some(0.34 + i as f64 * 0.01),
            hit_rate: Some(0.889 - i as f64 * 0.01),
            finish: Some("stop".into()),
        })
        .collect();
    app
}

/// Split the flat buffer text into terminal rows of `width` cells.
fn buf_rows(buf: &Buffer, width: u16) -> Vec<String> {
    let w = width as usize;
    buf_text(buf)
        .chars()
        .collect::<Vec<char>>()
        .chunks(w)
        .map(|chunk| chunk.iter().collect())
        .collect()
}

/// Count rendered request data rows: table rows carry the `req-NN` ids;
/// panel titles/headers/totals never contain that prefix.
fn request_row_count(buf: &Buffer, width: u16) -> usize {
    buf_rows(buf, width)
        .iter()
        .filter(|l| l.contains("req-"))
        .count()
}

/// Index of the first row containing `needle`, if any.
fn find_row(rows: &[String], needle: &str) -> Option<usize> {
    rows.iter().position(|l| l.contains(needle))
}

/// The Requests tab is the flexible content: at a 34-row terminal the
/// full ring renders inside the band and the footer stays bottom-anchored.
/// r6: the panel title carries the scroll-window position indicator.
#[test]
fn requests_tab_fills_content_band_34_rows() {
    let mut app = twelve_requests_app();
    let buf = render(&mut app, 120, 34);
    let text = buf_text(&buf);
    let rows = buf_rows(&buf, 120);

    // Full ring advertised and rendered (12 fit the viewport, so the
    // title shows the whole range without the scroll hint).
    assert!(
        text.contains("RECENT REQUESTS — 1–12 of 12"),
        "requests panel title wrong"
    );
    let req_rows = request_row_count(&buf, 120);
    assert_eq!(req_rows, 12, "only {req_rows} request rows at 34 rows");

    // Bottom anchor: the footer keymap sits at the last chrome row
    // (root inset 1 => row height-2) with the content above it.
    let footer = find_row(&rows, "quit").expect("footer keymap missing");
    assert_eq!(footer, 32, "footer must anchor at row height-2 at 34 rows");
    let last_request = rows
        .iter()
        .rposition(|l| l.contains("req-"))
        .expect("no request row rendered");
    assert!(
        last_request < footer,
        "request rows must precede the footer"
    );
}

/// Tall terminals: the Requests tab renders all 12 ring requests with
/// the footer bottom-anchored at every height.
#[test]
fn tall_terminal_shows_all_12_requests() {
    let mut app = twelve_requests_app();
    for height in [40u16, 44, 48, 60] {
        let buf = render(&mut app, 120, height);
        let text = buf_text(&buf);
        for i in 0..12 {
            assert!(
                text.contains(&format!("req-{i:02}")),
                "request req-{i:02} missing at {height} rows"
            );
        }
        let n = request_row_count(&buf, 120);
        assert_eq!(n, 12, "{n} request rows at {height} rows (want 12)");
        // Footer bottom-anchored at every height.
        let rows = buf_rows(&buf, 120);
        let footer = find_row(&rows, "quit").expect("footer keymap missing");
        assert_eq!(
            footer,
            height as usize - 2,
            "footer must anchor at row height-2 at {height} rows"
        );
    }
}

/// r6: the scroll window shows exactly one viewport of rows with a
/// position indicator, and keyboard scrolling moves the window against
/// the retained buffer (clamped to a full viewport, Home/End jump).
#[test]
fn requests_scroll_window_and_indicator() {
    let mut app = n_requests_app(30);
    // 120x34: content band 24 rows => table band 17 => interior 15 =>
    // viewport 14 data rows.
    let buf = render(&mut app, 120, 34);
    let text = buf_text(&buf);
    assert!(
        text.contains("RECENT REQUESTS — 1–14 of 30 · ↑/↓ scroll"),
        "scroll-window title missing: {text}"
    );
    for i in 0..14 {
        assert!(
            text.contains(&format!("req-{i:02}")),
            "req-{i:02} missing from the initial window"
        );
    }
    assert!(
        !text.contains("req-14"),
        "rows beyond the viewport must not render"
    );
    // Keyboard scroll: Down moves the window one row at a time.
    app.scroll_requests(1);
    let buf = render(&mut app, 120, 34);
    let text = buf_text(&buf);
    assert!(
        text.contains("RECENT REQUESTS — 2–15 of 30 · ↑/↓ scroll"),
        "scrolled-window title missing: {text}"
    );
    // Page scroll + jump-to-bottom stay clamped to the buffer.
    app.scroll_requests(basalt_tui::state::REQ_PAGE as isize);
    app.scroll_requests_bottom();
    let buf = render(&mut app, 120, 34);
    let text = buf_text(&buf);
    assert!(
        text.contains("RECENT REQUESTS — 17–30 of 30 · ↑/↓ scroll"),
        "bottom-window title missing: {text}"
    );
    assert!(text.contains("req-29"), "last row missing at the bottom");
    // Home jumps back to the top.
    app.scroll_requests_top();
    let buf = render(&mut app, 120, 34);
    assert!(
        buf_text(&buf).contains("RECENT REQUESTS — 1–14 of 30 · ↑/↓ scroll"),
        "top-window title missing after Home"
    );
}

/// r6: full-height usage + the RAM cap — at a tall terminal the table
/// band flexes to fill the content area (the bottom panels stay 7 rows
/// above the footer), and apply_metrics retains at most
/// MAX_RETAINED_REQUESTS entries no matter how much history the
/// endpoint serves.
#[test]
fn requests_full_height_fill_and_cap() {
    let mut app = n_requests_app(60);
    // 120x60: content band 50 => table band 43 => viewport 40 rows.
    let buf = render(&mut app, 120, 60);
    let text = buf_text(&buf);
    assert!(
        text.contains("RECENT REQUESTS — 1–40 of 60 · ↑/↓ scroll"),
        "full-height window title missing: {text}"
    );
    let rows = buf_rows(&buf, 120);
    let title = find_row(&rows, "RECENT REQUESTS").expect("table panel title");
    let last_request = find_row(&rows, "Last request").expect("bottom band");
    // The table band flexes: title row at the content top (row 8), the
    // bottom panel exactly 43 rows below it.
    assert_eq!(title, 8, "table band must start at the content top");
    assert_eq!(last_request - title, 43, "table band must fill the flex");
    // Footer stays bottom-anchored.
    let footer = find_row(&rows, "quit").expect("footer keymap missing");
    assert_eq!(footer, 58, "footer must anchor at row height-2");
    // RAM cap: 600 served requests retain at most the fixed cap.
    let mut capped = App::new(vec![Instance::new("cap", "http://cap.invalid")]);
    let requests: Vec<serde_json::Value> = (0..600)
        .map(|i| {
            serde_json::json!({
                "id": format!("req-{i}"),
                "path": "/v1/chat/completions",
                "prompt_tokens": 100 + i,
                "output_tokens": 10,
            })
        })
        .collect();
    capped.apply_metrics(0, &serde_json::json!({ "requests": requests }));
    assert_eq!(
        capped.active_instance().requests.len(),
        basalt_tui::state::MAX_RETAINED_REQUESTS,
        "retained requests must respect the RAM cap"
    );
}

/// r7: apply_metrics accumulates across polls — the engine serves only
/// the most recent ~12 requests per poll, so two polls with different
/// sets must both survive (deduped by id, newest first), and the
/// full-height scroll window then operates against the accumulated
/// buffer under the RAM cap.
#[test]
fn requests_accumulate_across_polls_and_scroll() {
    let mut app = App::new(vec![Instance::new("acc", "http://acc.invalid")]);
    // Poll 1: five requests (newest first, as `/metrics` serves them).
    let poll1: Vec<serde_json::Value> = (0..5)
        .rev()
        .map(|i| {
            serde_json::json!({
                "id": format!("req-{i}"),
                "path": "/v1/chat/completions",
                "prompt_tokens": 100 + i,
                "output_tokens": 10,
            })
        })
        .collect();
    app.apply_metrics(0, &serde_json::json!({ "requests": poll1 }));
    assert_eq!(app.active_instance().requests.len(), 5);
    // Poll 2: twelve requests, overlapping poll 1 (req-3/req-4 repeat).
    let poll2: Vec<serde_json::Value> = (3..15)
        .rev()
        .map(|i| {
            serde_json::json!({
                "id": format!("req-{i}"),
                "path": "/v1/completions",
                "prompt_tokens": 200 + i,
                "output_tokens": 20,
            })
        })
        .collect();
    app.apply_metrics(0, &serde_json::json!({ "requests": poll2 }));
    // 15 unique requests retained — far beyond one poll's ~12.
    let ids: Vec<String> = app
        .active_instance()
        .requests
        .iter()
        .map(|r| r.id.clone())
        .collect();
    assert_eq!(ids.len(), 15, "accumulated history must exceed one poll");
    assert_eq!(
        ids.first().map(String::as_str),
        Some("req-14"),
        "newest first"
    );
    assert_eq!(ids.last().map(String::as_str), Some("req-0"), "oldest last");
    // Dedupe: every id appears exactly once.
    let mut sorted = ids.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), 15, "duplicate ids must be merged");
    // The repeated id keeps the NEWEST copy (poll-2 data).
    let r4 = app
        .active_instance()
        .requests
        .iter()
        .find(|r| r.id == "req-4")
        .unwrap();
    assert_eq!(
        r4.prompt_tokens,
        Some(204),
        "dedupe must keep the newest copy"
    );
    // The scroll window operates against the accumulated buffer:
    // 120x60 => viewport 40 rows, all 15 accumulated requests fit.
    let buf = render(&mut app, 120, 60);
    let text = buf_text(&buf);
    assert!(
        text.contains("RECENT REQUESTS — 1–15 of 15"),
        "accumulated window title missing: {text}"
    );
    for i in 0..15 {
        assert!(
            text.contains(&format!("req-{i}")),
            "req-{i} missing from the accumulated table"
        );
    }
    // Scroll/cap against the accumulated buffer: a third poll pushes
    // past the viewport and the cap, and the window stays clamped.
    let poll3: Vec<serde_json::Value> = (15..620)
        .rev()
        .map(|i| {
            serde_json::json!({
                "id": format!("req-{i}"),
                "path": "/v1/chat/completions",
                "prompt_tokens": 300 + i,
                "output_tokens": 30,
            })
        })
        .collect();
    app.apply_metrics(0, &serde_json::json!({ "requests": poll3 }));
    let total = app.active_instance().requests.len();
    assert_eq!(
        total,
        basalt_tui::state::MAX_RETAINED_REQUESTS,
        "accumulation must stay capped at MAX_RETAINED_REQUESTS"
    );
    let buf = render(&mut app, 120, 60);
    let text = buf_text(&buf);
    assert!(
        text.contains(&format!("RECENT REQUESTS — 1–40 of {total} · ↑/↓ scroll")),
        "scroll window must operate on the accumulated buffer: {text}"
    );
    app.scroll_requests_bottom();
    let buf = render(&mut app, 120, 60);
    let text = buf_text(&buf);
    assert!(
        text.contains(&format!(
            "RECENT REQUESTS — 461–{total} of {total} · ↑/↓ scroll"
        )),
        "bottom window must clamp to the accumulated buffer: {text}"
    );
}

/// The Logs tab renders its status bar + stream over the persistent
/// chrome at a normal terminal size (no toggle, no compressed zones).
#[test]
fn logs_tab_renders_with_full_data() {
    let mut app = twelve_requests_app();
    app.view = View::Logs;
    let buf = render(&mut app, 120, 34);
    let text = buf_text(&buf);
    assert!(text.contains("filter:"), "logs status bar missing");
    assert!(text.contains("buffered"), "logs buffered count missing");
    // Log lines from the fixture render in the tab.
    for expected in ["model loaded", "cache evicted", "request failed"] {
        assert!(text.contains(expected), "log line {expected:?} missing");
    }
    // Chrome persists; the requests table stays out of the band.
    assert!(
        !text.contains("RECENT REQUESTS"),
        "requests panel leaked into the logs tab"
    );
    // Footer bottom-anchored.
    let rows = buf_rows(&buf, 120);
    let footer = find_row(&rows, "quit").expect("footer keymap missing");
    assert_eq!(footer, 32, "footer must anchor at row height-2");
}

// ---------------------------------------------------------------------------
// r3 — SLOTS tab: per-slot cards + slot-summary panel.
// ---------------------------------------------------------------------------

/// Render only the SLOTS tab at the given area (card grid + summary).
fn render_slots(width: u16, height: u16, app: &App) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
    term.draw(|f| {
        let area = ratatui::layout::Rect::new(0, 0, width, height);
        ui::slots::render(app, area, f, ui::theme::theme(0));
    })
    .expect("draw slots");
    term.backend().buffer().clone()
}

/// Two-slot fixture for the card tests: slot 0 carries draft/hit stats,
/// slot 1 is a bare idle slot; ctx values 0/262K and 112K/262K.
fn two_slot_fixture() -> App {
    let mut app = App::new(vec![Instance::new("slots", "http://slots.invalid")]);
    let inst = app.active_instance_mut();
    inst.conn = ConnState::Live;
    inst.slots = Some(json!([
        {
            "id": 0,
            "state": "idle",
            "ctx_used": 0.0,
            "n_ctx": 262144.0,
            "drafts_offered": 100,
            "drafts_accepted": 66,
            "hit": { "vram": 0.946, "peer": 0.0, "cpu": 0.054, "lookups_s": 0.0 }
        },
        {
            "id": 1,
            "state": "idle",
            "ctx_used": 112000.0,
            "n_ctx": 262144.0
        }
    ]));
    app
}

/// n-slot fixture with cycling states (active / idle / frozen) for the
/// grid-adaptation and summary-aggregate tests.
fn n_slot_fixture(n: usize) -> App {
    let states = ["active", "idle", "frozen", "loading"];
    let mut app = App::new(vec![Instance::new("slots", "http://slots.invalid")]);
    let inst = app.active_instance_mut();
    inst.conn = ConnState::Live;
    inst.slots = Some(json!(
        (0..n)
            .map(|i| json!({
                "id": i,
                "state": states[i % states.len()],
                "ctx_used": 1000.0 * (i as f64 + 1.0),
                "n_ctx": 131072.0
            }))
            .collect::<Vec<_>>()
    ));
    app
}

/// Width of the bracketed meter on a card row: from '[' through ']' inclusive.
fn meter_width(line: &str) -> Option<usize> {
    let open = line.find('[')?;
    let close = line.rfind(']')?;
    (close > open).then(|| line[open..=close].chars().count())
}

#[test]
fn slots_cards_one_per_slot_with_summary() {
    // r3: one card per slot (name + status, fluid ctx meter, used/total
    // tokens, generations, expert hits) + a Slot summary panel.
    let buf = render_slots(100, 16, &two_slot_fixture());
    let text = buf_text(&buf);
    assert!(text.contains("slot-0"), "slot-0 card missing");
    assert!(text.contains("slot-1"), "slot-1 card missing");
    assert!(text.contains("Slot summary"), "summary panel missing");
    // Card content: status, ctx tokens, generations, expert-hit breakdown.
    assert!(text.contains("idle"), "slot state missing");
    assert!(text.contains("0 / 262K tok"), "slot-0 ctx tokens missing");
    assert!(
        text.contains("112K / 262K tok"),
        "slot-1 ctx tokens missing"
    );
    assert!(text.contains("gen 66 66.0%"), "generations line missing");
    assert!(text.contains("VRAM 94.6%"), "expert hit breakdown missing");
    // Fluid ctx meter on the cards (bracketed bar).
    let lines = buf_rows(&buf, 100);
    assert!(
        lines
            .iter()
            .any(|l| l.contains('[') && meter_width(l).is_some()),
        "ctx meter missing from cards"
    );
    // Summary aggregates: capacity + in-use + state counts.
    assert!(text.contains("capacity"), "summary capacity missing");
    assert!(text.contains("in use"), "summary in-use missing");
    assert!(text.contains("active"), "summary state counts missing");
}

#[test]
fn slots_grid_adapts_to_slot_count() {
    // 2 slots -> 2 cards side by side (one row band), not a forced 2x2.
    let rows = buf_rows(&render_slots(100, 16, &two_slot_fixture()), 100);
    let r0 = find_row(&rows, "slot-0").expect("slot-0 card row");
    let r1 = find_row(&rows, "slot-1").expect("slot-1 card row");
    assert_eq!(r0, r1, "two slots must render side by side");
    // 4 slots -> 4 cards on one row band at a wide terminal.
    let rows = buf_rows(&render_slots(140, 16, &n_slot_fixture(4)), 140);
    for i in 0..4 {
        let r = find_row(&rows, &format!("slot-{i}"))
            .unwrap_or_else(|| panic!("slot-{i} card missing"));
        assert_eq!(r, r0.min(r1), "all 4 cards share one row band");
    }
    // Narrow terminal: cards still render without panic.
    let text = buf_text(&render_slots(40, 16, &n_slot_fixture(3)));
    assert!(text.contains("slot-0"), "narrow: card missing");
    assert!(text.contains("Slot summary"), "narrow: summary missing");
}

#[test]
fn slots_summary_aggregates_states() {
    // 4 slots cycling active/idle/frozen/loading -> loading counts as
    // active in the summary.
    let buf = render_slots(120, 16, &n_slot_fixture(4));
    let text = buf_text(&buf);
    assert!(text.contains("active 2"), "active count missing: {text:?}");
    assert!(text.contains("idle 1"), "idle count missing: {text:?}");
    assert!(text.contains("frozen 1"), "frozen count missing: {text:?}");
    // Capacity + in-use totals across all slots.
    assert!(text.contains("capacity"), "capacity missing: {text:?}");
    assert!(text.contains("in use"), "in-use missing: {text:?}");
}

#[test]
fn slots_empty_state_renders() {
    // No /slots data: grid placeholder + summary placeholder, no panic.
    let mut app = App::new(vec![Instance::new("slots", "http://slots.invalid")]);
    app.active_instance_mut().conn = ConnState::Live;
    let text = buf_text(&render_slots(100, 16, &app));
    assert!(
        text.contains("Waiting for /slots data..."),
        "slots pending placeholder missing: {text:?}"
    );
    assert!(
        text.contains("waiting for /slots data..."),
        "summary pending placeholder missing: {text:?}"
    );
}

// --- r8 — SLOTS: compact cards, placeholder-stable rows, adaptive grid ---

/// r8: cards are content-sized — the grid + summary stack at the top of
/// the band and the space below stays empty whitespace (no stretching).
#[test]
fn slots_cards_compact_not_stretched() {
    let rows = buf_rows(&render_slots(100, 30, &two_slot_fixture()), 100);
    // r9: grid band anchored at the top — card borders occupy rows 0..=5
    // (CARD_H = 6); flexible whitespace in the middle; the summary panel
    // anchored at the band BOTTOM (title at height - SUMMARY_H = row 25).
    assert_eq!(find_row(&rows, "slot-0").unwrap(), 0, "card title row");
    assert_eq!(
        find_row(&rows, "Slot summary").unwrap(),
        25,
        "summary bottom-anchored at band bottom"
    );
    // Row 5 is the card bottom border.
    assert!(
        rows[5].contains('\u{2514}'),
        "card bottom border missing: {:?}",
        rows[5]
    );
    // Everything between the grid and the summary is flexible whitespace
    // — cards do NOT stretch to fill the terminal.
    for (y, row) in rows.iter().enumerate().skip(6).take(19) {
        assert!(
            row.trim().is_empty(),
            "row {y} should be whitespace between grid and summary: {row:?}"
        );
    }
}

/// r8: every card renders a FIXED row structure with placeholders when
/// data is absent — a bare slot (id only) lays out identically to a
/// populated one (summary band never shifts).
#[test]
fn slots_fixed_rows_regardless_of_data() {
    // Bare slot: only an id — all fields fall back to placeholders.
    let mut app = App::new(vec![Instance::new("slots", "http://slots.invalid")]);
    app.active_instance_mut().conn = ConnState::Live;
    app.active_instance_mut().slots = Some(json!([ { "id": 7 } ]));
    let bare = buf_rows(&render_slots(100, 16, &app), 100);
    let text = bare.concat();
    assert!(text.contains("ctx 0"), "missing ctx placeholder: {text:?}");
    assert!(
        text.contains("\u{25cb} IDLE"),
        "missing idle placeholder pill: {text:?}"
    );
    assert!(
        text.contains("0 / 0 tok"),
        "missing token placeholders: {text:?}"
    );
    assert!(
        text.contains("gen 0"),
        "missing generations placeholder: {text:?}"
    );
    assert!(
        text.contains("experts \u{2014}"),
        "missing experts placeholder: {text:?}"
    );
    // Same geometry as a populated 2-slot render: grid band 6 rows at the
    // top, summary bottom-anchored (title at row 11) — data presence
    // never shifts layout.
    assert_eq!(find_row(&bare, "slot-7").unwrap(), 0, "bare card title row");
    assert_eq!(
        find_row(&bare, "Slot summary").unwrap(),
        11,
        "bare summary position"
    );
    let populated = buf_rows(&render_slots(100, 16, &two_slot_fixture()), 100);
    assert_eq!(
        find_row(&populated, "Slot summary").unwrap(),
        find_row(&bare, "Slot summary").unwrap(),
        "summary position must not shift with data presence"
    );
}

/// r8: the grid adapts to the live slot count at compact card height —
/// 8 slots wrap to two card rows (4 per row) above the summary.
#[test]
fn slots_grid_wraps_at_eight_slots() {
    let rows = buf_rows(&render_slots(140, 30, &n_slot_fixture(8)), 140);
    assert_eq!(find_row(&rows, "slot-0").unwrap(), 0, "first card row");
    assert_eq!(
        find_row(&rows, "slot-4").unwrap(),
        7,
        "second card row (CARD_H + GUTTER)"
    );
    assert_eq!(
        find_row(&rows, "Slot summary").unwrap(),
        25,
        "summary bottom-anchored below two card rows"
    );
}

// --- r9 — SLOTS: alignment/anchoring fixes (owner live re-check) ---

/// r9 fix 1: the status pill renders as a true two-column row — ctx size
/// left, pill right-aligned FLUSH at the card's inner right edge — and
/// its flush edge is length-stable: IDLE vs DECODING-length states end
/// at the same column.
#[test]
fn slots_status_pill_flush_right_length_stable() {
    // Single full-width card at 100 cols: inner content spans cols 1..=98,
    // so the flush column for row-1 content is 98.
    let pill_row = |state: &str| {
        let mut app = App::new(vec![Instance::new("slots", "http://slots.invalid")]);
        app.active_instance_mut().conn = ConnState::Live;
        app.active_instance_mut().slots = Some(json!([
            { "id": 0, "state": state, "ctx_used": 0.0, "n_ctx": 262144.0 }
        ]));
        let rows = buf_rows(&render_slots(100, 16, &app), 100);
        let row = find_row(&rows, "ctx 262K").expect("row-1 ctx size");
        rows[row].clone()
    };
    let short = pill_row("idle");
    let long = pill_row("decoding");
    assert!(
        short.contains("\u{25cb} IDLE"),
        "idle pill missing: {short:?}"
    );
    assert!(
        long.contains("\u{25cb} DECODING"),
        "decoding pill missing: {long:?}"
    );
    // Last meaningful column of the row: panel borders sit at cols 0 and
    // 99, so inner content must end at col 98 (the inner right edge).
    let flush = |line: &str| {
        let chars: Vec<char> = line.chars().collect();
        chars
            .iter()
            .rposition(|c| *c != ' ' && *c != '\u{2502}')
            .expect("row has content")
    };
    assert_eq!(flush(&short), 98, "IDLE pill not flush right: {short:?}");
    assert_eq!(flush(&long), 98, "DECODING pill not flush right: {long:?}");
    assert_eq!(
        flush(&short),
        flush(&long),
        "pill position must not shift with status-text length"
    );
}

/// r9 fix 2: the summary panel is sticky at the BOTTOM of the content
/// band — grid at the top, flexible whitespace in the middle, summary
/// anchored at the band bottom (at any band height).
#[test]
fn slots_summary_bottom_anchored() {
    for (width, height) in [(100u16, 16u16), (100, 30), (140, 40)] {
        let rows = buf_rows(&render_slots(width, height, &two_slot_fixture()), width);
        // Grid anchored at the top ...
        assert_eq!(
            find_row(&rows, "slot-0").unwrap(),
            0,
            "{width}x{height}: grid must anchor at the band top"
        );
        // ... and the summary title sits at height - SUMMARY_H (bottom).
        let summary = find_row(&rows, "Slot summary")
            .unwrap_or_else(|| panic!("{width}x{height}: summary panel missing"));
        assert_eq!(
            summary,
            height as usize - 5,
            "{width}x{height}: summary must anchor at the band bottom"
        );
    }
}

/// r9 fix 3: the meter row is the bar only — it spans the full inner
/// width and reaches the flush column with no trailing bare number;
/// the ctx-used % lives in the token row below WITH a label
/// ("… tok · NN.N% used"). No truncation at any tier.
#[test]
fn slots_meter_row_full_width_bar_labelled_pct() {
    for width in [100u16, 140] {
        let mut app = App::new(vec![Instance::new("slots", "http://slots.invalid")]);
        app.active_instance_mut().conn = ConnState::Live;
        app.active_instance_mut().slots = Some(json!([
            { "id": 0, "state": "idle", "ctx_used": 63000.0, "n_ctx": 262144.0 }
        ]));
        let rows = buf_rows(&render_slots(width, 16, &app), width);
        // Meter row: the bracketed bar spans the full inner width and
        // reaches the flush column — no trailing bare number, no clipping.
        let meter = find_row(&rows, "[").expect("meter row missing");
        assert_eq!(
            meter_width(&rows[meter]).unwrap(),
            width as usize - 3,
            "{width}: bar must span the full inner width"
        );
        assert_eq!(
            rows[meter].chars().nth(width as usize - 2),
            Some(']'),
            "{width}: bar must reach the inner right edge"
        );
        // Token row: the ctx-used % folded in WITH a label.
        let tok = find_row(&rows, "tok").expect("token row missing");
        assert!(
            rows[tok].contains("63K / 262K tok \u{00b7} 24.0% used"),
            "{width}: labelled pct missing from token row: {:?}",
            rows[tok]
        );
    }
}

/// r9 fix 4: the gen block (`gen <accepted> <accept-%>`) ends FLUSH at
/// the card's inner right edge; the `gen 0` placeholder keeps the same
/// flush-right anchoring when draft stats are unreported.
#[test]
fn slots_gen_block_flush_right() {
    // Single full-width card at 100 cols: inner content ends at col 98.
    let last_col = |line: &str| {
        let chars: Vec<char> = line.chars().collect();
        chars
            .iter()
            .rposition(|c| *c != ' ' && *c != '\u{2502}')
            .expect("row has content")
    };
    // Populated draft stats: "gen 66 66.0%" right-aligned, flush right.
    let mut app = App::new(vec![Instance::new("slots", "http://slots.invalid")]);
    app.active_instance_mut().conn = ConnState::Live;
    app.active_instance_mut().slots = Some(json!([
        {
            "id": 0, "state": "idle", "ctx_used": 0.0, "n_ctx": 262144.0,
            "drafts_offered": 100, "drafts_accepted": 66
        }
    ]));
    let rows = buf_rows(&render_slots(100, 16, &app), 100);
    let tok = find_row(&rows, "tok").expect("token row missing");
    assert!(
        rows[tok].contains("gen 66 66.0%"),
        "gen block missing: {:?}",
        rows[tok]
    );
    assert_eq!(
        last_col(&rows[tok]),
        98,
        "gen block must end flush at the inner right edge: {:?}",
        rows[tok]
    );
    // Unreported draft stats: the "gen 0" placeholder still renders,
    // flush right, on the same row.
    let mut bare = App::new(vec![Instance::new("slots", "http://slots.invalid")]);
    bare.active_instance_mut().conn = ConnState::Live;
    bare.active_instance_mut().slots = Some(json!([ { "id": 0 } ]));
    let rows = buf_rows(&render_slots(100, 16, &bare), 100);
    let tok = find_row(&rows, "tok").expect("token row missing (bare)");
    assert!(
        rows[tok].contains("gen 0"),
        "gen 0 placeholder missing: {:?}",
        rows[tok]
    );
    assert_eq!(
        last_col(&rows[tok]),
        98,
        "gen 0 placeholder must end flush right: {:?}",
        rows[tok]
    );
}

// ======================================================================
// v11 — experts map inverted-ember mosaic.
// ======================================================================

/// v11 fixture: n experts sampled (total = n), tier ramp, routed ramp
/// (spans the window so 4 relative shades appear), recent ramp (every 5th
/// hot <1s, the rest idle).
fn experts_fixture(n: usize, total: u64) -> App {
    let mut app = App::new(vec![Instance::new("experts", "http://experts.invalid")]);
    let inst = app.active_instance_mut();
    inst.conn = ConnState::Live;
    inst.experts_map = Some(ExpertsMap {
        total,
        window_s: 5.0,
        tier: (0..n).map(|i| (i % 4) as i64).collect(),
        routed: (0..n).map(|i| i as f64).collect(),
        recent: (0..n).map(|i| if i % 5 == 0 { 0.5 } else { 3.0 }).collect(),
    });
    app
}

/// v11 fixture: routed skewed toward a single window-max expert (heat
/// contrast under light traffic).
fn experts_fixture_skewed_routed() -> App {
    let mut app = experts_fixture(10240, 10240);
    if let Some(m) = app.active_instance_mut().experts_map.as_mut() {
        let n = m.routed.len();
        for (i, v) in m.routed.iter_mut().enumerate().take(n) {
            *v = if i == 0 { 100.0 } else { (i % 32) as f64 };
        }
    }
    app
}

/// Render only the experts-map panel into a width x height TestBuffer.
fn render_experts_panel(width: u16, height: u16, app: &App) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
    term.draw(|f| {
        let t = basalt_tui::ui::theme::theme(app.theme_idx);
        basalt_tui::ui::experts_map::render(app, f.area(), f, t);
    })
    .expect("draw");
    term.backend().buffer().clone()
}

/// v12: distinct foreground colors among idle field cells (v13: filled
/// hexagon on the default bg) — the 2-3 dim-range shade steps of the
/// calm field.
fn distinct_dim_shades(buf: &Buffer) -> usize {
    let mut shades: Vec<ratatui::style::Color> = Vec::new();
    for cell in buf.content() {
        if cell.symbol() == "\u{2b22}" && cell.bg == ratatui::style::Color::Reset {
            let fg = cell.fg;
            if !shades.contains(&fg) {
                shades.push(fg);
            }
        }
    }
    shades.len()
}

/// v11 task 1: adaptive row coverage + stride fill + caption.
#[test]
fn experts_map_v11_adaptive_coverage() {
    let app = experts_fixture(10240, 10240);
    // Tall panel (120x12, inner 118 >= 60): 7 grid rows -> 7*118 = 826.
    let tall = render_experts_panel(120, 12, &app);
    let tall_text = buf_text(&tall);
    assert!(
        tall_text.contains("826 of 10240 experts sampled"),
        "tall stride caption wrong: {:?}",
        tall_text.lines().find(|l| l.contains("experts sampled"))
    );
    // Short panel (120x8): 3 grid rows -> 3*118 = 354.
    let short = render_experts_panel(120, 8, &app);
    let short_text = buf_text(&short);
    assert!(
        short_text.contains("354 of 10240 experts sampled"),
        "short stride caption wrong: {:?}",
        short_text.lines().find(|l| l.contains("experts sampled"))
    );
    // Stride fill: shown scales with rows x inner (tall shows more).
    assert!(
        tall_text.contains("826") && short_text.contains("354"),
        "stride fill did not scale with rows"
    );
}

/// v11 task 2 (r10 restyle): relative heat shades + ember-accent hot
/// cells (no block bg) + state legend strip.
#[test]
fn experts_map_v11_heat_emergency_legend() {
    let app = experts_fixture_skewed_routed();
    let t = basalt_tui::ui::theme::theme(app.theme_idx);
    // Tall panel (120x12): 8 rows of grid.
    let buf = render_experts_panel(120, 12, &app);
    // r10: 2-3 grey shade steps across calm-field cells.
    let shades = distinct_dim_shades(&buf);
    assert!(shades >= 2, "expected >=2 shade steps, got {shades}");
    // r10: hot cells stand out in the ember accent — full ember fg, no bg fill.
    let ember = ember_fg_cells(&buf);
    assert!(!ember.is_empty(), "no hot cells rendered");
    for (fg, bg) in &ember {
        assert_eq!(*fg, t.ember, "hot cell fg != full ember");
        assert_eq!(
            *bg,
            ratatui::style::Color::Reset,
            "hot cell must not carry a block bg"
        );
    }
    // Wide (inner 118 >= 60): standalone inline legend strip line.
    let wide_rows = buf_rows(&buf, 120);
    assert!(
        wide_rows
            .iter()
            .any(|l| l.contains("\u{25cf} recent lookup") && !l.contains("experts sampled")),
        "wide inline legend strip missing"
    );
    // Narrow (inner 40 < 60): no standalone strip; caption carries the
    // map. Height 14 keeps the wrapped head-sub (2 rows at 40 cols),
    // the 8 grid rows and the wrapped caption inside the panel.
    let narrow_buf = render_experts_panel(42, 14, &app);
    let narrow_rows = buf_rows(&narrow_buf, 42);
    assert!(
        narrow_rows.iter().any(|l| l.contains("experts sampled")),
        "narrow caption missing"
    );
    assert!(
        !narrow_rows
            .iter()
            .any(|l| { l.contains("\u{25cf} recent lookup") && !l.contains("experts sampled") }),
        "narrow should fold the legend into the caption, not a standalone strip"
    );
    // Empty map degrades to caption-only (no panic).
    let empty = render_experts_panel(120, 12, &empty_app());
    let empty_text = buf_text(&empty);
    assert!(
        empty_text.contains("no sampled experts yet..."),
        "empty placeholder missing"
    );
    assert!(
        empty_text.contains("0 of 0 experts sampled"),
        "empty caption missing"
    );
}

/// v12 fixture: routed skewed so ~10% of experts sit in the top decile
/// (high routed) and the rest are low; recent alternates so only a subset
/// of the top decile is also < 1s (selective ember).
fn experts_fixture_with_decile_routed() -> App {
    let mut app = experts_fixture(1000, 10240);
    if let Some(m) = app.active_instance_mut().experts_map.as_mut() {
        let n = m.routed.len();
        for i in 0..n {
            m.routed[i] = if i % 10 == 0 {
                50.0 + (i % 7) as f64
            } else {
                (i % 5) as f64
            };
            m.recent[i] = if i % 3 == 0 { 0.5 } else { 5.0 };
        }
    }
    app
}

/// v12: cells carrying a real background fill (the inverted ember tiles);
/// the caption's decorative [tile] marker and legend swatches use Reset bg.
fn inverted_cells(buf: &Buffer) -> Vec<(ratatui::style::Color, ratatui::style::Color)> {
    let mut cells = Vec::new();
    for cell in buf.content() {
        if cell.symbol() != " " && cell.bg != ratatui::style::Color::Reset {
            cells.push((cell.fg, cell.bg));
        }
    }
    cells
}

/// v12: calm-field cells — idle glyphs (v13: filled hexagon) with a dim
/// fg and no bg fill; returns (fg, bg) per cell.
fn dim_cells(buf: &Buffer) -> Vec<(ratatui::style::Color, ratatui::style::Color)> {
    let mut cells = Vec::new();
    for cell in buf.content() {
        if cell.symbol() == "\u{2b22}" && cell.bg == ratatui::style::Color::Reset {
            cells.push((cell.fg, cell.bg));
        }
    }
    cells
}

/// r10: hot-cell styles — hex grid cells carrying the ember accent fg
/// (theme 0; no bg fill — the calm mosaic has no orange block bgs).
fn ember_fg_cells(buf: &Buffer) -> Vec<(ratatui::style::Color, ratatui::style::Color)> {
    let ember = basalt_tui::ui::theme::theme(0).ember;
    let mut cells = Vec::new();
    for cell in buf.content() {
        if cell.symbol() == "\u{2b22}" && cell.fg == ember {
            cells.push((cell.fg, cell.bg));
        }
    }
    cells
}

/// v12: number of rendered grid cells (hot + calm hexes; caption and
/// legend markers are excluded by the helpers' bg/symbol filters).
fn shown_count(buf: &Buffer) -> usize {
    inverted_cells(buf).len() + dim_cells(buf).len()
}

/// r10 task 1: selective ember — only top-decile routed AND recent < 1s
/// cells carry the ember accent fg; the calm field is grey shades with
/// no bg fills and 2-3 routed shade steps.
#[test]
fn experts_map_selective_ember() {
    let app = experts_fixture_with_decile_routed(); // ~10% high routed, rest low
    let buf = render_experts_panel(120, 6, &app);
    // Only top-decile + recent<1s cells carry the ember accent: ~1/3 of
    // the top decile here, so well under 10% of shown cells (+2 slack).
    let hot = ember_fg_cells(&buf);
    let shown = shown_count(&buf);
    assert!(shown > 0, "grid did not render");
    assert!(
        hot.len() <= shown / 10 + 2,
        "ember not selective: {} of {shown} hot",
        hot.len()
    );
    // Non-hot cells: calm grey field, no background fill.
    let dim = dim_cells(&buf);
    assert!(
        dim.len() >= shown - hot.len(),
        "calm field incomplete: {} dim of {shown} shown",
        dim.len()
    );
    assert!(
        dim.iter().all(|c| c.1 == ratatui::style::Color::Reset),
        "calm cells must not carry background fills"
    );
    // 2-3 subtle grey shade steps exist among calm cells (routed quantile).
    assert!(
        distinct_dim_shades(&buf) >= 2,
        "calm field lacks routed shade steps"
    );
}

/// v12: the self-explaining caption line ("N of TOTAL experts sampled ...")
/// of a rendered experts panel at `width` cols.
fn caption_of(buf: &Buffer, width: u16) -> String {
    buf_rows(buf, width)
        .into_iter()
        .find(|l| l.contains("experts sampled"))
        .unwrap_or_default()
}

/// v12: parse the sampled-expert count N from the caption's leading
/// "N of TOTAL experts sampled".
fn shown_from_caption(cap: &str) -> usize {
    // Skip the panel border char, take the leading digit run (N).
    let digits: String = cap
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().unwrap_or(0)
}

/// v12: number of grid rows in a rendered panel — glyph-dense rows
/// (>= 10 map glyphs); the legend strip and caption carry far fewer.
fn rows_of(buf: &Buffer, width: u16) -> usize {
    buf_rows(buf, width)
        .iter()
        .filter(|l| {
            l.chars()
                .filter(|c| *c == '\u{2b22}' || *c == '\u{2b21}')
                .count()
                >= 10
        })
        .count()
}

/// v12: inner width of a panel at `width` cols (1-col borders each side).
fn inner_of(width: u16) -> usize {
    (width as usize).saturating_sub(2)
}

/// v12 task 2: self-explaining caption — `N of TOTAL experts sampled ·
/// R×C grid · [tile] = hot (<1s, top decile) · shades = routed` with N =
/// rows × inner stride coverage and R×C the live grid dimensions.
#[test]
fn experts_map_caption_grid_dims() {
    let app = experts_fixture(10240, 10240);
    // Height 8 -> inner 6 = head-sub + legend strip + 3 grid rows + caption.
    let panel = render_experts_panel(120, 8, &app);
    let cap = caption_of(&panel, 120);
    assert!(!cap.is_empty(), "caption line missing");
    assert!(
        cap.contains("experts sampled"),
        "caption wording wrong: {cap}"
    );
    assert!(cap.contains("grid"), "grid dims missing: {cap}");
    assert!(cap.contains("hot"), "hot legend missing: {cap}");
    // N == rows × inner (stride coverage).
    let rows = rows_of(&panel, 120);
    assert_eq!(rows, 3, "120x7 panel should budget 3 grid rows");
    assert_eq!(
        shown_from_caption(&cap),
        rows * inner_of(120),
        "caption N != rows × inner coverage: {cap}"
    );
    // R×C live grid dims present verbatim.
    assert!(
        cap.contains(&format!("{rows}×{} grid", inner_of(120))),
        "caption missing live grid dims: {cap}"
    );
    // Hot + shades legend fragments per spec.
    assert!(
        cap.contains("hot (<1s, top decile)"),
        "hot fragment missing: {cap}"
    );
    assert!(
        cap.contains("shades = routed"),
        "shades fragment missing: {cap}"
    );
}

// ======================================================================
// v13 — dark field + dot-marker legend + glyph size/row density.
// ======================================================================

/// v13 task 1: dark field — non-ember map cells keep the default panel
/// background (no fills); tier identity comes from the glyph foreground
/// (dim tier hue, >=2 distinct routed shade steps); ember gate unchanged
/// (inverted tiles keep ember bg + dark fg).
#[test]
fn experts_map_dark_field() {
    let app = experts_fixture(10240, 10240);
    let buf = render_experts_panel(120, 7, &app);
    // Field cells (idle grid glyphs): default panel bg, no fills.
    let field = dim_cells(&buf);
    assert!(!field.is_empty(), "dark field did not render");
    assert!(
        field.iter().all(|c| c.1 == ratatui::style::Color::Reset),
        "field cells must keep the default panel bg (no fills)"
    );
    // r10: calm grey foregrounds with >=2 distinct routed shade steps.
    assert!(
        distinct_dim_shades(&buf) >= 2,
        "field lacks >=2 grey fg shade steps"
    );
    // r10: hot cells stand out in the ember accent — full ember fg on the
    // default panel bg, NO orange block background.
    let t = basalt_tui::ui::theme::theme(app.theme_idx);
    let ember = ember_fg_cells(&buf);
    assert!(!ember.is_empty(), "ember hot cells missing");
    for (fg, bg) in &ember {
        assert_eq!(*fg, t.ember, "hot cell fg != full ember");
        assert_eq!(
            *bg,
            ratatui::style::Color::Reset,
            "hot cell must not carry a block bg"
        );
    }
}

/// v13: the inline legend strip line — the first inner content row
/// (row 1, directly below the panel's top border/title). Wide panels
/// carry the dot-marker legend there; narrow panels start the grid.
/// r11: the inline legend strip sits at buffer row 2 (row 0 = top
/// border, row 1 = the r11 head-sub line).
fn legend_line(buf: &Buffer, width: u16) -> String {
    buf_rows(buf, width).get(2).cloned().unwrap_or_default()
}

/// r10 task 2 + r13: bigger-dot legend — `● <name>` per cell state
/// (dot in the state hue, name in text); inline at inner >= 60,
/// folded into the caption below that; no block glyphs in the legend
/// row.
#[test]
fn experts_map_dot_legend() {
    let app = experts_fixture(10240, 10240);
    let t = basalt_tui::ui::theme::theme(app.theme_idx);
    // Wide (120 cols, inner 118 >= 60): inline dot-marker strip.
    // Height 8 -> inner 6 = head-sub + legend strip + 3 grid rows + caption.
    let wide = render_experts_panel(120, 8, &app);
    let legend = legend_line(&wide, 120);
    for name in ["recent lookup", "in VRAM", "offloaded / RAM"] {
        assert!(
            legend.contains(&format!("\u{25cf} {name}")),
            "legend missing dot marker for {name}: {legend}"
        );
    }
    assert!(!legend.contains('█'), "no block glyphs in legend");
    // r10: dots carry the FULL state hue (ember / accent / mid grey).
    let hues = [
        t.ember,
        t.accent,
        basalt_tui::ui::experts_map::tint_of(
            t.bg,
            t.dim,
            basalt_tui::ui::experts_map::GREY_SHADES[1],
        ),
    ];
    let row = &wide.content()[2 * 120_usize..3 * 120_usize];
    let dots: Vec<_> = row
        .iter()
        .filter(|c| c.symbol() == "\u{25cf}")
        .map(|c| c.fg)
        .collect();
    assert_eq!(dots.len(), 3, "expected 3 legend dots, got {}", dots.len());
    for (dot, hue) in dots.iter().zip(hues.iter()) {
        assert_eq!(
            *dot, *hue,
            "legend dot not the full state hue: {dot:?} vs {hue:?}"
        );
    }
    // Narrow (50 cols, inner 48 < 60): no standalone strip; the legend
    // folds into the caption instead. Height 14 keeps the wrapped
    // caption (grid capped at 8 rows) fully inside the panel.
    let narrow = render_experts_panel(50, 14, &app);
    let narrow_rows = buf_rows(&narrow, 50);
    assert!(
        !legend_line(&narrow, 50).contains("\u{25cf} recent lookup"),
        "narrow should fold the legend into the caption, not a standalone strip"
    );
    assert!(
        narrow_rows
            .iter()
            .any(|l| l.contains("\u{25cf} recent lookup")),
        "narrow caption missing the folded dot legend"
    );
}

/// v13 task 1b (owner add-on): bigger glyphs + contiguous rows — idle
/// field cells carry the FILLED hexagon (ember tiles keep it on the
/// ember bg); grid rows pack contiguously with no blank spacer rows
/// between map rows; coverage cap 3-8 unchanged.
#[test]
fn experts_map_glyph_size_rows() {
    let app = experts_fixture(10240, 10240);
    let buf = render_experts_panel(120, 12, &app);
    // (1) Bigger glyphs: idle field cells (default bg) carry the filled
    // hexagon, far beyond the single caption marker.
    let filled_idle = buf
        .content()
        .iter()
        .filter(|c| c.symbol() == "\u{2b22}" && c.bg == ratatui::style::Color::Reset)
        .count();
    assert!(
        filled_idle > 20,
        "idle field cells must carry the filled hexagon (got {filled_idle})"
    );
    // (2) Contiguous rows: grid rows (glyph-dense rows, >= 10 map glyphs)
    // pack with no blank spacer rows between them.
    let grid_row_idx: Vec<usize> = buf_rows(&buf, 120)
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            l.chars()
                .filter(|c| *c == '\u{2b22}' || *c == '\u{2b21}')
                .count()
                >= 10
        })
        .map(|(i, _)| i)
        .collect();
    assert!(grid_row_idx.len() >= 3, "grid rows missing");
    let run = grid_row_idx.last().unwrap() - grid_row_idx.first().unwrap() + 1;
    assert_eq!(
        run,
        grid_row_idx.len(),
        "blank spacer rows between grid rows: {grid_row_idx:?}"
    );
    // (3) Coverage cap 3-8 unchanged.
    use basalt_tui::ui::experts_map::map_grid_rows;
    assert_eq!(map_grid_rows(6, 118), 3, "short panel floors at 3 rows");
    assert_eq!(map_grid_rows(40, 118), 8, "very tall panel caps at 8 rows");
}

/// v14 task 1: per-channel tint blend — tint = base + (accent - base) * amount.
#[test]
fn experts_map_tint_of_blend() {
    use basalt_tui::ui::experts_map::tint_of;
    use ratatui::style::Color;
    // 30% toward accent, per channel rounded.
    let tint = tint_of(Color::Rgb(0, 0, 0), Color::Rgb(100, 200, 50), 0.30);
    assert_eq!(tint, Color::Rgb(30, 60, 15));
    // amount 0.0 == base; amount 1.0 == accent.
    assert_eq!(
        tint_of(Color::Rgb(10, 20, 30), Color::Rgb(200, 100, 50), 0.0),
        Color::Rgb(10, 20, 30)
    );
    assert_eq!(
        tint_of(Color::Rgb(10, 20, 30), Color::Rgb(200, 100, 50), 1.0),
        Color::Rgb(200, 100, 50)
    );
    // Rounding: 0.5 rounds up per channel.
    assert_eq!(
        tint_of(Color::Rgb(0, 0, 0), Color::Rgb(1, 1, 1), 0.5),
        Color::Rgb(1, 1, 1) // 0.5 -> 1 (round half away handled by .round())
    );
}

/// r10: hot cells stand out in the ember accent (full ember fg) and
/// active in-VRAM cells in the theme accent — fg hues only, NO orange
/// block backgrounds anywhere in the mosaic.
#[test]
fn experts_map_hot_cells_accent_no_bg() {
    let app = experts_fixture_skewed_routed();
    let t = basalt_tui::ui::theme::theme(app.theme_idx);
    let buf = render_experts_panel(120, 12, &app);
    let hot = ember_fg_cells(&buf);
    assert!(!hot.is_empty(), "no hot cells rendered");
    for (fg, bg) in &hot {
        assert_eq!(*fg, t.ember, "hot cell fg != full ember");
        assert_eq!(
            *bg,
            ratatui::style::Color::Reset,
            "hot cell must not carry a block bg"
        );
    }
    // Active in-VRAM cells (tier 0, not hot) stand out in the accent fg.
    let accent_cells = buf
        .content()
        .iter()
        .filter(|c| {
            c.symbol() == "\u{2b22}" && c.fg == t.accent && c.bg == ratatui::style::Color::Reset
        })
        .count();
    assert!(accent_cells > 0, "no accent in-VRAM cells rendered");
    // No grid cell anywhere carries a non-Reset bg (no block fills).
    let filled = buf
        .content()
        .iter()
        .filter(|c| {
            (c.symbol() == "\u{2b22}" || c.symbol() == "\u{2b21}")
                && c.bg != ratatui::style::Color::Reset
        })
        .count();
    assert_eq!(filled, 0, "mosaic cells carry block backgrounds");
}

/// r2 smoke check: fixed chrome must not clip at narrow and wide widths.
/// r3/r5: title(1) + stats(1) + hero(4) + tabs(1) — hero = rows 3..=6,
/// tab bar = row 7 (per draw()'s chrome layout, root inset 1).
#[test]
fn tab_structure_width_smoke_100x30_and_140x40() {
    for (width, height) in [(100u16, 30u16), (140u16, 40u16)] {
        let mut app = populated_app();
        let buf = render(&mut app, width, height);
        let w = buf.area().width as usize;
        let line = |y: u16| -> String {
            buf.content()[y as usize * w..(y as usize + 1) * w]
                .iter()
                .map(|c| c.symbol())
                .collect()
        };
        // draw() insets via inner(): title row 1, stats row 2, hero rows
        // 3..=6 (label / value+unit / sub / sparkline), tab bar row 7.
        let hero: String = (3..=6u16).map(&line).collect();
        for label in ["DECODE", "PREFILL", "EXPERTS", "GPU"] {
            assert!(
                hero.contains(label),
                "{width}x{height}: hero tile '{label}' clipped from hero strip"
            );
        }
        let tabs = line(7);
        for label in ["Requests", "Slots", "Hardware", "Logs"] {
            assert!(
                tabs.contains(label),
                "{width}x{height}: tab label '{label}' clipped from tab bar"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// r13-resume: render-level coverage for the r13 checklist — scroll keys move
// the rendered window (content + title indicator + clamping), meter bars use
// the Slots-tab bracketed fluid bar within the panel borders, the Memory head
// dedups (no duplicated label, no host-RAM sub), swap resolves via the engine
// field with a placeholder fallback, and GPU/CPU drop unresolvable segments
// (never `n/a`).
// ---------------------------------------------------------------------------

/// r13: every logs-scroll key mapping (Up/Down step, PageUp/PageDown page,
/// Home/End jump) moves the rendered window — content shifts, the panel
/// title indicator follows, and the offset clamps at both ends.
#[test]
fn r13_logs_scroll_keys_drive_window_content() {
    let mut app = n_logs_app(30);
    app.view = View::Logs;
    // 120x34 => viewport 19 lines (logbar 3 + stream 21 => interior 19).
    // Top: oldest line first, indicator carries the window.
    let text = buf_text(&render(&mut app, 120, 34));
    assert!(
        text.contains("LOGS — 1–19 of 30 · ↑/↓ scroll"),
        "top-window title missing: {text}"
    );
    assert!(
        text.contains("stream line 00") && text.contains("stream line 18"),
        "top-window content missing: {text}"
    );
    assert!(
        !text.contains("stream line 19"),
        "line 19 leaked into the top window: {text}"
    );
    // Down: one-line step.
    app.scroll_logs(1);
    let text = buf_text(&render(&mut app, 120, 34));
    assert!(
        text.contains("LOGS — 2–20 of 30 · ↑/↓ scroll"),
        "down-step title missing: {text}"
    );
    assert!(
        text.contains("stream line 01") && text.contains("stream line 19"),
        "down-step content missing: {text}"
    );
    assert!(
        !text.contains("stream line 00"),
        "line 00 leaked after stepping down: {text}"
    );
    // PageUp: full page back, clamped at the top.
    app.scroll_logs(-(basalt_tui::state::LOG_PAGE as isize));
    let text = buf_text(&render(&mut app, 120, 34));
    assert!(
        text.contains("LOGS — 1–19 of 30 · ↑/↓ scroll"),
        "pageup clamp title missing: {text}"
    );
    assert!(
        text.contains("stream line 00") && !text.contains("stream line 19"),
        "pageup clamp content wrong: {text}"
    );
    // PageDown: full page forward.
    app.scroll_logs(basalt_tui::state::LOG_PAGE as isize);
    let text = buf_text(&render(&mut app, 120, 34));
    assert!(
        text.contains("LOGS — 11–29 of 30 · ↑/↓ scroll"),
        "pagedown title missing: {text}"
    );
    assert!(
        text.contains("stream line 10") && text.contains("stream line 28"),
        "pagedown content missing: {text}"
    );
    // End: jump to the bottom — the offset clamps to the last full window.
    app.scroll_logs_bottom();
    let text = buf_text(&render(&mut app, 120, 34));
    assert!(
        text.contains("LOGS — 12–30 of 30 · ↑/↓ scroll"),
        "end-jump title missing: {text}"
    );
    assert!(
        text.contains("stream line 29") && !text.contains("stream line 10"),
        "end-jump content wrong: {text}"
    );
    assert_eq!(
        app.log_scroll, 11,
        "renderer must persist the clamped offset (30 - 19 viewport)"
    );
    // Home: jump back to the top.
    app.scroll_logs_top();
    let text = buf_text(&render(&mut app, 120, 34));
    assert!(
        text.contains("LOGS — 1–19 of 30 · ↑/↓ scroll"),
        "home-jump title missing: {text}"
    );
    assert!(
        text.contains("stream line 00"),
        "home-jump content wrong: {text}"
    );
    // Up past the top clamps at zero.
    app.scroll_logs(-5);
    assert_eq!(app.log_scroll, 0, "over-scroll past the top must clamp");
}

/// r13 + owner: the CPU panel keeps the head ("CPU — <model>") + the
/// utilization meter while its source resolves + the Temp stat when
/// cpu_ccd resolves; the model name carries the core count, so no
/// separate cores sub-line, and unresolvable power/clock stats drop
/// entirely (no `n/a`).
#[test]
fn r13_hardware_cpu_panel_head_meter_no_cores_sub() {
    // Resolved sources: head + utilization meter + Temp stat render.
    let mut app = populated_app();
    app.active_instance_mut().cpu_temp = Some(54.0);
    app.view = View::Hardware;
    let text = buf_text(&render(&mut app, 120, 48));
    assert!(text.contains("CPU — Test CPU"), "CPU head missing: {text}");
    assert!(
        text.contains("Utilization") && text.contains("35%"),
        "CPU utilization meter missing: {text}"
    );
    assert!(text.contains("Temp 54°C"), "cpu_temp stat missing: {text}");
    assert!(
        !text.contains(" cores"),
        "redundant cores sub-line leaked: {text}"
    );
    assert!(
        !text.contains("n/a"),
        "unresolvable CPU stats leaked as n/a: {text}"
    );
    // Unresolved sources: the meter drops; the Temp stat renders from
    // `cpu_temp` (host hwmon k10temp/coretemp — r14: cpu_ccd is per-CCD
    // utilization, not temperature).
    let mut bare = populated_app();
    {
        let inst = bare.active_instance_mut();
        inst.cpu_name = None;
        inst.cpu_util = None;
        inst.cpu_temp = Some(52.0);
    }
    bare.view = View::Hardware;
    let text = buf_text(&render(&mut bare, 120, 48));
    assert!(
        !text.contains("Utilization"),
        "meter rendered without a source: {text}"
    );
    assert!(text.contains("Temp 52°C"), "cpu_temp stat missing: {text}");
    assert!(
        !text.contains(" cores") && !text.contains("n/a"),
        "discipline leaked in the bare CPU panel: {text}"
    );
    // Graceful drop: no hwmon sensor -> no CPU Temp stat, no `n/a`.
    let mut no_sensor = populated_app();
    no_sensor.active_instance_mut().cpu_temp = None;
    no_sensor.view = View::Hardware;
    let text = buf_text(&render(&mut no_sensor, 120, 48));
    assert!(
        text.contains("CPU — Test CPU") && text.contains("Utilization"),
        "CPU head/meter dropped without temp: {text}"
    );
    assert!(!text.contains("n/a"), "temp drop leaked n/a: {text}");
}

/// r13: Memory head dedup — the panel title carries "Memory", so the
/// content head is capacity segments only (no duplicated "Memory —"
/// label, no "host RAM" sub); the Used meter renders real numbers and
/// the swap row keeps an em-dash placeholder + empty fluid bar while
/// no source resolves (never `n/a`).
#[test]
fn r13_hardware_memory_head_dedup_and_swap_placeholder() {
    let mut app = populated_app();
    app.view = View::Hardware;
    let buf = render(&mut app, 120, 48);
    let text = buf_text(&buf);
    assert!(
        !text.contains("Memory —"),
        "duplicated Memory head label leaked: {text}"
    );
    assert!(
        !text.contains("host RAM"),
        "host RAM sub-line leaked: {text}"
    );
    assert!(text.contains("62.5 KiB"), "capacity head missing: {text}");
    assert!(
        text.contains("Used — 23.4 / 62.5KiB") && text.contains("38%"),
        "used meter missing: {text}"
    );
    // Swap unresolvable in the fixture: placeholder row kept (em-dash
    // value + empty fluid bar), never `n/a`.
    let rows = buf_rows(&buf, 120);
    let swap = find_row(&rows, "Swap").expect("swap row missing");
    let bar = &rows[swap + 1];
    assert!(
        bar.contains('[') && bar.contains(']') && bar.contains('░') && !bar.contains('█'),
        "swap placeholder bar not empty-fluid: {bar:?}"
    );
    assert!(
        !text.contains("n/a"),
        "n/a leaked into the hardware tab: {text}"
    );
}

/// r13: swap resolving via the engine field — meter + value render real
/// numbers within the bracketed fluid bar. (The /proc/meminfo fallback
/// lives in the state layer — unit-tested there; at render level the
/// unresolved case is the em-dash placeholder covered above.)
#[test]
fn r13_hardware_swap_engine_field_renders_real_numbers() {
    let mut app = populated_app();
    {
        let inst = app.active_instance_mut();
        inst.swap_used = Some(4096.0);
        inst.swap_total = Some(16384.0);
    }
    app.view = View::Hardware;
    let buf = render(&mut app, 120, 48);
    let text = buf_text(&buf);
    assert!(
        text.contains("Swap — 4.0 / 16.0KiB") && text.contains("25%"),
        "swap meter value missing: {text}"
    );
    let rows = buf_rows(&buf, 120);
    let swap = find_row(&rows, "Swap — 4.0 / 16.0KiB").expect("swap label row");
    let bar = &rows[swap + 1];
    assert!(
        bar.contains('[') && bar.contains(']') && bar.contains('█') && bar.contains('░'),
        "swap bar not bracketed fluid: {bar:?}"
    );
    assert!(
        !text.contains("n/a"),
        "n/a leaked into the hardware tab: {text}"
    );
}

/// r13: GPU panels drop unresolvable segments entirely (no `n/a`) — the
/// rich GPU keeps head + sub-line + both meters + the stats grid; the
/// sparse GPU (every slot None) degrades to the "GPU <index>" head with
/// no meters and no stats.
#[test]
fn r13_hardware_gpu_panels_drop_unresolvable_no_na() {
    let mut app = populated_app();
    app.view = View::Hardware;
    let text = buf_text(&render(&mut app, 120, 48));
    // Rich GPU (index 0): head, resolved sub-line, meters, stats grid.
    assert!(
        text.contains("Test GPU 0"),
        "GPU model-name head missing: {text}"
    );
    assert!(
        text.contains("driver 555.00 · CUDA 12.9"),
        "GPU sub-line missing: {text}"
    );
    assert!(
        text.contains("GPU utilization") && text.contains("87%"),
        "GPU utilization meter missing: {text}"
    );
    assert!(
        text.contains("VRAM — 58.6 / 78.1KiB") && text.contains("75%"),
        "VRAM meter missing: {text}"
    );
    assert!(
        text.contains("Temp 64°C") && text.contains("Power 320 / 400W"),
        "GPU stats grid missing: {text}"
    );
    // Sparse GPU (index 1, every slot None): head fallback; meters and
    // stats drop — exactly one utilization/VRAM meter across both panels.
    assert!(
        text.contains("GPU 1"),
        "sparse GPU head fallback missing: {text}"
    );
    assert_eq!(
        text.matches("GPU utilization").count(),
        1,
        "utilization meter must drop for the sparse GPU: {text}"
    );
    assert_eq!(
        text.matches("VRAM —").count(),
        1,
        "VRAM meter must drop for the sparse GPU: {text}"
    );
    assert!(
        !text.contains("n/a"),
        "unresolvable GPU segments leaked as n/a: {text}"
    );
}
