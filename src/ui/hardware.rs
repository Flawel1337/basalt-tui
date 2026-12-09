//! HARDWARE tab (r3): full-width GPU detail panel (flexes), CPU +
//! Memory panels side by side, experts mosaic below (drawn by the
//! content band in `ui::mod`).
//!
//! GPU panel: one row per metric — fixed-width label (6) | discrete
//! cube meter (filled `\u{25b0}` vs unfilled `\u{25b1}`, 14 wide) |
//! inline ramp sparkline (10 wide, wide mode only) | colour-coded
//! values in a FIXED value column (start col 34 wide / 24 narrow,
//! spark dropped narrow). History lives inline next to each gauge —
//! no separate history section, no blank-row spacing. A conditional
//! PCIe row closes the panel (trim first when tight). The side
//! panels reuse the meter grammar at panel scale.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::format;
use crate::state::{App, GpuInfo, Rings};
use crate::ui::theme::Theme;
use crate::ui::widgets;

/// v7: label column width (`{label:<6}`).
const LABEL_W: usize = 6;
/// v7: cube meter width — constant so the value column never shifts.
const METER_W: usize = 14;
/// v7: inline sparkline width (wide mode only).
const SPARK_W: usize = 10;
/// v7: fixed value-column start col, wide mode (inner >= 100 cols).
const VALUE_COL_WIDE: usize = 34;
/// v7: fixed value-column start col, narrow mode (spark dropped).
const VALUE_COL_NARROW: usize = 24;
/// v7: panel inner width at/above which the inline sparkline renders
/// (wide mode); below it the spark drops and the value column moves to
/// col 24 (direction-A fallback).
const WIDE_INNER: u16 = 100;

/// v7 merged rows are height-agnostic (no inter-row blanks to collapse):
/// `term_height` is accepted for dashboard call compatibility but the
/// trim order keys off the panel's own inner height — PCIe detail first,
/// then gauge rows from the bottom.
pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme, _term_height: u16) {
    // r3: full-width GPU detail panel (the CPU/Memory side panels and
    // the experts mosaic are composed by the content band in ui::mod).
    f.render_widget(
        widgets::panel("GPU", Style::new().fg(t.panel), Style::new().fg(t.accent2)),
        area,
    );
    let inner = crate::ui::inner(area);
    let inst = app.active_instance();
    let mut lines: Vec<Line> = Vec::new();
    if inst.gpus.is_empty() && inst.cpu_util.is_none() && inst.ram_total.is_none() {
        lines.push(Line::from(Span::styled(
            "Hardware data pending...",
            Style::new().fg(t.dim),
        )));
        f.render_widget(Paragraph::new(lines), inner);
        return;
    }
    // v7: wide mode adds the inline sparkline and moves the value column
    // to col 34; narrow drops the spark and keeps the value column at
    // col 24.
    let wide = inner.width >= WIDE_INNER;

    // v7 merged rows: one row per metric family, history inline next to
    // the gauge. Rows stack directly — no blank-line or group spacing.
    // r3: the GPU panel carries the GPU rows only; CPU/Memory live in
    // the side panels (render_side_panels).
    let mut rows: Vec<Line> = Vec::new();
    for g in inst.gpus.iter().take(4) {
        rows.extend(gpu_rows(g, &app.rings, t, wide));
    }
    // Conditional PCIe text rows at the panel bottom (trim first when
    // the panel is too short).
    let mut detail: Vec<Line> = Vec::new();
    for g in inst.gpus.iter().take(4) {
        detail.extend(pcie_detail_rows(g, t));
    }

    // v7 trim order: PCIe detail rows first, then gauge rows from the
    // bottom (GPU0 keeps priority); no blanks to preserve.
    let avail = inner.height as usize;
    let total = rows.len() + detail.len();
    if total > avail {
        let overflow = total - avail;
        let detail_cut = overflow.min(detail.len());
        let gauge_cut = (overflow - detail_cut).min(rows.len());
        detail.truncate(detail.len() - detail_cut);
        rows.truncate(rows.len() - gauge_cut);
    }
    lines.extend(rows);
    lines.extend(detail);
    f.render_widget(Paragraph::new(lines), inner);
}

