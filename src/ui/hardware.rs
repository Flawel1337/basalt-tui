//! HARDWARE panel (v2 row 2, right): btop-style hardware rows (v5).
//!
//! One row per metric: fixed-width label | discrete cube meter (filled
//! `\u{25b0}` vs unfilled `\u{25b1}`, btop-like squares with built-in gaps) |
//! colour-coded values inside a reserved value column sized to the row
//! kind's worst-case value strings, so values never overflow or collide
//! with the meter. Blank lines give the rows breathing room; at tight
//! (<32-row) terminals the inter-row blanks collapse to group separators
//! only. A Title-case-labelled history section (right-aligned `max NNN`
//! scale column) and a PCIe text row close the panel.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::format;
use crate::state::{App, GpuInfo};
use crate::ui::theme::Theme;
use crate::ui::widgets;

/// v5: maximum meter width so cube segments stay discrete/readable
/// (btop-style); narrower panels shrink it, never grow past this.
const METER_MAX: usize = 20;
/// v5: label column is ` {label:<6} ` = 8 display columns.
const LABEL_W: usize = 8;
/// v5: reserved value-column widths per row kind — worst-case value
/// strings with their 2-space separators included, so values can never
/// overflow or collide with the meter at any panel width: GPU
/// `100%  100 °C  999 / 999 W`, memory `9999.9 / 9999.9 TiB`, CPU `100%`.
const GPU_VALUES_W: usize = 27;
const MEM_VALUES_W: usize = 21;
const PCT_VALUES_W: usize = 6;
/// v5: terminal height (rows) below which inter-row blanks collapse to
/// group separators only.
const TIGHT_ROWS: u16 = 32;

