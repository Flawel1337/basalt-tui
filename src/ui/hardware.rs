//! Hardware view: GPU panel(s) + CPU/RAM panel, mirroring the web tab.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::Line,
    widgets::Paragraph,
};

use crate::format;
use crate::state::{App, GpuInfo, Instance, Rings};
use crate::ui::theme::Theme;
use crate::ui::widgets;

pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let inst = app.active_instance();
    let n = inst.gpus.len().clamp(1, 4) + 1; // GPUs + CPU/RAM panel
    let chunks =
        Layout::vertical(std::iter::repeat_n(Constraint::Min(0), n).collect::<Vec<_>>())
            .split(area);
    let last = chunks.len().saturating_sub(1);
    for (i, g) in inst.gpus.iter().enumerate().take(last) {
        render_gpu(g, &app.rings, chunks[i], f, t);
    }
    render_cpu_ram(inst, &app.rings, chunks[last], f, t);
}

fn render_gpu(g: &GpuInfo, rings: &Rings, area: Rect, f: &mut Frame, t: &Theme) {
    f.render_widget(
        widgets::panel(
            format!("GPU {}", g.index),
            Style::new().fg(t.panel),
            Style::new().fg(t.accent),
        ),
        area,
    );
    let inner = crate::ui::inner(area);
    let bar_w = (inner.width as usize).saturating_sub(24);
    let mut lines = Vec::new();
    if g.power_limit.unwrap_or(0.0) > 0.0 {
        if let (Some(u), Some(l)) = (g.power, g.power_limit) {
            lines.push(widgets::gauge_line(
                "PWR",
                u / l,
                bar_w,
                &format!("{:.0}W / {:.0}W", u, l),
                Style::new().fg(t.warn),
                Style::new().fg(t.fg),
            ));
        }
    }
    if g.mem_total.unwrap_or(0.0) > 0.0 {
        if let (Some(u), Some(tt)) = (g.mem_used, g.mem_total) {
            lines.push(widgets::gauge_line(
                "VRAM",
                u / tt,
                bar_w,
                &format!("{} / {}", format::size(u), format::size(tt)),
                Style::new().fg(t.accent2),
                Style::new().fg(t.fg),
            ));
        }
    }
    lines.push(Line::from(ratatui::text::Span::styled(
        format!(
            "temp {}C · util {} · clock {} MHz · mem {} MHz",
            g.temp.map(|x| format!("{x:.0}")).unwrap_or_else(|| "\u{2014}".into()),
            g.util.map(|x| format!("{x:.0}%")).unwrap_or_else(|| "\u{2014}".into()),
            g.sm_clock.map(|x| x.to_string()).unwrap_or_else(|| "\u{2014}".into()),
            g.mem_clock.map(|x| x.to_string()).unwrap_or_else(|| "\u{2014}".into()),
        ),
        Style::new().fg(t.fg),
    )));
    lines.push(Line::from(ratatui::text::Span::styled(
        format!(
            "PCIe rx {} · tx {}",
            g.pcie_rx_mb
                .map(|x| format!("{x:.0} MB/s"))
                .unwrap_or_else(|| "\u{2014}".into()),
            g.pcie_tx_mb
                .map(|x| format!("{x:.0} MB/s"))
                .unwrap_or_else(|| "\u{2014}".into()),
        ),
        Style::new().fg(t.dim),
    )));
    if !g.throttle.is_empty() {
        lines.push(Line::from(ratatui::text::Span::styled(
            format!("throttle: {}", g.throttle),
            Style::new().fg(t.bad),
        )));
    }
    lines.push(widgets::sparkline_line(
        &rings.gpu_util.values(),
        Style::new().fg(t.spark),
    ));
    f.render_widget(Paragraph::new(lines), inner);
}

fn render_cpu_ram(inst: &Instance, rings: &Rings, area: Rect, f: &mut Frame, t: &Theme) {
    f.render_widget(
        widgets::panel(
            "CPU / RAM",
            Style::new().fg(t.panel),
            Style::new().fg(t.accent2),
        ),
        area,
    );
    let inner = crate::ui::inner(area);
    let bar_w = (inner.width as usize).saturating_sub(24);
    let mut lines = Vec::new();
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
    if inst.ram_total.unwrap_or(0.0) > 0.0 {
        if let (Some(u), Some(tt)) = (inst.ram_used, inst.ram_total) {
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
        &rings.cpu_util.values(),
        Style::new().fg(t.spark),
    ));
    f.render_widget(Paragraph::new(lines), inner);
}