/// Per-GPU merged rows: GPU row (util meter + percent/temp/power
/// values) and VRAM row (memory meter + GiB pair), each with an inline
/// sparkline over the ring buffer.
fn gpu_rows(g: &GpuInfo, rings: &Rings, t: &Theme, wide: bool) -> Vec<Line<'static>> {
    // A GPU with no data at all gets no rows (nothing to show).
    let has_data = g.util.is_some()
        || g.temp.is_some()
        || g.power.is_some()
        || g.mem_used.is_some()
        || g.mem_total.is_some();
    if !has_data {
        return Vec::new();
    }
    let mut rows = Vec::new();
    let label = format!("GPU{}", g.index);
    let mut values = Vec::new();
    if let Some(u) = g.util {
        values.push((format::percent(u), t.accent));
    }
    values.push((format::temp(g.temp), t.temp));
    values.push((format::power(g.power, g.power_limit), t.power));
    rows.push(hardware_row(
        &label,
        g.util.unwrap_or(0.0) / 100.0,
        Some(&rings.gpu_util.values()),
        values,
        t,
        wide,
    ));
    if let (Some(u), Some(tt)) = (g.mem_used, g.mem_total)
        && tt > 0.0
    {
        rows.push(hardware_row(
            "VRAM",
            u / tt,
            Some(&rings.vram_util.values()),
            vec![(format::mem(Some(u), Some(tt)), t.mem)],
            t,
            wide,
        ));
    }
    rows
}

/// v7 merged row grammar:
///
/// - `LABEL(6)` + cube meter (14, `\u{25b0}`/`\u{25b1}`)
/// - inline sparkline (10, wide mode only, scaled to the recent-window
///   max — no max label)
/// - values at the FIXED value column (col 34 wide / col 24 narrow)
///
/// Meter and spark widths are constant so the value column never shifts;
/// colour-coded values keep the v4 palette.
fn hardware_row(
    label: &str,
    frac: f64,
    spark: Option<&[f64]>,
    values: Vec<(String, Color)>,
    t: &Theme,
    wide: bool,
) -> Line<'static> {
    let spark_wide = wide && spark.is_some();
    let mut spans = vec![
        Span::styled(format!("{label:<6}"), Style::new().fg(t.fg)),
        Span::styled(
            widgets::segment_meter(frac, METER_W),
            Style::new().fg(t.accent),
        ),
    ];
    if spark_wide && let Some(sp) = spark {
        // Inline sparkline: ramp chars over the ring buffer, scaled
        // to the recent-window max; no `max NNN` label — the value
        // column already carries the current value.
        let ramp = widgets::history_graph(sp, SPARK_W).0;
        spans.push(Span::styled(format!(" {ramp}"), Style::new().fg(t.spark)));
    }
    // Pad to the fixed value-column start so values never shift.
    let used = LABEL_W + METER_W + if spark_wide { 1 + SPARK_W } else { 0 };
    let target = if wide {
        VALUE_COL_WIDE
    } else {
        VALUE_COL_NARROW
    };
    if used < target {
        spans.push(Span::raw(" ".repeat(target - used)));
    }
    // Values: first at the fixed column, the rest 2-space separated.
    for (i, (text, color)) in values.into_iter().enumerate() {
        let text = if i == 0 { text } else { format!("  {text}") };
        spans.push(Span::styled(text, Style::new().fg(color)));
    }
    Line::from(spans)
}

/// Per-GPU PCIe detail rows (bottom of the panel): rx/tx text row, plus a
/// throttle row only when throttling is reported.
fn pcie_detail_rows(g: &GpuInfo, t: &Theme) -> Vec<Line<'static>> {
    // No PCIe row when the GPU reports neither traffic nor throttle.
    if g.pcie_rx_mb.is_none() && g.pcie_tx_mb.is_none() && g.throttle.is_empty() {
        return Vec::new();
    }
    let rx = g
        .pcie_rx_mb
        .map(|x| format!("{x:.0} MB/s"))
        .unwrap_or_else(|| "\u{2014}".into());
    let tx = g
        .pcie_tx_mb
        .map(|x| format!("{x:.0} MB/s"))
        .unwrap_or_else(|| "\u{2014}".into());
    let mut rows = vec![Line::from(Span::styled(
        format!(" PCIe   rx {rx} \u{00b7} tx {tx}"),
        Style::new().fg(t.dim),
    ))];
    if !g.throttle.is_empty() {
        rows.push(Line::from(Span::styled(
            format!("        throttle: {}", g.throttle),
            Style::new().fg(t.bad),
        )));
    }
    rows
}