/// `term_height` is the terminal's row count: the spec keys the tight
/// collapse (<32-row terminals) to the terminal, not the panel rect (the
/// dashboard only ever gives this panel ~Min(16) rows).
pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme, term_height: u16) {
    f.render_widget(
        widgets::panel(
            "HARDWARE",
            Style::new().fg(t.panel),
            Style::new().fg(t.accent2),
        ),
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
    // v5: reserve the value column up front (longest value string per row
    // kind); the meter gets inner width minus label minus reserved values,
    // so values can never overflow or collide at 90/120/140 cols.
    let has_gpu = !inst.gpus.is_empty();
    let mut reserved = if has_gpu { GPU_VALUES_W } else { 0 };
    if inst.cpu_util.is_some() {
        reserved = reserved.max(PCT_VALUES_W);
    }
    if has_gpu || inst.ram_total.is_some() {
        reserved = reserved.max(MEM_VALUES_W);
    }
    let meter_w = (inner.width as usize)
        .saturating_sub(LABEL_W + reserved)
        .clamp(4, METER_MAX);

    // v5 groups: one block per device/metric family — GPU+VRAM, CPU, RAM,
    // history. Tall terminals separate every row with a blank line; tight
    // terminals keep only the group separators.
    let mut gauge_groups: Vec<Vec<Line<'static>>> = Vec::new();
    for g in inst.gpus.iter().take(4) {
        let rows = gpu_gauge_rows(g, meter_w, t);
        if !rows.is_empty() {
            gauge_groups.push(rows);
        }
    }
    if let Some(c) = inst.cpu_util {
        gauge_groups.push(vec![gauge_row(
            "CPU",
            c / 100.0,
            meter_w,
            vec![(format::percent(c), t.accent)],
            t,
        )]);
    }
    if let (Some(u), Some(tt)) = (inst.ram_used, inst.ram_total) {
        if tt > 0.0 {
            gauge_groups.push(vec![gauge_row(
                "RAM",
                u / tt,
                meter_w,
                vec![(format::mem(Some(u), Some(tt)), t.mem)],
                t,
            )]);
        }
    }
    // v5: Title-case history labels matching the gauge label style; the
    // history block trims before the gauges when tight.
    let mut history_rows: Vec<Line<'static>> = Vec::new();
    if !app.rings.gpu_util.is_empty() {
        history_rows.push(history_row(
            "GPU util",
            &app.rings.gpu_util.values(),
            inner.width as usize,
            t,
        ));
    }
    if inst.cpu_util.is_some() {
        history_rows.push(history_row(
            "CPU",
            &app.rings.cpu_util.values(),
            inner.width as usize,
            t,
        ));
    }
    if inst.ram_total.is_some() {
        history_rows.push(history_row(
            "RAM",
            &app.rings.ram_util.values(),
            inner.width as usize,
            t,
        ));
    }
    // PCIe rx/tx text rows at the panel bottom (trim first when tight).
    let mut detail: Vec<Line> = Vec::new();
    for g in inst.gpus.iter().take(4) {
        detail.extend(pcie_detail_rows(g, t));
    }

    // v5 breathing room: at full height every row gets blank-line spacing
    // (between gauge rows and between history rows); below 32 rows the
    // inter-row blanks collapse to group separators only. Trim order when
    // tight: PCIe detail first, then history rows, then whole groups.
    let tight = term_height < TIGHT_ROWS;
    let avail = inner.height as usize;
    let fits = |ng: usize, nh: usize, nd: usize| -> bool {
        let rows: usize = gauge_groups
            .iter()
            .take(ng)
            .map(|g| g.len())
            .sum::<usize>()
            + nh;
        let n_groups = ng + usize::from(nh > 0);
        let blanks = if tight {
            n_groups.saturating_sub(1)
        } else {
            gauge_groups
                .iter()
                .take(ng)
                .map(|g| g.len().saturating_sub(1))
                .sum::<usize>()
                + nh.saturating_sub(1)
                + n_groups.saturating_sub(1)
        };
        rows + blanks + nd <= avail
    };
    let mut keep_detail = detail.len();
    while keep_detail > 0 && !fits(gauge_groups.len(), history_rows.len(), keep_detail) {
        keep_detail -= 1;
    }
    let mut keep_history = history_rows.len();
    while keep_history > 0 && !fits(gauge_groups.len(), keep_history, keep_detail) {
        keep_history -= 1;
    }
    let mut keep_gauges = gauge_groups.len();
    while keep_gauges > 0 && !fits(keep_gauges, keep_history, keep_detail) {
        keep_gauges -= 1;
    }

    lines.extend(gauge_groups.iter().take(keep_gauges).enumerate().flat_map(
        |(gi, group)| {
            let mut rows: Vec<Line> = Vec::new();
            if gi > 0 {
                rows.push(Line::from("")); // group separator.
            }
            for (ri, row) in group.iter().enumerate() {
                if ri > 0 && !tight {
                    rows.push(Line::from("")); // breathing room between rows.
                }
                rows.push(row.clone());
            }
            rows
        },
    ));
    if keep_history > 0 {
        if keep_gauges > 0 {
            lines.push(Line::from("")); // group separator: gauges vs history.
        }
        for (hi, row) in history_rows.iter().take(keep_history).enumerate() {
            if hi > 0 && !tight {
                lines.push(Line::from("")); // breathing room between history rows.
            }
            lines.push(row.clone());
        }
    }
    lines.extend(detail.iter().take(keep_detail).cloned());
    f.render_widget(Paragraph::new(lines), inner);
}

/// Per-GPU gauge rows (btop-style): one GPU row (util meter + percent/temp/
/// power values) and one VRAM row (memory meter + GiB pair).
fn gpu_gauge_rows(g: &GpuInfo, meter_w: usize, t: &Theme) -> Vec<Line<'static>> {
    // v4: a GPU with no data at all gets no rows (nothing to show).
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
    rows.push(gauge_row(
        &label,
        g.util.unwrap_or(0.0) / 100.0,
        meter_w,
        values,
        t,
    ));
    if let (Some(u), Some(tt)) = (g.mem_used, g.mem_total) {
        if tt > 0.0 {
            rows.push(gauge_row(
                "VRAM",
                u / tt,
                meter_w,
                vec![(format::mem(Some(u), Some(tt)), t.mem)],
                t,
            ));
        }
    }
    rows
}

/// One btop-style gauge row: ` LABEL ` + discrete cube meter (filled vs
/// unfilled spans) + colour-coded values, each value its own styled span.
fn gauge_row(
    label: &str,
    frac: f64,
    meter_w: usize,
    values: Vec<(String, Color)>,
    t: &Theme,
) -> Line<'static> {
    let mut spans = vec![
        Span::styled(format!(" {label:<6} "), Style::new().fg(t.fg)),
        Span::styled(
            widgets::segment_meter(frac, meter_w),
            Style::new().fg(t.accent),
        ),
    ];
    for (text, color) in values {
        spans.push(Span::styled(format!("  {text}"), Style::new().fg(color)));
    }
    Line::from(spans)
}

/// One labelled history-graph row: ` LABEL ` + ramp graph + the `max NNN`
/// scale right-aligned in its own reserved column (handled inside
/// `history_graph_line`).
fn history_row(label: &str, values: &[f64], width: usize, t: &Theme) -> Line<'static> {
    // v5: label column ` {label:<8} ` (10 cols) + graph + reserved
    // right-aligned max-label column; the graph never collides with the
    // scale label.
    let label_w = 10usize;
    let mut line = widgets::history_graph_line(
        values,
        width.saturating_sub(label_w),
        Style::new().fg(t.spark),
        Style::new().fg(t.dim),
    );
    let mut spans = vec![Span::styled(
        format!(" {label:<8} "),
        Style::new().fg(t.fg),
    )];
    spans.append(&mut line.spans);
    Line::from(spans)
}

