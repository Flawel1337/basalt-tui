//! LOGS tab: filter/status bar (current `/` filter text, `w`
//! warnings-only state, buffered line count) above a severity-coloured
//! stream (info / warn / error / debug / ok using the theme palette).
//! The stream flexes and fills the band; newest last.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::format;
use crate::state::{App, LogFilter};
use crate::ui::theme::Theme;
use crate::ui::widgets;

pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    // Status bar (fixed) + stream (flexes).
    let bands = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).split(area);
    render_status_bar(app, bands[0], f, t);

    let lines = app.filtered_log_lines();
    let buffered = app
        .active_instance()
        .logs
        .as_ref()
        .and_then(|logs| logs.get("lines"))
        .and_then(|l| l.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    if lines.is_empty() {
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                if buffered == 0 {
                    "No log lines (waiting for /api/logs...)".to_string()
                } else {
                    format!("No lines match \u{2014} {buffered} buffered (adjust / filter or w)")
                },
                Style::new().fg(t.dim),
            ))),
            bands[1],
        );
        return;
    }
    // Newest last, oldest scrolled off the top; the stream fills the band.
    let max = bands[1].height as usize;
    let start = lines.len().saturating_sub(max);
    let out: Vec<Line> = lines[start..]
        .iter()
        .map(|l| {
            let ts = l.get("t").and_then(|x| x.as_f64()).unwrap_or(0.0);
            let lvl = l.get("lvl").and_then(|x| x.as_str()).unwrap_or("info");
            let src = l.get("src").and_then(|x| x.as_str()).unwrap_or("");
            let msg = l.get("msg").and_then(|x| x.as_str()).unwrap_or("");
            // Severity colours per the mockups: info fg, debug dim,
            // ok good, warn warn-yellow, error bad-red.
            let (lvl_text, lvl_style) = match lvl {
                "warn" | "warning" => {
                    ("WARN", Style::new().fg(t.warn).add_modifier(Modifier::BOLD))
                }
                "error" => ("ERROR", Style::new().fg(t.bad).add_modifier(Modifier::BOLD)),
                "debug" => ("DEBUG", Style::new().fg(t.dim)),
                "ok" | "success" => ("OK", Style::new().fg(t.good)),
                _ => ("INFO", Style::new().fg(t.accent2)),
            };
            Line::from(vec![
                Span::styled(format!("{} ", format::clock(ts)), Style::new().fg(t.dim)),
                Span::styled(format!("{lvl_text:<5} "), lvl_style),
                Span::styled(format!("{src:<4} "), Style::new().fg(t.dim)),
                Span::styled(msg.to_string(), Style::new().fg(t.fg)),
            ])
        })
        .collect();
    f.render_widget(Paragraph::new(out), bands[1]);
}

/// Filter/status bar: current `/` filter text, buffered count, and the
/// `w` warnings-only state. Dim base, accent key hints.
fn render_status_bar(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let buffered = app
        .active_instance()
        .logs
        .as_ref()
        .and_then(|logs| logs.get("lines"))
        .and_then(|l| l.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    let filter_text = if app.filter.is_empty() {
        "\u{2014}".to_string()
    } else {
        app.filter.clone()
    };
    let w_state = match app.log_filter {
        LogFilter::All => "off",
        LogFilter::Warnings => "on",
    };
    let shown = app.filtered_log_lines().len();
    let mut spans = vec![
        Span::styled(" filter: ", Style::new().fg(t.dim)),
        Span::styled(
            format!("/ {}", widgets::truncate_pad(&filter_text, 16)),
            Style::new().fg(t.fg),
        ),
        Span::styled(
            format!(
                "  \u{00b7}  {} buffered \u{00b7} {} shown  \u{00b7}  ",
                buffered, shown
            ),
            Style::new().fg(t.dim),
        ),
        Span::styled("w ", Style::new().fg(t.accent).add_modifier(Modifier::BOLD)),
        Span::styled(
            format!("warnings-only: {w_state}"),
            if w_state == "on" {
                Style::new().fg(t.warn)
            } else {
                Style::new().fg(t.dim)
            },
        ),
    ];
    // Graceful truncation: the buffered/shown segment drops first when
    // the bar is narrower than the full content; filter + w state stay.
    let total: usize = spans.iter().map(|s| s.content.chars().count()).sum();
    if total > area.width as usize {
        spans.remove(2);
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}