/// r3 middle band: CPU + Memory panels side by side (1-col gutter).
/// Each panel: label + value row, full-width cube meter, detail row.
pub fn render_side_panels(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let split = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(1), // gutter
        Constraint::Min(0),
    ])
    .split(area);
    let inst = app.active_instance();
    render_side_panel(
        split[0],
        f,
        t,
        SidePanel {
            title: "CPU",
            meter_label: "utilization",
            frac: inst.cpu_util.map(|c| c / 100.0),
            value: inst
                .cpu_util
                .map(format::percent)
                .unwrap_or_else(|| "\u{2014}".into()),
            color: t.accent,
            detail: "host cores",
        },
    );
    let mem_frac = match (inst.ram_used, inst.ram_total) {
        (Some(u), Some(tt)) if tt > 0.0 => Some(u / tt),
        _ => None,
    };
    render_side_panel(
        split[2],
        f,
        t,
        SidePanel {
            title: "Memory",
            meter_label: "used",
            frac: mem_frac,
            value: format::mem(inst.ram_used, inst.ram_total),
            color: t.mem,
            detail: "host RAM",
        },
    );
}

/// r3 side-panel spec: title, meter label, fill fraction, value, value
/// colour, and the dim detail row.
struct SidePanel<'a> {
    title: &'a str,
    meter_label: &'a str,
    frac: Option<f64>,
    value: String,
    color: Color,
    detail: &'a str,
}