/// Per-GPU PCIe detail rows (bottom of the panel): rx/tx text row, plus a
/// throttle row only when throttling is reported.
fn pcie_detail_rows(g: &GpuInfo, t: &Theme) -> Vec<Line<'static>> {
    // v4: no PCIe row when the GPU reports neither traffic nor throttle.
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
                hardware::render(app, area, f, &theme::theme(0), height);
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
    fn hardware_rows_have_cube_meters_and_coded_values() {
        let app = sample_app();
        let (text, _) = render_panel(&app, 80, 14);
        // Row structure: label | cube meter | values.
        assert!(text.contains(" GPU0 "), "missing GPU row label: {text:?}");
        assert!(text.contains(" VRAM "), "missing VRAM row label: {text:?}");
        assert!(text.contains(" CPU  "), "missing CPU row label: {text:?}");
        assert!(text.contains(" RAM  "), "missing RAM row label: {text:?}");
        // v5 discrete cube meters (filled vs unfilled squares).
        assert!(text.contains('\u{25b0}'), "missing filled cubes: {text:?}");
        assert!(text.contains('\u{25b1}'), "missing unfilled cubes: {text:?}");
        // Non-zero usage always shows at least one filled cube (2% util).
        assert!(
            text.lines()
                .find(|l| l.contains("GPU0"))
                .expect("GPU row")
                .contains('\u{25b0}'),
            "GPU row has no filled cube: {text:?}"
        );
        // v4 unit formatting: percent / temp / power / memory.
        assert!(text.contains("2%"), "missing util percent: {text:?}");
        assert!(text.contains("44 \u{b0}C"), "missing temp formatting: {text:?}");
        assert!(text.contains("35 / 360 W"), "missing power formatting: {text:?}");
        assert!(text.contains("14.8 / 15.9 GiB"), "missing VRAM pair: {text:?}");
        assert!(text.contains("34.4 / 62.7 GiB"), "missing RAM pair: {text:?}");
    }

    #[test]
    fn hardware_history_section_title_case_labelled_and_separated() {
        let app = sample_app();
        let (text, _) = render_panel(&app, 80, 14);
        // v5 Title-case history labels matching the gauge label style.
        assert!(text.contains(" GPU util "), "missing GPU util history row: {text:?}");
        assert!(text.contains(" CPU      "), "missing CPU history row: {text:?}");
        assert!(text.contains(" RAM      "), "missing RAM history row: {text:?}");
        // History rows carry the right-aligned max scale labels.
        assert!(text.contains("max "), "missing max scale label: {text:?}");
        // Blank line between gauge group and history group.
        let gauge_line = text
            .lines()
            .position(|l| l.contains("VRAM"))
            .expect("VRAM row");
        let history_line = text
            .lines()
            .position(|l| l.contains("GPU util"))
            .expect("history row");
        assert!(history_line > gauge_line + 1, "no breathing room: {text:?}");
    }

    #[test]
    fn hardware_reserved_value_columns_no_overflow() {
        // v5: values sit in a reserved column — no overflow or collision
        // with the meter at 90/120/140 cols; every panel row stays within
        // the panel width.
        for width in [90u16, 120, 140] {
            let app = sample_app();
            let (text, _) = render_panel(&app, width, 20);
            for line in text.lines() {
                assert!(
                    line.chars().count() <= width as usize,
                    "row overflow at {width} cols: {line:?}"
                );
            }
            // The worst-case GPU value strings render fully.
            assert!(text.contains("2%"), "percent value lost at {width} cols");
            assert!(text.contains("44 \u{b0}C"), "temp value lost at {width} cols");
            assert!(text.contains("35 / 360 W"), "power value lost at {width} cols");
            assert!(
                text.contains("14.8 / 15.9 GiB"),
                "VRAM value lost at {width} cols"
            );
            assert!(
                text.contains("34.4 / 62.7 GiB"),
                "RAM value lost at {width} cols"
            );
            // Cube meters present at every width.
            assert!(text.contains('\u{25b0}'), "no cube meter at {width} cols");
        }
    }

    #[test]
    fn hardware_blank_line_spacing_between_rows() {
        // v5: blank lines between gauge rows (GPU0/VRAM/CPU/RAM) and
        // between history rows at full height (panel height 36 -> inner 34
        // fits 4 gauges + 3 history + 6 row blanks + 3 group separators
        // + PCIe). Below 32 rows the tight-collapse test applies instead.
        let app = sample_app();
        let (text, _) = render_panel(&app, 80, 36);
        let lines: Vec<&str> = text.lines().collect();
        let at = |needle: &str| lines.iter().position(|l| l.contains(needle)).expect(needle);
        // A blank row inside the panel still carries the side borders.
        let is_blank = |l: &str| l.trim().trim_matches('\u{2502}').trim().is_empty();
        // Gauge rows separated by exactly one blank line.
        assert!(is_blank(lines[at("GPU0") + 1]), "GPU0/VRAM not separated: {text:?}");
        assert!(is_blank(lines[at("VRAM") + 1]), "VRAM/CPU not separated: {text:?}");
        assert!(is_blank(lines[at("CPU ") + 1]), "CPU/RAM not separated: {text:?}");
        // Gauge group vs history group separated.
        assert!(is_blank(lines[at("RAM ") + 1]), "gauges/history not separated: {text:?}");
        // History rows separated by blank lines.
        assert!(is_blank(lines[at("GPU util") + 1]), "GPU util/CPU history not separated: {text:?}");
        assert!(is_blank(lines[at("CPU      ") + 1]), "CPU/RAM history not separated: {text:?}");
        // PCIe detail rows still render at full height.
        assert!(text.contains("PCIe"), "PCIe row lost at full height: {text:?}");
    }

    #[test]
    fn hardware_tight_height_collapses_blanks_to_group_separators() {
        // v5: <32-row terminal -> inter-row blanks collapse to group
        // separators only (GPU+VRAM block, CPU, RAM, history block); the
        // history trims before the gauges.
        let app = sample_app();
        let (text, _) = render_panel(&app, 80, 24);
        let lines: Vec<&str> = text.lines().collect();
        let at = |needle: &str| lines.iter().position(|l| l.contains(needle)).expect(needle);
        // A blank row inside the panel still carries the side borders.
        let is_blank = |l: &str| l.trim().trim_matches('\u{2502}').trim().is_empty();
        // GPU0 + VRAM share one block: no blank between them.
        assert!(
            !is_blank(lines[at("GPU0") + 1]),
            "tight: GPU0/VRAM block broken: {text:?}"
        );
        assert!(lines[at("GPU0") + 1].contains("VRAM"), "tight: VRAM row missing: {text:?}");
        // Group separators remain between the blocks.
        assert!(is_blank(lines[at("VRAM") + 1]), "tight: VRAM/CPU separator missing: {text:?}");
        assert!(is_blank(lines[at("CPU ") + 1]), "tight: CPU/RAM separator missing: {text:?}");
        assert!(is_blank(lines[at("RAM ") + 1]), "tight: RAM/history separator missing: {text:?}");
        // History block is compact: no blanks between its rows.
        assert!(
            !is_blank(lines[at("GPU util") + 1]),
            "tight: history block broken: {text:?}"
        );
        assert!(lines[at("GPU util") + 1].contains("CPU"), "tight: CPU history missing: {text:?}");
    }

    #[test]
    fn hardware_very_tight_keeps_gauges_first() {
        // Height 8 -> inner 6: gauges survive (group separators only),
        // history + PCIe trim; no panic.
        let app = sample_app();
        let (text, _) = render_panel(&app, 80, 8);
        assert!(text.contains(" GPU0 "), "very tight: GPU row lost: {text:?}");
        assert!(text.contains(" VRAM "), "very tight: VRAM row lost: {text:?}");
        // Very tight (height 5 -> inner 3): gauge rows still render.
        let (text2, _) = render_panel(&app, 80, 5);
        assert!(text2.contains(" GPU0 "), "extreme tight: GPU row lost: {text2:?}");
    }

    #[test]
    fn hardware_value_colours_per_kind() {
        let t = theme::theme(0);
        let app = sample_app();
        let (_, colors) = render_panel(&app, 80, 14);
        // Find the GPU gauge row and check value spans carry the kind colours.
        let row = colors
            .iter()
            .find(|row| row.iter().any(|c| *c == t.fg) && row.iter().any(|c| *c == t.temp))
            .expect("GPU row with temp colour");
        assert!(
            row.iter().any(|c| *c == t.accent),
            "percent value not accent-coloured"
        );
        assert!(row.iter().any(|c| *c == t.power), "power value not cyan");
        // A memory row carries the violet mem colour.
        let mem_row = colors
            .iter()
            .find(|row| row.iter().any(|c| *c == t.mem))
            .expect("row with mem colour");
        assert!(!mem_row.is_empty());
    }

    #[test]
    fn hardware_pcie_row_at_bottom() {
        let app = sample_app();
        let (text, _) = render_panel(&app, 80, 14);
        assert!(text.contains("PCIe"), "missing PCIe row: {text:?}");
        assert!(text.contains("rx 14 MB/s"), "missing PCIe rx: {text:?}");
        assert!(text.contains("tx 7 MB/s"), "missing PCIe tx: {text:?}");
    }

    #[test]
    fn hardware_pending_when_no_data() {
        let app = App::new(vec![Instance::new("t", "http://x")]);
        let (text, _) = render_panel(&app, 80, 10);
        assert!(text.contains("Hardware data pending..."), "{text:?}");
    }
}
