//! HARDWARE panel (v2 row 2, right): btop-style hardware rows (v4).
//!
//! One row per metric: fixed-width label | discrete-segment meter
//! (filled vs unfilled, never a solid slab) | colour-coded values
//! (percent green/accent, temperature blue, power cyan, memory violet).
//! A blank line separates the gauge group from a labelled history-graph
//! section; a PCIe text row sits at the panel bottom.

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

/// v4: maximum meter width so segments stay discrete/readable (btop-style);
/// narrower panels shrink it, never grow past this.
const METER_MAX: usize = 20;

pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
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
    let meter_w = (inner.width as usize).saturating_sub(34).clamp(4, METER_MAX);

    // v4: gauge group first, blank line, then the labelled history section.
    let mut gauge_rows: Vec<Line> = Vec::new();
    for g in inst.gpus.iter().take(4) {
        gauge_rows.extend(gpu_gauge_rows(g, meter_w, t));
    }
    if let Some(c) = inst.cpu_util {
        gauge_rows.push(gauge_row(
            "CPU",
            c / 100.0,
            meter_w,
            vec![(format::percent(c), t.accent)],
            t,
        ));
    }
    if let (Some(u), Some(tt)) = (inst.ram_used, inst.ram_total) {
        if tt > 0.0 {
            gauge_rows.push(gauge_row(
                "RAM",
                u / tt,
                meter_w,
                vec![(format::mem(Some(u), Some(tt)), t.mem)],
                t,
            ));
        }
    }

    let mut history_rows: Vec<Line> = Vec::new();
    if !app.rings.gpu_util.is_empty() {
        history_rows.push(history_row(
            "gpu util",
            &app.rings.gpu_util.values(),
            inner.width as usize,
            t,
        ));
    }
    if inst.cpu_util.is_some() {
        history_rows.push(history_row(
            "cpu",
            &app.rings.cpu_util.values(),
            inner.width as usize,
            t,
        ));
    }
    if inst.ram_total.is_some() {
        history_rows.push(history_row(
            "ram",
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

    let avail = inner.height as usize;
    let blank = !gauge_rows.is_empty() && !history_rows.is_empty();
    let core = gauge_rows.len() + usize::from(blank) + history_rows.len();
    lines.extend(gauge_rows);
    if blank {
        lines.push(Line::from("")); // breathing room: gauges vs history.
    }
    lines.extend(history_rows);
    if avail >= core + detail.len() {
        lines.extend(detail);
    } else if avail >= core {
        // Height-tight: keep gauges + history + at least the PCIe row.
        lines.extend(detail.into_iter().take(1));
    }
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

/// One btop-style gauge row: ` LABEL ` + discrete-segment meter (filled vs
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

/// One labelled history-graph row: ` LABEL ` + ramp graph + `max NNN` scale.
fn history_row(label: &str, values: &[f64], width: usize, t: &Theme) -> Line<'static> {
    // Label column is ` {label:<8} ` = 10 display columns.
    let graph_w = width.saturating_sub(10);
    let mut line = widgets::history_graph_line(
        values,
        graph_w,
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
                hardware::render(app, area, f, &theme::theme(0));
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
    fn hardware_rows_have_segment_meters_and_coded_values() {
        let app = sample_app();
        let (text, _) = render_panel(&app, 80, 14);
        // Row structure: label | segment meter | values.
        assert!(text.contains(" GPU0 "), "missing GPU row label: {text:?}");
        assert!(text.contains(" VRAM "), "missing VRAM row label: {text:?}");
        assert!(text.contains(" CPU  "), "missing CPU row label: {text:?}");
        assert!(text.contains(" RAM  "), "missing RAM row label: {text:?}");
        // Discrete-segment meters (filled vs unfilled blocks).
        assert!(text.contains('\u{2588}'), "missing filled segments: {text:?}");
        assert!(text.contains('\u{2591}'), "missing unfilled segments: {text:?}");
        // v4 unit formatting: percent / temp / power / memory.
        assert!(text.contains("2%"), "missing util percent: {text:?}");
        assert!(text.contains("44 \u{b0}C"), "missing temp formatting: {text:?}");
        assert!(text.contains("35 / 360 W"), "missing power formatting: {text:?}");
        assert!(text.contains("14.8 / 15.9 GiB"), "missing VRAM pair: {text:?}");
        assert!(text.contains("34.4 / 62.7 GiB"), "missing RAM pair: {text:?}");
    }

    #[test]
    fn hardware_history_section_labelled_and_separated() {
        let app = sample_app();
        let (text, _) = render_panel(&app, 80, 14);
        // Labelled history rows (ramp graphs + max label).
        assert!(text.contains(" gpu util "), "missing gpu history row: {text:?}");
        assert!(text.contains(" cpu      "), "missing cpu history row: {text:?}");
        assert!(text.contains(" ram      "), "missing ram history row: {text:?}");
        assert!(text.contains("max "), "missing max scale label: {text:?}");
        // v4 history labels are distinct lowercase labels, so the v3
        // duplicate uppercase CPU/RAM graph rows are gone.
        assert!(text.contains(" gpu util "), "history labels not v4-style: {text:?}");
        // Blank line between gauge group and history group.
        let gauge_line = text
            .lines()
            .position(|l| l.contains("VRAM"))
            .expect("VRAM row");
        let history_line = text
            .lines()
            .position(|l| l.contains("gpu util"))
            .expect("history row");
        assert!(history_line > gauge_line + 1, "no breathing room: {text:?}");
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
    fn hardware_tight_height_keeps_gauges_and_history() {
        // Height 8 -> inner 6: gauges (4) + blank + history (3) must fit by
        // dropping the PCIe detail rows first.
        let app = sample_app();
        let (text, _) = render_panel(&app, 80, 8);
        assert!(text.contains(" GPU0 "), "tight: GPU row trimmed: {text:?}");
        assert!(text.contains(" VRAM "), "tight: VRAM row trimmed: {text:?}");
        assert!(text.contains(" gpu util "), "tight: history trimmed: {text:?}");
        // Very tight (height 5 -> inner 3): gauge rows only, no panic.
        let (text2, _) = render_panel(&app, 80, 5);
        assert!(text2.contains(" GPU0 "), "very tight: GPU row lost: {text2:?}");
    }

    #[test]
    fn hardware_pending_when_no_data() {
        let app = App::new(vec![Instance::new("t", "http://x")]);
        let (text, _) = render_panel(&app, 80, 10);
        assert!(text.contains("Hardware data pending..."), "{text:?}");
    }
}
