//! HARDWARE panel (v2 row 2, right): per-GPU util/VRAM gauges + PCIe,
//! CPU/RAM gauges + sparkline.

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
    for g in inst.gpus.iter().take(4) {
        lines.extend(gpu_lines(g, bar_w, t));
    }
    // CPU / RAM gauges + cpu sparkline.
    if let Some(c) = inst.cpu_util {
        lines.push(widgets::gauge_line(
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
            lines.push(widgets::gauge_line(
                "RAM",
                u / tt,
                bar_w,
                &format!("{} / {}", format::size(u), format::size(tt)),
                Style::new().fg(t.accent2),
                Style::new().fg(t.fg),
            ));
        }
    }
    lines.push(widgets::sparkline_line(
        &app.rings.cpu_util.values(),
        Style::new().fg(t.spark),
    ));
    f.render_widget(Paragraph::new(lines), inner);
}

/// Two gauge lines (util, VRAM) + a PCIe line per GPU.
fn gpu_lines(g: &GpuInfo, bar_w: usize, t: &Theme) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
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
            lines.push(owned_gauge(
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
            lines.push(owned_gauge(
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
    lines.push(Line::from(Span::styled(
        format!("PCIe   rx {rx} · tx {tx}"),
        Style::new().fg(t.dim),
    )));
    if !g.throttle.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("       throttle: {}", g.throttle),
            Style::new().fg(t.bad),
        )));
    }
    lines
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
