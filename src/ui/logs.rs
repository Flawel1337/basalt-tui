//! Logs view: live stream from `/api/logs`; `a` all / `w` warnings-only.

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::format;
use crate::state::{App, LogFilter};
use crate::ui::theme::Theme;
use crate::ui::widgets;

pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let mode = match app.log_filter {
        LogFilter::All => "a:all  w:warnings  (current: all)",
        LogFilter::Warnings => "a:all  w:warnings  (current: warnings)",
    };
    f.render_widget(
        widgets::panel(
            format!("Logs — {mode}"),
            Style::new().fg(t.panel),
            Style::new().fg(t.accent),
        ),
        area,
    );
    let inner = crate::ui::inner(area);
    let lines = app.filtered_log_lines();
    if lines.is_empty() {
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "No log lines (waiting for /api/logs...)",
                Style::new().fg(t.dim),
            ))),
            inner,
        );
        return;
    }
    // Newest last, oldest scrolled off the top.
    let max = inner.height as usize;
    let start = lines.len().saturating_sub(max);
    let out: Vec<Line> = lines[start..]
        .iter()
        .map(|l| {
            let ts = l.get("t").and_then(|x| x.as_f64()).unwrap_or(0.0);
            let lvl = l.get("lvl").and_then(|x| x.as_str()).unwrap_or("info");
            let src = l.get("src").and_then(|x| x.as_str()).unwrap_or("");
            let msg = l.get("msg").and_then(|x| x.as_str()).unwrap_or("");
            let lvl_style = match lvl {
                "warn" | "warning" => Style::new().fg(t.warn),
                "error" => Style::new().fg(t.bad),
                _ => Style::new().fg(t.dim),
            };
            Line::from(vec![
                Span::styled(format!("{} ", format::clock(ts)), Style::new().fg(t.dim)),
                Span::styled(format!("{lvl:<5}"), lvl_style),
                Span::styled(format!("{src:<4} "), Style::new().fg(t.dim)),
                Span::styled(msg.to_string(), Style::new().fg(t.fg)),
            ])
        })
        .collect();
    f.render_widget(Paragraph::new(out), inner);
}
