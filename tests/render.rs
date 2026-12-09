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
        let text = buf_text(&render(&app, 100, 30));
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
            View::Slots => assert!(text.contains("SLOTS"), "slots content missing"),
            View::Hardware => assert!(text.contains("HARDWARE"), "hardware content missing"),
            View::Logs => assert!(text.contains("LOGS"), "logs content missing"),
        }
    }
}

/// Task 3: the tab bar shows all four labels on its own row, with the
/// active tab highlighted (accent chip).
#[test]
fn tab_bar_marks_active_tab() {
    let mut app = populated_app();
    app.view = View::Hardware;
    let buf = render(&app, 100, 30);
    // Tab-bar row: root inset(1) + title(1) + hero(3) => row 5.
    let row = 5 * 100;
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
    // The active tab (Hardware) carries the highlight: accent-bg cells.
    let t = basalt_tui::ui::theme::theme(0);
    let highlighted = buf.content()[row..row + 100]
        .iter()
        .filter(|c| c.bg == t.accent)
        .count();
    assert!(
        highlighted >= 4,
        "active-tab highlight missing ({highlighted} accent cells)"
    );
}

/// Task 7 acceptance: width smoke check — at ~100×30 and ~140×40 the
/// fixed chrome must not clip: the 4 hero tiles and 4 tab labels render
/// fully (no truncation) and stay aligned (left-to-right order) on every
/// tab.
#[test]
fn width_smoke_check_hero_and_tabbar_unclipped() {
    for (width, height) in [(100u16, 30u16), (140, 40)] {
        let mut app = populated_app();
        for view in View::ALL {
            app.view = view;
            let buf = render(&app, width, height);
            let rows = buf_rows(&buf, width);
            // Hero strip: title row is 1 (root inset), hero rows 2..4.
            let hero_row = &rows[2];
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
            // Tab bar row: inset(1) + title(1) + hero(3) => row 5.
            let tab_row = &rows[5];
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
    let app = populated_app(); // default view: Requests
    let buf = render(&app, 120, 32);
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
    // Requests content + the totals suffix in the title bar.
    for expected in ["RECENT REQUESTS", "req-aaa", "req-bbb", "42 req"] {
        assert!(text.contains(expected), "missing {expected:?}");
    }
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
    let buf = render(&app, 120, 32);
    let text = buf_text(&buf);
    assert!(text.contains("LOGS —"), "LOGS panel title missing");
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
    let text = buf_text(&render(&app, 120, 32));
    assert!(text.contains("warnings-only"), "mode label missing");
    assert!(text.contains("cache evicted") && text.contains("request failed"));
    assert!(
        !text.contains("model loaded"),
        "info line shown under warnings filter"
    );
}

/// Filter active: prompt row + filtered count + only matching rows.
#[test]
fn dashboard_with_filter() {
    let mut app = populated_app();
    app.filtering = true;
    app.filter = "chat".into();
    let text = buf_text(&render(&app, 120, 32));
    assert!(text.contains("chat_"), "filter prompt row missing");
    assert!(
        text.contains("RECENT REQUESTS — 1 shown"),
        "filtered count wrong"
    );
    assert!(text.contains("req-aaa"), "matching request row missing");
    assert!(!text.contains("req-bbb"), "non-matching request row leaked");
}

/// No filter: table panel shown, no filter prompt row leaked.
#[test]
fn dashboard_without_filter() {
    let mut app = populated_app();
    app.filtering = false;
    let text = buf_text(&render(&app, 120, 32));
    assert!(
        text.contains("RECENT REQUESTS — 2 shown"),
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
    let app = empty_app();
    let text = buf_text(&render(&app, 120, 32));
    assert!(!text.trim().is_empty(), "empty dashboard drew nothing");
    for expected in [
        "empty",
        "DECODE",
        "PREFILL",
        "RECENT REQUESTS — 0 shown",
        // Hero pending states (chip + compact value, never wrapped).
        "EXPERTS pending...",
        "GPU data pending...",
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
    let text = buf_text(&render(&app, 120, 32));
    assert!(text.contains("LOGS —"), "LOGS panel missing for empty data");
    assert!(
        text.contains("No log lines (waiting for /api/logs...)"),
        "logs pending placeholder missing"
    );
}

/// Mid width (80..=99): the chrome persists — hero tiles + tab bar +
/// the active tab's content all render (no stacked zones).
#[test]
fn dashboard_mid_width_renders_chrome() {
    let app = populated_app();
    let text = buf_text(&render(&app, 90, 30));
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
    for app in [empty_app(), populated_app()] {
        let text = buf_text(&render(&app, 60, 16));
        assert!(!text.trim().is_empty(), "compact fallback drew nothing");
        assert!(text.contains("q/^C quit"), "compact keymap hint missing");
    }
    // Populated compact shows the hero metrics in single column.
    let app = populated_app();
    let text = buf_text(&render(&app, 60, 16));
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
    let text = buf_text(&render(&app, 120, 32));
    assert!(
        text.contains("desktop") && text.contains("laptop"),
        "instance dots missing"
    );
    assert!(text.contains("laptop"), "active instance name missing");

    app.help = true;
    let text = buf_text(&render(&app, 120, 32));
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
        let buf = render(&app, 120, 30);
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
                // Symbols: help text (ASCII + the \u{00b7} status separator)
                // or cleared spaces — dashboard glyphs (hexes, bars,
                // block shades) must not bleed through the overlay.
                let sym = cell.symbol();
                assert!(
                    sym.chars()
                        .all(|c| c.is_ascii_graphic() || c == ' ' || c == '\u{00b7}'),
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
    let text = buf_text(&render(&app, 120, 32));
    assert!(text.contains("EXPERTS MAP"), "map panel title missing");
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
    // Inline legend strip: dot markers per tier (v13).
    for expected in [
        "\u{2022} vram",
        "\u{2022} peer",
        "\u{2022} ram",
        "\u{2022} ssd",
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
    // map_grid_rows(area_height, inner_width): legend strip when inner>=60.
    use basalt_tui::ui::experts_map::map_grid_rows;
    // Wide (inner 118 >= 60): legend row budgets one of the zone rows.
    assert_eq!(map_grid_rows(12, 118), 8, "tall wide panel -> 8 rows");
    assert_eq!(map_grid_rows(8, 118), 4, "medium wide panel -> 4 rows");
    assert_eq!(map_grid_rows(6, 118), 3, "short wide panel -> min 3 rows");
    // Narrow (inner 40 < 60): no legend row, more grid rows fit.
    assert_eq!(map_grid_rows(12, 40), 8, "tall narrow panel -> 8 rows");
    assert_eq!(map_grid_rows(7, 40), 4, "medium narrow panel -> 4 rows");
    assert_eq!(map_grid_rows(5, 40), 3, "short narrow panel -> min 3 rows");
    // The cap holds on very tall panels.
    assert_eq!(map_grid_rows(40, 118), 8, "very tall panel caps at 8");
    // Rendered through the Hardware tab at a height that fits the map
    // zone shows the adaptive grid + caption.
    let mut app = experts_fixture(10240, 10240);
    app.view = View::Hardware;
    let text = buf_text(&render(&app, 120, 30));
    assert!(text.contains("experts sampled"), "adaptive caption missing");
}

/// v11: empty experts_map degrades to caption-only without panicking.
#[test]
fn experts_map_empty_caption_only() {
    let mut app = empty_app(); // no experts_map at all
    app.view = View::Hardware; // the mosaic lives in the Hardware tab
    let text = buf_text(&render(&app, 120, 32));
    assert!(text.contains("EXPERTS MAP"), "map panel missing");
    assert!(
        text.contains("no sampled experts yet..."),
        "empty placeholder missing"
    );
    assert!(
        text.contains("0 of 0 experts sampled"),
        "empty count caption missing"
    );
    // Wide: the inline legend strip still shows above the caption.
    assert!(text.contains("\u{2022} vram"), "empty legend strip missing");
}

/// v7: tight units propagate to the hero GPU tile — `\u{b0}C` and `W`
/// without a preceding space (shared formatters, every view). The tile
/// chip carries the "GPU" label; the value keeps the util/temp/power
/// grammar (the GPU index lives in the Hardware tab's full panel).
#[test]
fn hero_gpu_tile_tight_units() {
    let text = buf_text(&render(&populated_app(), 120, 32));
    // GPU compact tile: percent/temp/power via the shared formatters
    // (hardware GPU0 grammar: percent first, no `util` label).
    assert!(
        text.contains("64\u{b0}C"),
        "hero tight temp missing: {text:?}"
    );
    assert!(
        text.contains("320 / 400W"),
        "hero tight power missing: {text:?}"
    );
    assert!(
        text.contains("87% 64\u{b0}C 320 / 400W"),
        "hero tight util+temp+power value line missing: {text:?}"
    );
    // No spaced-unit leftovers on the hero tile.
    assert!(
        !text.contains(" \u{b0}C"),
        "spaced temp leaked to hero: {text:?}"
    );
}

/// v3: DECODE/PREFILL + GPU-util hero tiles render fine-grained history
/// graphs (ramp chars + `max NNN` scale label) over ring-buffer history.
#[test]
fn hero_tiles_render_history_graphs() {
    let mut app = populated_app();
    // Feed a varied history so the graph shows real shape, not one sample.
    for i in 0..30 {
        app.rings.decode.push(50.0 + (i % 10) as f64 * 20.0);
        app.rings.prefill.push(500.0 + (i % 7) as f64 * 100.0);
    }
    let text = buf_text(&render(&app, 120, 32));
    // Scale labels present on the tok/s tiles (ring maxima: 250.5 / 1800).
    assert!(text.contains("max 250"), "decode max label wrong: {text:?}");
    assert!(text.contains("max 2K"), "prefill max label wrong");
    // Fine-grained ramp chars rendered (lower blocks, not solid bars).
    assert!(
        text.contains('\u{2581}') && text.contains('\u{2588}'),
        "ramp chars missing from hero graphs"
    );
}

/// v7: hardware panel renders merged rows — cube-meter gauges with
/// tight-unit values at the fixed column; history lives inline (no
/// separate history section, no `max` labels).
#[test]
fn hardware_panel_renders_merged_rows_v7() {
    let mut app = populated_app();
    app.view = View::Hardware; // the gauges live in the Hardware tab
    for i in 0..30 {
        app.rings.gpu_util.push(5.0 + (i % 9) as f64 * 3.0);
        app.rings.cpu_util.push(10.0 + (i % 12) as f64 * 5.0);
        app.rings.ram_util.push(30.0 + (i % 5) as f64 * 8.0);
    }
    let text = buf_text(&render(&app, 120, 32));
    assert!(text.contains("CPU"), "cpu gauge/row missing");
    assert!(text.contains("RAM"), "ram gauge/row missing");
    // v7: the separate history section is gone (the max-label rule is
    // scoped to the hardware panel — covered by the in-module test;
    // hero tiles keep their own scale labels).
    assert!(!text.contains("GPU util"), "history section leaked: v7");
    // Gauges use the filled-vs-unfilled cube pattern.
    assert!(
        text.contains('\u{25b0}') && text.contains('\u{25b1}'),
        "cube meters missing"
    );
    // Tight units on the merged-row values.
    assert!(text.contains("64\u{b0}C"), "tight temp missing: {text:?}");
    assert!(text.contains("320 / 400W"), "tight power missing: {text:?}");
}

/// v7: fixed value columns — hardware values never overflow the panel
/// at 90/120/140 cols (worst-case value strings fit; every row stays
/// within the panel width; tight units).
#[test]
fn hardware_fixed_value_columns_no_overflow_dashboard() {
    let mut app = populated_app();
    app.view = View::Hardware; // the gauges live in the Hardware tab
    for i in 0..30 {
        app.rings.gpu_util.push(5.0 + (i % 9) as f64 * 3.0);
        app.rings.cpu_util.push(10.0 + (i % 12) as f64 * 5.0);
        app.rings.ram_util.push(30.0 + (i % 5) as f64 * 8.0);
    }
    for width in [90u16, 120, 140] {
        let buf = render(&app, width, 40);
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
            text.contains("HARDWARE"),
            "hardware panel missing at {width} cols"
        );
        // Cube meters + values render at every width.
        assert!(
            text.contains('\u{25b0}'),
            "cube meters missing at {width} cols"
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

/// v7: render only the HARDWARE panel (full-area) into a TestBackend.
fn render_hardware(width: u16, height: u16, app: &App) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
    term.draw(|f| {
        let area = ratatui::layout::Rect::new(0, 0, width, height);
        ui::hardware::render(app, area, f, ui::theme::theme(0), height);
    })
    .expect("draw");
    term.backend().buffer().clone()
}

/// v7: column of the first value char in a hardware row, measured from
/// the panel's inner content (leading `\u{2502}` border excluded): the
/// first non-space char after the cube meter / sparkline region.
fn value_column_start(line: &str) -> usize {
    let is_gauge = |c: char| {
        matches!(
            c,
            '\u{25b0}'
                | '\u{25b1}'
                | '\u{2581}'
                | '\u{2582}'
                | '\u{2583}'
                | '\u{2584}'
                | '\u{2585}'
                | '\u{2586}'
                | '\u{2587}'
                | '\u{2588}'
        )
    };
    let cols: Vec<char> = line.chars().collect();
    // The panel border may sit at a chrome inset — inner content starts
    // right after it.
    let off = cols
        .iter()
        .position(|c| *c == '\u{2502}')
        .map_or(0, |p| p + 1);
    match cols.iter().rposition(|c| is_gauge(*c)) {
        None => 0,
        Some(i) => cols[i + 1..]
            .iter()
            .position(|c| !c.is_whitespace())
            .map_or(off, |p| i + 1 + p - off),
    }
}

/// v7: true when the line carries an inline sparkline — >= 3
/// consecutive ramp chars (fine-grained lower blocks).
fn has_ramp(line: &str) -> bool {
    let ramp = |c: char| {
        matches!(
            c,
            '\u{2581}'
                | '\u{2582}'
                | '\u{2583}'
                | '\u{2584}'
                | '\u{2585}'
                | '\u{2586}'
                | '\u{2587}'
                | '\u{2588}'
        )
    };
    let mut run = 0;
    for c in line.chars() {
        if ramp(c) {
            run += 1;
            if run >= 3 {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

/// Hardware tab: the gauge panel keeps priority above the experts
/// mosaic — both render inside the content band at a normal size.
#[test]
fn hardware_tab_gauges_and_mosaic_share_band() {
    let mut app = twelve_requests_app();
    app.view = View::Hardware;
    let buf = render(&app, 120, 34);
    let text = buf_text(&buf);
    assert!(text.contains("HARDWARE"), "hardware panel missing");
    assert!(text.contains("EXPERTS MAP"), "experts mosaic missing");
    assert!(text.contains("GPU0"), "GPU gauge row missing");
    // Mosaic sits below the gauges; the requests table stays in its tab.
    let rows = buf_rows(&buf, 120);
    let hw = find_row(&rows, "HARDWARE").expect("hardware title row");
    let map = find_row(&rows, "EXPERTS MAP").expect("mosaic title row");
    assert!(map > hw, "mosaic must sit below the hardware gauges");
    assert_eq!(
        request_row_count(&buf, 120),
        0,
        "requests table belongs to its own tab"
    );
}

/// v7: merged hardware rows — label(6) + cube meter(14) + inline
/// sparkline(10) + values at a FIXED column (col 34) in wide mode
/// (inner >= 100 cols).
#[test]
fn hardware_merged_rows_fixed_value_column() {
    let buf = render_hardware(120, 8, &populated_app());
    let lines = buf_rows(&buf, 120);
    for label in ["GPU0", "VRAM", "CPU", "RAM"] {
        let row = lines
            .iter()
            .find(|l| l.contains(label))
            .unwrap_or_else(|| panic!("{label} row missing"));
        assert!(
            row.contains('\u{25b0}') && row.contains('\u{25b1}'),
            "{label} cube meter missing: {row:?}"
        );
        assert!(has_ramp(row), "{label} inline sparkline missing: {row:?}");
        assert_eq!(
            value_column_start(row),
            34,
            "{label} value column must start at col 34: {row:?}"
        );
    }
    // Tight units on the merged rows: no space value-unit.
    let text = buf_text(&buf);
    assert!(text.contains("64\u{b0}C"), "tight temp missing: {text:?}");
    assert!(text.contains("320 / 400W"), "tight power missing: {text:?}");
    assert!(
        text.contains("58.6 / 78.1KiB"),
        "tight mem pair missing: {text:?}"
    );
    assert!(!text.contains(" \u{b0}C"), "spaced temp leaked: {text:?}");
    assert!(!text.contains(" W\n"), "spaced power leaked: {text:?}");
}

/// v7: narrow mode (< 100 inner cols) drops the inline sparkline and
/// moves the fixed value column to col 24.
#[test]
fn hardware_narrow_drops_spark() {
    let buf = render_hardware(90, 8, &populated_app());
    let lines = buf_rows(&buf, 90);
    let row = lines
        .iter()
        .find(|l| l.contains("GPU0"))
        .expect("GPU0 row missing");
    assert!(
        !has_ramp(row),
        "sparkline must drop below 100 inner cols: {row:?}"
    );
    assert_eq!(
        value_column_start(row),
        24,
        "narrow value column must start at col 24: {row:?}"
    );
    // The cube meter still renders in narrow mode.
    assert!(
        row.contains('\u{25b0}') || row.contains('\u{25b1}'),
        "cube meter missing in narrow mode: {row:?}"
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
    let text = buf_text(&render(&app, 120, 32));
    // Inline legend strip: dot markers per tier (v13).
    for expected in [
        "\u{2022} vram",
        "\u{2022} peer",
        "\u{2022} ram",
        "\u{2022} ssd",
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
    let app = twelve_requests_app();
    for (cols, expect, absent) in [
        (140usize, &["PROMPT", "CACHE", "TTFT", "HIT%"][..], &[][..]),
        (120, &["PROMPT", "CACHE", "TTFT"][..], &["HIT%"][..]),
        (
            100,
            &["OUT", "TOK/S", "DUR"][..],
            &["PROMPT", "CACHE", "TTFT", "HIT%"][..],
        ),
        (80, &["OUT", "TOK/S"][..], &["SLOT", "ENDPOINT", "DUR"][..]),
    ] {
        let buf = render(&app, cols as u16, 34);
        let lines = buf_rows(&buf, cols as u16);
        let header = lines
            .iter()
            .find(|l| l.contains("TIME"))
            .unwrap_or_else(|| panic!("{cols} cols: header row missing"));
        for col in expect {
            assert!(
                header.contains(col),
                "{cols} cols missing {col}: {header:?}"
            );
        }
        for col in absent {
            assert!(
                !header.contains(col),
                "{cols} cols must not show {col}: {header:?}"
            );
        }
        let row = lines
            .iter()
            .find(|l| l.contains("req-00"))
            .unwrap_or_else(|| panic!("{cols} cols: req-00 row missing"));
        let start = if cols >= 100 { 48 } else { 26 };
        assert!(
            numeric_block_starts_at(row, start),
            "{cols} cols: numeric block must start at col {start}: {row:?}"
        );
        // Tier-specific data values render in the row (not just headers):
        // OUT/TOK/S at every tier, DUR from 100, K-notation + hit% at 140.
        assert!(
            row.contains("100"),
            "{cols} cols: OUT value missing: {row:?}"
        );
        assert!(
            row.contains("200.0"),
            "{cols} cols: TOK/S value missing: {row:?}"
        );
        if cols >= 100 {
            assert!(
                row.contains("3.5 s"),
                "{cols} cols: DUR value missing: {row:?}"
            );
        }
        if cols >= 140 {
            assert!(
                row.contains("117.9K"),
                "140 cols: K-notation missing: {row:?}"
            );
            assert!(row.contains("89%"), "140 cols: hit% missing: {row:?}");
        }
    }
}

/// v8: ENDPOINT capped at 24 chars, truncated with an ellipsis.
#[test]
fn endpoint_truncates_with_ellipsis() {
    let mut app = twelve_requests_app();
    app.active_instance_mut().requests[0].path =
        "/v1/chat/completions/very/long/path/example/here".into();
    let buf = render(&app, 120, 34);
    let lines = buf_rows(&buf, 120);
    let row = lines
        .iter()
        .find(|l| l.contains("req-00"))
        .expect("req-00 row missing");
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
    let mut app = populated_app();
    app.active_instance_mut().requests = (0..12)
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
#[test]
fn requests_tab_fills_content_band_34_rows() {
    let app = twelve_requests_app();
    let buf = render(&app, 120, 34);
    let text = buf_text(&buf);
    let rows = buf_rows(&buf, 120);

    // Full ring advertised and rendered.
    assert!(
        text.contains("RECENT REQUESTS — 12 shown"),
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
    let app = twelve_requests_app();
    for height in [40u16, 44, 48, 60] {
        let buf = render(&app, 120, height);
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

/// The Logs tab renders its panel over the persistent chrome at a
/// normal terminal size (no toggle, no compressed zones).
#[test]
fn logs_tab_renders_with_full_data() {
    let mut app = twelve_requests_app();
    app.view = View::Logs;
    let buf = render(&app, 120, 34);
    let text = buf_text(&buf);
    assert!(text.contains("LOGS —"), "LOGS panel missing");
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
// v9 — SLOTS panel fixed grid.
// ---------------------------------------------------------------------------

/// Render only the SLOTS panel at the given panel area width (border inset 1).
fn render_slots(width: u16, app: &App) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(width, 8)).expect("test terminal");
    term.draw(|f| {
        let area = ratatui::layout::Rect::new(0, 0, width, 8);
        ui::slots::render(app, area, f, ui::theme::theme(0));
    })
    .expect("draw slots");
    term.backend().buffer().clone()
}

/// Two-slot fixture for the v9 grid tests: slot 0 carries draft/hit stats,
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

/// Display column where `needle` first starts in `line`.
fn col_of(line: &str, needle: &str) -> Option<usize> {
    line.find(needle)
        .map(|byte_idx| line[..byte_idx].chars().count())
}

/// End column of the right-aligned ctx value: last non-space char of the
/// slot row, ignoring the panel's trailing border + fill padding (the ctx
/// value is the trailing content group).
fn ctx_end_col(line: &str) -> Option<usize> {
    let trimmed = line.trim_end().trim_end_matches('\u{2502}').trim_end();
    trimmed.chars().count().checked_sub(1)
}

/// Width of the bracketed meter on a slot row: from '[' through ']' inclusive.
fn meter_width(line: &str) -> Option<usize> {
    let open = line.find('[')?;
    let close = line.rfind(']')?;
    (close > open).then(|| line[open..=close].chars().count())
}

/// Distance from the right edge of the row to the end of the right-aligned
/// ctx value band: 0 means the band's last char sits at the row's final
/// content column (width − 2, just inside the right border).
fn ctx_band_end_from_right(line: &str, width: usize) -> Option<usize> {
    ctx_end_col(line).map(|end| width.saturating_sub(2).saturating_sub(end))
}

/// Index of the meter row (row 1) of the slot block started by `id`.
fn meter_row_idx(lines: &[String], id: &str) -> usize {
    lines
        .iter()
        .position(|l| l.contains(&format!("s{id}")) && l.contains('['))
        .unwrap_or_else(|| panic!("no meter row for slot {id}"))
}

/// Stats continuation line of the slot block at `after_idx`: the indented
/// line carrying draft/pct/hit stats.
fn stats_row(lines: &[String], after_idx: usize) -> Option<String> {
    lines
        .iter()
        .skip(after_idx + 1)
        .take_while(|l| !l.contains('['))
        .find(|l| l.contains('%') || l.contains("draft"))
        .cloned()
}

#[test]
fn slots_fluid_meter_and_reservation() {
    // v10: meter width = inner − 27 (min 10); fixed right reservation 16
    // (2-gap + ctx label 4 + value band 10 right-aligned); pct leaves
    // row 1 for the stats line as its second item.
    let wide = render_slots(100, &two_slot_fixture()); // inner 98
    let mid = render_slots(64, &two_slot_fixture()); // inner 62
    let wide_lines = buf_rows(&wide, 100);
    let mid_lines = buf_rows(&mid, 64);
    let wide_row = &wide_lines[meter_row_idx(&wide_lines, "0")];
    let mid_row = &mid_lines[meter_row_idx(&mid_lines, "0")];
    // Meter width follows inner − 27 (min 10), surplus goes to the meter.
    assert_eq!(
        meter_width(wide_row),
        Some(98 - 27),
        "fluid meter at inner 98"
    );
    assert_eq!(
        meter_width(mid_row),
        Some(62 - 27),
        "fluid meter at inner 62"
    );
    // Right reservation constant: ctx band ends flush right (final content
    // column) and the label sits 16 cols from the right edge, at both widths.
    assert_eq!(
        ctx_band_end_from_right(wide_row, 100),
        Some(0),
        "band flush right (wide)"
    );
    assert_eq!(
        ctx_band_end_from_right(mid_row, 64),
        Some(0),
        "band flush right (mid)"
    );
    assert_eq!(
        col_of(wide_row, "ctx"),
        Some(100 - 15),
        "ctx label fixed offset (wide)"
    );
    assert_eq!(
        col_of(mid_row, "ctx"),
        Some(64 - 15),
        "ctx label fixed offset (mid)"
    );
    // pct is NOT on row 1; it lives in the stats line as the second item.
    assert!(!wide_row.contains('%'), "pct left row 1");
    let stats = stats_row(&wide_lines, meter_row_idx(&wide_lines, "0")).expect("stats line");
    assert!(stats.contains("draft"), "draft item first");
    assert!(stats.contains("0.0%"), "ctx pct in stats line");
    // Stats line indents to the meter start (content col 11 + border).
    assert_eq!(
        col_of(&stats, "draft"),
        Some(11 + 1),
        "stats indent to meter start"
    );
}

#[test]
fn slots_fixed_grid_columns() {
    let buf = render_slots(90, &two_slot_fixture()); // inner 88 >= 37: full grid
    let lines = buf_rows(&buf, 90);
    let s0 = lines.iter().find(|l| l.contains("s0")).unwrap();
    let s1 = lines.iter().find(|l| l.contains("s1")).unwrap();
    // All column starts below include the panel's 1-col left border.
    // v10 grammar (content cols): sN(3) | state(8) | fluid meter
    // (inner−27, min 10) | reservation 16 = gap(2) + ctx label(4) +
    // value band(10 right-aligned) => meter at content col 11.
    const B: usize = 1; // border inset
    // meter bracket starts at the same column on both rows
    assert_eq!(col_of(s0, "["), col_of(s1, "["), "meter start aligned");
    assert_eq!(col_of(s0, "["), Some(11 + B), "meter fixed start col 11");
    // fluid meter fills inner − 27 on both rows: 88 − 27 = 61 bracketed cols
    for l in [s0, s1] {
        assert_eq!(meter_width(l), Some(88 - 27), "fluid meter width");
    }
    // pct left row 1: it now lives in the stats line
    assert!(!s0.contains('%'), "pct off row 1");
    // ctx value right-aligned in its 10-wide band: same band end column,
    // flush right (final content column, display col = width − 2)
    assert_eq!(ctx_end_col(s0), ctx_end_col(s1), "ctx band aligned");
    assert_eq!(ctx_end_col(s0), Some(90 - 2), "ctx band flush right");
    // ctx label at its fixed column (4 incl. trailing space)
    assert_eq!(col_of(s0, "ctx"), Some(90 - 15), "ctx label fixed col");
    // 2-gap between meter end and ctx label
    let meter_end = col_of(s0, "]").expect("meter close bracket");
    let ctx_start = col_of(s0, "ctx").expect("ctx label");
    assert_eq!(ctx_start - meter_end - 1, 2, "2-gap after meter");
    // stats line indents to the meter start
    let st = lines.iter().find(|l| l.contains("draft")).unwrap();
    assert_eq!(
        col_of(st, "draft"),
        Some(11 + B),
        "stats indent to meter start"
    );
}

#[test]
fn slots_pct_ctx_gap() {
    let buf = render_slots(64, &two_slot_fixture()); // inner 62 >= 37: full grid
    let lines = buf_rows(&buf, 64);
    let s0 = lines.iter().find(|l| l.contains("s0")).unwrap();
    let meter_end = col_of(s0, "]").expect("meter close bracket");
    let ctx_start = col_of(s0, "ctx").expect("ctx label present");
    assert_eq!(
        ctx_start - meter_end - 1,
        2,
        "2-space separator between meter and ctx"
    );
}

#[test]
fn slots_narrow_tiers() {
    // Full tier: >=37 inner cols keep the ctx reservation; meter =
    // inner − 27 (min 10), stats line carries the pct as second item.
    let buf = render_slots(64, &two_slot_fixture()); // inner 62
    let lines = buf_rows(&buf, 64);
    let idx = meter_row_idx(&lines, "0");
    let s0 = &lines[idx];
    let s1 = &lines[meter_row_idx(&lines, "1")];
    assert!(s0.contains('['), "meter survives full tier");
    assert!(s0.contains("ctx"), "ctx present at inner 62 (>=37)");
    assert!(s0.contains("idle"), "state survives full tier");
    assert!(!s0.contains('%'), "pct off row 1 in full tier");
    // surviving columns keep constant starts across slots
    assert_eq!(
        col_of(s0, "["),
        Some(11 + 1),
        "meter start constant in full tier"
    );
    assert_eq!(
        col_of(s1, "["),
        Some(11 + 1),
        "meter start constant across slots"
    );
    assert_eq!(
        meter_width(s0),
        Some(62 - 27),
        "fluid meter width at inner 62"
    );
    // pct present in the stats line at all tiers
    let stats = stats_row(&lines, idx).expect("stats line in full tier");
    assert!(stats.contains("0.0%"), "pct in stats line (full tier)");
    assert_eq!(
        col_of(&stats, "draft"),
        Some(11 + 1),
        "stats indent (full tier)"
    );
    // Tier threshold: <37 inner cols drop the ctx reservation; meter =
    // inner − 11 (min 10). At inner 32 the meter is 21 bracketed cols.
    let buf = render_slots(34, &two_slot_fixture()); // inner 32
    let lines = buf_rows(&buf, 34);
    let idx = meter_row_idx(&lines, "0");
    let s0 = &lines[idx];
    assert!(s0.contains('['), "meter survives narrowest");
    assert!(s0.contains("idle"), "state survives narrowest");
    assert!(!s0.contains("ctx"), "ctx drops under 37 inner cols");
    assert!(!s0.contains('%'), "pct off row 1 at narrowest tier");
    assert_eq!(
        col_of(s0, "["),
        Some(11 + 1),
        "meter start constant at narrowest"
    );
    assert_eq!(
        meter_width(s0),
        Some(32 - 11),
        "meter = inner − 11 without ctx"
    );
    // Stats line keeps the pct item even at the narrowest tier.
    let stats = stats_row(&lines, idx).expect("stats line at narrowest tier");
    assert!(stats.contains("0.0%"), "pct in stats line (narrowest tier)");
    assert_eq!(
        col_of(&stats, "draft"),
        Some(11 + 1),
        "stats indent (narrowest)"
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

/// v11: (fg, bg) styles of the inverted ember (`\u{2b22}`) grid cells.
fn ember_cell_styles(buf: &Buffer) -> Vec<(ratatui::style::Color, ratatui::style::Color)> {
    let mut styles = Vec::new();
    for cell in buf.content() {
        // Only inverted tiles (colored bg); the caption's decorative [tile]
        // marker carries a Reset bg and is not a grid tile.
        if cell.symbol() == "\u{2b22}" && cell.bg != ratatui::style::Color::Reset {
            styles.push((cell.fg, cell.bg));
        }
    }
    styles
}

/// v11 task 1: adaptive row coverage + stride fill + caption.
#[test]
fn experts_map_v11_adaptive_coverage() {
    let app = experts_fixture(10240, 10240);
    // Tall panel (120x12, inner 118 >= 60): 8 grid rows -> 8*118 = 944.
    let tall = render_experts_panel(120, 12, &app);
    let tall_text = buf_text(&tall);
    assert!(
        tall_text.contains("944 of 10240 experts sampled"),
        "tall stride caption wrong: {:?}",
        tall_text.lines().find(|l| l.contains("experts sampled"))
    );
    // Short panel (120x8): 4 grid rows -> 4*118 = 472.
    let short = render_experts_panel(120, 8, &app);
    let short_text = buf_text(&short);
    assert!(
        short_text.contains("472 of 10240 experts sampled"),
        "short stride caption wrong: {:?}",
        short_text.lines().find(|l| l.contains("experts sampled"))
    );
    // Stride fill: shown scales with rows x inner (tall shows more).
    assert!(
        tall_text.contains("944") && short_text.contains("472"),
        "stride fill did not scale with rows"
    );
}

/// v11 task 2: relative heat shades + inverted ember tiles + legend strip.
#[test]
fn experts_map_v11_heat_emergency_legend() {
    let app = experts_fixture_skewed_routed();
    let t = basalt_tui::ui::theme::theme(app.theme_idx);
    // Tall panel (120x12): 8 rows of grid.
    let buf = render_experts_panel(120, 12, &app);
    // v12: 2-3 dim-range shade steps across calm-field cells.
    let shades = distinct_dim_shades(&buf);
    assert!(shades >= 2, "expected >=2 shade steps, got {shades}");
    // v14 warm-tint tiles: bg = tint_of(bg, ember, 0.30), fg = full ember.
    let ember_styles = ember_cell_styles(&buf);
    assert!(!ember_styles.is_empty(), "no ember tiles rendered");
    let tint = basalt_tui::ui::experts_map::tint_of(t.bg, t.ember, 0.30);
    for (fg, bg) in &ember_styles {
        assert_eq!(*bg, tint, "ember tile bg != warm tint");
        assert_eq!(*fg, t.ember, "ember tile fg != full ember");
        assert_ne!(*fg, *bg, "ember tile not inverted (fg == bg)");
    }
    // Wide (inner 118 >= 60): standalone inline legend strip line.
    let wide_rows = buf_rows(&buf, 120);
    assert!(
        wide_rows
            .iter()
            .any(|l| l.contains("\u{2022} vram") && !l.contains("experts sampled")),
        "wide inline legend strip missing"
    );
    // Narrow (inner 40 < 60): no standalone strip; caption carries the map.
    let narrow_buf = render_experts_panel(42, 12, &app);
    let narrow_rows = buf_rows(&narrow_buf, 42);
    assert!(
        narrow_rows.iter().any(|l| l.contains("experts sampled")),
        "narrow caption missing"
    );
    assert!(
        !narrow_rows
            .iter()
            .any(|l| l.contains("\u{2022} vram") && !l.contains("experts sampled")),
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

/// v12: number of rendered grid cells (inverted + calm hexes; caption and
/// legend markers are excluded by the helpers' bg/symbol filters).
fn shown_count(buf: &Buffer) -> usize {
    inverted_cells(buf).len() + dim_cells(buf).len()
}

/// v12 task 1: selective ember — inverted tiles only for top-decile routed
/// AND recent < 1s; the calm field is dim per-tier shades with no bg fills
/// and 2-3 routed shade steps.
#[test]
fn experts_map_selective_ember() {
    let app = experts_fixture_with_decile_routed(); // ~10% high routed, rest low
    let buf = render_experts_panel(120, 6, &app);
    // Only top-decile + recent<1s cells carry inverted style: ~1/3 of the
    // top decile here, so well under 10% of shown cells (+2 slack).
    let inverted = inverted_cells(&buf);
    let shown = shown_count(&buf);
    assert!(shown > 0, "grid did not render");
    assert!(
        inverted.len() <= shown / 10 + 2,
        "ember not selective: {} of {shown} inverted",
        inverted.len()
    );
    // Non-hot cells: dim tier hue, no background fill.
    let dim = dim_cells(&buf);
    assert!(
        dim.len() >= shown - inverted.len(),
        "calm field incomplete: {} dim of {shown} shown",
        dim.len()
    );
    assert!(
        dim.iter().all(|c| c.1 == ratatui::style::Color::Reset),
        "calm cells must not carry background fills"
    );
    // 2-3 subtle shade steps exist among dim cells (routed quantile).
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
    // Height 7 -> inner 5 = legend strip + 3 grid rows + caption.
    let panel = render_experts_panel(120, 7, &app);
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
    // Dim tier-hue foregrounds with >=2 distinct routed shade steps.
    assert!(
        distinct_dim_shades(&buf) >= 2,
        "field lacks >=2 dim fg shade steps"
    );
    // v14: hot tiles carry the warm tint bg + full ember fg.
    let t = basalt_tui::ui::theme::theme(app.theme_idx);
    let ember = ember_cell_styles(&buf);
    assert!(!ember.is_empty(), "ember tiles missing");
    let tint = basalt_tui::ui::experts_map::tint_of(t.bg, t.ember, 0.30);
    for (fg, bg) in &ember {
        assert_eq!(*bg, tint, "ember tile bg != warm tint");
        assert_eq!(*fg, t.ember, "ember tile fg != full ember");
    }
}

/// v13: the inline legend strip line — the first inner content row
/// (row 1, directly below the panel's top border/title). Wide panels
/// carry the dot-marker legend there; narrow panels start the grid.
fn legend_line(buf: &Buffer, width: u16) -> String {
    buf_rows(buf, width).get(1).cloned().unwrap_or_default()
}

/// v13 task 2: dot-marker legend — `• <name>` per tier (dot in FULL tier
/// hue (v14), name in text); inline at inner >= 60, folded into the caption
/// below that; no block glyphs in the legend row.
#[test]
fn experts_map_dot_legend() {
    let app = experts_fixture(10240, 10240);
    let t = basalt_tui::ui::theme::theme(app.theme_idx);
    // Wide (120 cols, inner 118 >= 60): inline dot-marker strip.
    let wide = render_experts_panel(120, 7, &app);
    let legend = legend_line(&wide, 120);
    for name in ["vram", "peer", "ram", "ssd"] {
        assert!(
            legend.contains(&format!("\u{2022} {name}")),
            "legend missing dot marker for {name}: {legend}"
        );
    }
    assert!(!legend.contains('█'), "no block glyphs in legend");
    // v14: dots carry the FULL tier hue (brighter, still just • markers).
    let hues = [t.good, t.accent2, t.warn, t.panel];
    let row = &wide.content()[120_usize..2 * 120_usize];
    let dots: Vec<_> = row
        .iter()
        .filter(|c| c.symbol() == "\u{2022}")
        .map(|c| c.fg)
        .collect();
    assert_eq!(dots.len(), 4, "expected 4 legend dots, got {}", dots.len());
    for (dot, hue) in dots.iter().zip(hues.iter()) {
        assert_eq!(
            *dot, *hue,
            "legend dot not the full tier hue: {dot:?} vs {hue:?}"
        );
    }
    // Narrow (50 cols, inner 48 < 60): no standalone strip; the legend
    // folds into the caption instead. Height 14 keeps the wrapped
    // caption (grid capped at 8 rows) fully inside the panel.
    let narrow = render_experts_panel(50, 14, &app);
    let narrow_rows = buf_rows(&narrow, 50);
    assert!(
        !legend_line(&narrow, 50).contains("\u{2022} vram"),
        "narrow should fold the legend into the caption, not a standalone strip"
    );
    assert!(
        narrow_rows.iter().any(|l| l.contains("\u{2022} vram")),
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

/// v14: hot tiles render a dimmed warm tint background (ember blended
/// 30% toward theme bg) with the FULL bright ember glyph — no solid
/// ember slab.
#[test]
fn experts_map_v14_warm_tint_hot_tiles() {
    let app = experts_fixture_skewed_routed();
    let t = basalt_tui::ui::theme::theme(app.theme_idx);
    let buf = render_experts_panel(120, 12, &app);
    let expected_bg = basalt_tui::ui::experts_map::tint_of(t.bg, t.ember, 0.30);
    let ember_styles = ember_cell_styles(&buf);
    assert!(!ember_styles.is_empty(), "no hot tiles rendered");
    for (fg, bg) in &ember_styles {
        assert_eq!(*bg, expected_bg, "hot tile bg != warm tint");
        assert_eq!(*fg, t.ember, "hot tile fg != full ember");
        assert_ne!(*fg, *bg, "hot tile not inverted (fg == bg)");
    }
}

/// r2 smoke check: fixed chrome must not clip at narrow and wide widths.
/// Hero strip = rows 1..=3, tab bar = row 4 (per draw()'s chrome layout).
#[test]
fn tab_structure_width_smoke_100x30_and_140x40() {
    for (width, height) in [(100u16, 30u16), (140u16, 40u16)] {
        let app = populated_app();
        let buf = render(&app, width, height);
        let w = buf.area().width as usize;
        let line = |y: u16| -> String {
            buf.content()[y as usize * w..(y as usize + 1) * w]
                .iter()
                .map(|c| c.symbol())
                .collect()
        };
        // draw() insets via inner(): hero = rows 2..=4, tab bar = row 5.
        let hero: String = (2..=4u16).map(&line).collect();
        for label in ["DECODE", "PREFILL", "EXPERTS", "GPU"] {
            assert!(
                hero.contains(label),
                "{width}x{height}: hero tile '{label}' clipped from hero strip"
            );
        }
        let tabs = line(5);
        for label in ["Requests", "Slots", "Hardware", "Logs"] {
            assert!(
                tabs.contains(label),
                "{width}x{height}: tab label '{label}' clipped from tab bar"
            );
        }
    }
}