/// One side panel (CPU or Memory): label + right-aligned value, cube
/// meter, dim detail row.
fn render_side_panel(area: Rect, f: &mut Frame, t: &Theme, spec: SidePanel) {
    f.render_widget(
        widgets::panel(
            spec.title,
            Style::new().fg(t.panel),
            Style::new().fg(t.accent2),
        ),
        area,
    );
    let inner = crate::ui::inner(area);
    let label_text = format!(" {}", spec.meter_label);
    let pad = (inner.width as usize).saturating_sub(label_text.chars().count());
    let lines = vec![
        Line::from(vec![
            Span::styled(label_text, Style::new().fg(t.dim)),
            Span::styled(format!("{:>pad$}", spec.value), Style::new().fg(spec.color)),
        ]),
        Line::from(Span::styled(
            format!(
                " {}",
                widgets::segment_meter(
                    spec.frac.unwrap_or(0.0),
                    inner.width.saturating_sub(2) as usize
                )
            ),
            Style::new().fg(spec.color),
        )),
        Line::from(Span::styled(
            format!(" {}", spec.detail),
            Style::new().fg(t.dim),
        )),
    ];
    f.render_widget(Paragraph::new(lines), inner);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Instance;
    use crate::ui::{hardware, theme};
    use ratatui::{Terminal, backend::TestBackend};

    fn sample_app() -> App {
        let mut app = App::new(vec![Instance::new("t", "http://x")]);
        let gib = 1024f64.powi(3);
        app.apply_metrics(
            0,
            &serde_json::json!({
                "hardware": {
                    "cpu": 1.0,
                    "ram_used": 34.4 * gib,
                    "ram_total": 62.7 * gib,
                    "gpus": [{
                        "index": 0, "util": 2, "temp": 44, "power": 35.0,
                        "power_limit": 360.0,
                        "mem_used": 14.8 * gib,
                        "mem_total": 15.9 * gib,
                        "pcie_rx_mb": 14.0, "pcie_tx_mb": 7.0, "throttle": ""
                    }]
                }
            }),
        );
        app
    }

    /// Render the hardware panel into a TestBackend and return (text,
    /// per-cell fg colours) for assertions.
    fn render_panel(app: &App, width: u16, height: u16) -> (String, Vec<Vec<Color>>) {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|f| {
                let area = ratatui::layout::Rect::new(0, 0, width, height);
                hardware::render(app, area, f, theme::theme(0), height);
            })
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let text: String = buf
            .content()
            .chunks(width as usize)
            .map(|row| row.iter().map(|c| c.symbol()).collect::<String>())
            .collect::<Vec<String>>()
            .join("\n");
        let colors: Vec<Vec<Color>> = buf
            .content()
            .chunks(width as usize)
            .map(|row| row.iter().map(|c| c.fg).collect())
            .collect();
        (text, colors)
    }

    /// Render the CPU/Memory side band into a TestBackend.
    fn render_side(app: &App, width: u16, height: u16) -> (String, Vec<Vec<Color>>) {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|f| {
                let area = ratatui::layout::Rect::new(0, 0, width, height);
                hardware::render_side_panels(app, area, f, theme::theme(0));
            })
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let text: String = buf
            .content()
            .chunks(width as usize)
            .map(|row| row.iter().map(|c| c.symbol()).collect::<String>())
            .collect::<Vec<String>>()
            .join("\n");
        let colors: Vec<Vec<Color>> = buf
            .content()
            .chunks(width as usize)
            .map(|row| row.iter().map(|c| c.fg).collect())
            .collect();
        (text, colors)
    }

    #[test]
    fn hardware_merged_rows_cube_meters_tight_values() {
        let app = sample_app();
        let (text, _) = render_panel(&app, 80, 14);
        // r3: the GPU panel carries the per-GPU rows; CPU/Memory live in
        // the side panels (render_side_panels).
        assert!(text.contains("GPU0"), "missing GPU row label: {text:?}");
        assert!(text.contains("VRAM"), "missing VRAM row label: {text:?}");
        // Discrete cube meters (filled vs unfilled squares).
        assert!(text.contains('\u{25b0}'), "missing filled cubes: {text:?}");
        assert!(
            text.contains('\u{25b1}'),
            "missing unfilled cubes: {text:?}"
        );
        // v7 tight unit formatting: percent / temp / power / memory.
        assert!(text.contains("2%"), "missing util percent: {text:?}");
        assert!(text.contains("44\u{b0}C"), "missing tight temp: {text:?}");
        assert!(text.contains("35 / 360W"), "missing tight power: {text:?}");
        assert!(
            text.contains("14.8 / 15.9GiB"),
            "missing VRAM pair: {text:?}"
        );
        // No spaced-unit leftovers.
        assert!(!text.contains(" \u{b0}C"), "spaced temp leaked: {text:?}");
        assert!(!text.contains(" W\u{a0}"), "spaced power leaked: {text:?}");
        // The side panels render CPU + Memory with their values.
        let (side, _) = render_side(&app, 120, 5);
        assert!(side.contains("CPU"), "missing CPU panel: {side:?}");
        assert!(side.contains("Memory"), "missing Memory panel: {side:?}");
        assert!(
            side.contains("34.4 / 62.7GiB"),
            "missing RAM pair in Memory panel: {side:?}"
        );
        assert!(side.contains("1%"), "missing CPU util value: {side:?}");
    }

    #[test]
    fn hardware_v7_no_history_section_no_blank_spacing() {
        let app = sample_app();
        let (text, _) = render_panel(&app, 80, 20);
        // v7: history lives inline next to each gauge — the separate
        // Title-case history section and its `max NNN` labels are gone.
        assert!(
            !text.contains("GPU util"),
            "history section leaked: {text:?}"
        );
        assert!(!text.contains("max "), "max label leaked: {text:?}");
        let lines: Vec<&str> = text.lines().collect();
        let is_blank = |l: &str| l.trim().trim_matches('\u{2502}').trim().is_empty();
        // Gauge rows stack directly — no blank-row spacing between them.
        let at = |needle: &str| lines.iter().position(|l| l.contains(needle)).expect(needle);
        assert!(
            !is_blank(lines[at("GPU0") + 1]),
            "blank spacing leaked: {text:?}"
        );
        assert!(
            lines[at("GPU0") + 1].contains("VRAM"),
            "VRAM row missing: {text:?}"
        );
        assert!(
            !is_blank(lines[at("VRAM") + 1]),
            "blank spacing leaked: {text:?}"
        );
    }

    #[test]
    fn hardware_fixed_value_column_both_width_modes() {
        // v7: the value group starts at a FIXED column on every row —
        // col 34 in wide mode (>= 100 inner cols), col 24 in narrow
        // (spark dropped); values never overflow the panel.
        for (width, expect_col) in [(120u16, 34usize), (140, 34), (90, 24), (80, 24)] {
            let app = sample_app();
            let (text, _) = render_panel(&app, width, 20);
            let inner_w = width - 2;
            let wide = inner_w >= 100;
            for line in text.lines() {
                assert!(
                    line.chars().count() <= width as usize,
                    "row overflow at {width} cols: {line:?}"
                );
            }
            // Every gauge row carries its values at the fixed column.
            for label in ["GPU0", "VRAM"] {
                if let Some(line) = text.lines().find(|l| l.contains(label)) {
                    let cols: Vec<char> = line.chars().collect();
                    let off = usize::from(cols.first() == Some(&'\u{2502}'));
                    // First value char = first non-space after the cube
                    // meter and (wide only) the inline sparkline.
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
                    let last_gauge = cols.iter().rposition(|c| is_gauge(*c)).expect("meter");
                    let value_at = cols[last_gauge + 1..]
                        .iter()
                        .position(|c| !c.is_whitespace())
                        .map_or(0, |p| last_gauge + 1 + p - off);
                    assert_eq!(
                        value_at, expect_col,
                        "{label} value column wrong at {width} cols: {line:?}"
                    );
                }
            }
            // Sparkline presence per mode: wide renders inline ramps,
            // narrow drops them.
            let has_ramp =
                text.contains('\u{2581}') || text.contains('\u{2584}') || text.contains('\u{2588}');
            assert_eq!(
                has_ramp, wide,
                "spark mode mismatch at {width} cols: {text:?}"
            );
            // Worst-case value strings render fully at every width.
            assert!(text.contains("2%"), "percent value lost at {width} cols");
            assert!(
                text.contains("44\u{b0}C"),
                "temp value lost at {width} cols"
            );
            assert!(
                text.contains("35 / 360W"),
                "power value lost at {width} cols"
            );
        }
    }

    #[test]
    fn hardware_tight_height_trims_detail_then_gauges() {
        // v7: no blanks to collapse — short panels trim PCIe detail
        // first, then gauge rows from the bottom (GPU0 priority).
        let app = sample_app();
        // Height 8 -> inner 6: GPU0 + VRAM + 2 PCIe rows fit.
        let (text, _) = render_panel(&app, 80, 8);
        assert!(text.contains("GPU0"), "tight: GPU row lost: {text:?}");
        assert!(text.contains("VRAM"), "tight: VRAM row lost: {text:?}");
        // Height 5 -> inner 3: only the first gauges survive, no panic.
        let (text2, _) = render_panel(&app, 80, 5);
        assert!(
            text2.contains("GPU0"),
            "very tight: GPU row lost: {text2:?}"
        );
        // Extreme: height 2 -> inner 0 renders without panicking.
        let (text3, _) = render_panel(&app, 80, 2);
        assert!(!text3.is_empty(), "extreme tight produced nothing");
    }

    #[test]
    fn hardware_value_colours_per_kind() {
        let t = theme::theme(0);
        let app = sample_app();
        let (_, colors) = render_panel(&app, 80, 14);
        // Find the GPU gauge row and check value spans carry the kind colours.
        let row = colors
            .iter()
            .find(|row| row.contains(&t.fg) && row.contains(&t.temp))
            .expect("GPU row with temp colour");
        assert!(row.contains(&t.accent), "percent value not accent-coloured");
        assert!(row.contains(&t.power), "power value not cyan");
        // A memory row carries the violet mem colour.
        let mem_row = colors
            .iter()
            .find(|row| row.contains(&t.mem))
            .expect("row with mem colour");
        assert!(!mem_row.is_empty());
    }

    #[test]
    fn hardware_pcie_row_conditional_at_bottom() {
        let app = sample_app();
        let (text, _) = render_panel(&app, 80, 14);
        assert!(text.contains("PCIe"), "missing PCIe row: {text:?}");
        assert!(text.contains("rx 14 MB/s"), "missing PCIe rx: {text:?}");
        assert!(text.contains("tx 7 MB/s"), "missing PCIe tx: {text:?}");
        // Conditional: a GPU without traffic/throttle reports no PCIe row.
        let mut app2 = App::new(vec![Instance::new("t", "http://x")]);
        app2.apply_metrics(
            0,
            &serde_json::json!({
                "hardware": {
                    "cpu": 1.0,
                    "gpus": [{ "index": 0, "util": 5 }]
                }
            }),
        );
        let (text2, _) = render_panel(&app2, 80, 14);
        assert!(
            !text2.contains("PCIe"),
            "PCIe row shown without data: {text2:?}"
        );
    }

    #[test]
    fn hardware_pending_when_no_data() {
        let app = App::new(vec![Instance::new("t", "http://x")]);
        let (text, _) = render_panel(&app, 80, 10);
        assert!(text.contains("Hardware data pending..."), "{text:?}");
    }
}
