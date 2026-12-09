//! HARDWARE panel (v2 row 2, right): per-GPU util/VRAM gauges + PCIe,
//! CPU/RAM gauges + v3 fine-grained history graph rows (recent-max scaled).
//! Gauges keep the filled-vs-unfilled bar pattern the owner likes.

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::format;
use crate::state::{App, GpuInfo};
use crate::ui::theme::Theme;
use crate::ui::widgets;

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
    let bar_w = (inner.width as usize).saturating_sub(34).max(4);

    // v3: gauges + history graphs are the priority rows; PCIe/throttle
    // detail rows trim first when the panel is height-tight.
    let mut core: Vec<Line> = Vec::new();
    let mut detail: Vec<Line> = Vec::new();
    for g in inst.gpus.iter().take(4) {
        let (g_core, g_detail) = gpu_lines(g, bar_w, t);
        core.extend(g_core);
        detail.extend(g_detail);
    }
    // CPU / RAM gauges.
    if let Some(c) = inst.cpu_util {
        core.push(widgets::gauge_line(
            "CPU",
            c / 100.0,
            bar_w,
            &format!("{c:.0}%"),
            Style::new().fg(t.accent),
            Style::new().fg(t.fg),
        ));
    }
    if let (Some(u), Some(tt)) = (inst.ram_used, inst.ram_total) {
        if tt > 0.0 {
            core.push(widgets::gauge_line(
                "RAM",
                u / tt,
                bar_w,
                &format!("{} / {}", format::size(u), format::size(tt)),
                Style::new().fg(t.accent2),
                Style::new().fg(t.fg),
            ));
        }
    }
    // v3: fine-grained history graph rows (CPU + RAM) in the same
    // btop-style ramp; the gauges above stay filled-vs-unfilled.
    core.push(history_row(
        "CPU",
        &app.rings.cpu_util.values(),
        inner.width as usize,
        t,
    ));
    core.push(history_row(
        "RAM",
        &app.rings.ram_util.values(),
        inner.width as usize,
        t,
    ));

    let avail = inner.height as usize;
    let fits = avail >= core.len() + detail.len();
    lines.extend(core);
    if fits {
        lines.extend(detail);
    }
    f.render_widget(Paragraph::new(lines), inner);
}

/// One labeled history-graph row: `LABEL ` + ramp graph + `max NNN` label.
fn history_row(label: &str, values: &[f64], width: usize, t: &Theme) -> Line<'static> {
    let graph_w = width.saturating_sub(6);
    let mut line = widgets::history_graph_line(
        values,
        graph_w,
        Style::new().fg(t.spark),
        Style::new().fg(t.dim),
    );
    let mut spans = vec![Span::styled(
        format!("{label:<6}"),
        Style::new().fg(t.fg),
    )];
    spans.append(&mut line.spans);
    Line::from(spans)
}

/// Per-GPU rows split into core (gauges) and detail (PCIe, throttle) lines;
/// detail lines trim first when the panel is height-tight.
fn gpu_lines(g: &GpuInfo, bar_w: usize, t: &Theme) -> (Vec<Line<'static>>, Vec<Line<'static>>) {
    let mut core = Vec::new();
    let mut detail = Vec::new();
    let label = format!("GPU{}", g.index);
    if let (Some(u), Some(l)) = (g.power, g.power_limit) {
        if l > 0.0 {
            let value = format!(
                "{}C {:.0}/{:.0}W util {}",
                g.temp.map(|x| format!("{x:.0}")).unwrap_or("\u{2014}".into()),
                u,
                l,
                g.util.map(|x| format!("{x:.0}%")).unwrap_or("\u{2014}".into()),
            );
            core.push(owned_gauge(
                &label,
                u / l,
                bar_w,
                &value,
                Style::new().fg(t.warn),
                Style::new().fg(t.fg),
            ));
        }
    }
    if let (Some(u), Some(tt)) = (g.mem_used, g.mem_total) {
        if tt > 0.0 {
            let value = format!("{} / {}", format::size(u), format::size(tt));
            core.push(owned_gauge(
                "VRAM",
                u / tt,
                bar_w,
                &value,
                Style::new().fg(t.accent2),
                Style::new().fg(t.fg),
            ));
        }
    }
    let rx = g
        .pcie_rx_mb
        .map(|x| format!("{x:.0} MB/s"))
        .unwrap_or_else(|| "\u{2014}".into());
    let tx = g
        .pcie_tx_mb
        .map(|x| format!("{x:.0} MB/s"))
        .unwrap_or_else(|| "\u{2014}".into());
    detail.push(Line::from(Span::styled(
        format!("PCIe   rx {rx} \u{00b7} tx {tx}"),
        Style::new().fg(t.dim),
    )));
    if !g.throttle.is_empty() {
        detail.push(Line::from(Span::styled(
            format!("       throttle: {}", g.throttle),
            Style::new().fg(t.bad),
        )));
    }
    (core, detail)
}

/// Owned-string gauge line (label/value formatted into the line, no borrows).
fn owned_gauge(
    label: &str,
    frac: f64,
    width: usize,
    value_text: &str,
    bar_style: Style,
    label_style: Style,
) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{label:<6}"), label_style),
        Span::styled(widgets::bar_str(frac, width, false), bar_style),
        Span::styled(format!(" {value_text}"), label_style),
    ])
}
