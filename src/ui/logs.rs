//! LOGS tab per the mockup: a framed status bar (`.logbar` — filter
//! text left, buffered count, warnings-only toggle right-aligned) above
//! a framed severity-coloured stream (`.loglist`). Stream columns per
//! `.logline`: dim timestamp | fixed severity field (severity colours)
//! | message filling the rest (src folded in as a dim prefix, ellipsis
//! at the edge). The stream flexes and fills the band; newest last.
//!
//! r13: the stream scrolls like the requests table — Up/Down step one
//! line, PageUp/PageDown step [`LOG_PAGE`](crate::state::LOG_PAGE)
//! lines, Home/End jump to the ends; the panel title carries the
//! position indicator (`LOGS — 1–40 of 148 · ↑/↓ scroll`).

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Padding, Paragraph},
};

use crate::format;
use crate::state::{App, LogFilter};
use crate::ui::theme::Theme;
use crate::ui::widgets;

/// r12 mockup columns (`.logline`): 8-col dim timestamp + 1-col gap |
/// 6-col fixed severity field (5-char labels like ERROR/DEBUG plus the
/// gap) | message fills the remaining width.
const TS_W: usize = 8;
const SEV_W: usize = 6;
/// Per-line inner padding inside the framed panels (`.logline`
/// `padding:1px 14px` → 1 column each side).
const PAD_H: u16 = 1;

pub fn render(app: &mut App, area: Rect, f: &mut Frame, t: &Theme) {
    // Bordered logbar (fixed height) + bordered stream panel (flexes).
    let bands = Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).split(area);
    render_status_bar(app, bands[0], f, t);

    // r13 scroll window: mirror the requests table — the stream panel
    // has no header row, so the whole inner height (band minus the two
    // border rows) is the visible-line budget. Clamp the stored offset
    // to a full viewport and persist it; newest-last order kept
    // (offset 0 = top of the stream, oldest line).
    let visible = bands[1].height.saturating_sub(2) as usize;
    let total = app.filtered_log_lines().len();
    let off = app.log_scroll.min(total.saturating_sub(visible));
    app.log_scroll = off;

    let lines = app.filtered_log_lines();
    let buffered = app
        .active_instance()
        .logs
        .as_ref()
        .and_then(|logs| logs.get("lines"))
        .and_then(|l| l.as_array())
        .map(|a| a.len())
        .unwrap_or(0);

    // `.loglist`: 1px panel border + panel background per theme; lines
    // inset by the per-line padding. r13: the panel title carries the
    // scroll-position indicator (requests-table style).
    let panel = Block::bordered()
        .border_style(Style::new().fg(t.panel))
        .style(Style::new().bg(t.bg))
        .padding(Padding::horizontal(PAD_H));
    let inner = panel.inner(bands[1]);

    let title = if total == 0 {
        "LOGS \u{2014} no log lines yet".to_string()
    } else {
        // r13 position indicator (mockup `.sect-hint` style); the scroll
        // keys ride along while the stream overflows the viewport.
        let (first, last) = (off + 1, (off + visible).min(total));
        if total > visible {
            format!(
                "LOGS \u{2014} {first}\u{2013}{last} of {total} \u{00b7} \u{2191}/\u{2193} scroll"
            )
        } else {
            format!("LOGS \u{2014} {first}\u{2013}{last} of {total}")
        }
    };
    f.render_widget(panel.title(title), bands[1]);

    if lines.is_empty() {
        let placeholder = if buffered == 0 {
            "No log lines (waiting for /api/logs...)".to_string()
        } else {
            format!("No lines match \u{2014} {buffered} buffered (adjust / filter or w)")
        };
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                placeholder,
                Style::new().fg(t.dim),
            )))
            .alignment(Alignment::Center),
            inner,
        );
        return;
    }

    // Newest-last stream; the window shows `visible` lines from `off`.
    // The message budget is the inner width minus the fixed columns
    // (ts 8 + 1-col gap, sev field 6 incl. its gap).
    let msg_w = (inner.width as usize).saturating_sub(TS_W + 1 + SEV_W);
    let out: Vec<Line> = lines[off..]
        .iter()
        .take(visible)
        .map(|l| log_line(l, msg_w, t))
        .collect();
    f.render_widget(Paragraph::new(out), inner);
}

/// One stream line per the mockup `.logline`: dim ts | fixed-width
/// severity label (severity colours: info=accent2, warn=warn, error=bad,
/// debug=dim, ok=good) | message with the `src` field folded in as a
/// dim prefix, ellipsised to the remaining width.
fn log_line(
    l: &serde_json::Map<String, serde_json::Value>,
    msg_w: usize,
    t: &Theme,
) -> Line<'static> {
    let ts = l.get("t").and_then(|x| x.as_f64()).unwrap_or(0.0);
    let lvl = l.get("lvl").and_then(|x| x.as_str()).unwrap_or("info");
    let src = l.get("src").and_then(|x| x.as_str()).unwrap_or("");
    let msg = l.get("msg").and_then(|x| x.as_str()).unwrap_or("");
    // Severity colours per the mockup `.sev.*` classes; bold stands in
    // for the mockup's 600-weight labels.
    let (lvl_text, lvl_style) = match lvl {
        "warn" | "warning" => ("WARN", Style::new().fg(t.warn).add_modifier(Modifier::BOLD)),
        "error" => ("ERROR", Style::new().fg(t.bad).add_modifier(Modifier::BOLD)),
        "debug" => ("DEBUG", Style::new().fg(t.dim)),
        "ok" | "success" => ("OK", Style::new().fg(t.good)),
        _ => ("INFO", Style::new().fg(t.accent2)),
    };
    // The mockup has no src column: fold it into the message as a dim
    // prefix so the line stays the 3-column ts | sev | msg structure.
    let prefix = if src.is_empty() {
        String::new()
    } else {
        format!("[{src}] ")
    };
    let msg_budget = msg_w.saturating_sub(prefix.chars().count());
    Line::from(vec![
        Span::styled(
            widgets::truncate_pad(&format::clock(ts), TS_W + 1),
            Style::new().fg(t.dimmer),
        ),
        Span::styled(format!("{lvl_text:<SEV_W$}"), lvl_style),
        Span::styled(prefix, Style::new().fg(t.dim)),
        Span::styled(
            widgets::truncate_pad(msg, msg_budget),
            Style::new().fg(t.fg),
        ),
    ])
}

/// Filter/status bar per the mockup `.logbar`: framed panel, filter
/// text left, buffered count, warnings-only toggle RIGHT-aligned.
fn render_status_bar(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let panel = Block::bordered()
        .border_style(Style::new().fg(t.panel))
        .style(Style::new().bg(t.bg))
        .padding(Padding::horizontal(PAD_H));
    let inner = panel.inner(area);
    f.render_widget(panel, area);

    let buffered = app
        .active_instance()
        .logs
        .as_ref()
        .and_then(|logs| logs.get("lines"))
        .and_then(|l| l.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    let filter_text = if app.filter.is_empty() {
        "\u{2014}"
    } else {
        &app.filter
    };
    let w_state = match app.log_filter {
        LogFilter::All => "off",
        LogFilter::Warnings => "on",
    };
    // Right-anchored toggle (mockup `.tog { margin-left:auto }`): the
    // toggle keeps the right edge; the buffered segment drops first
    // when the bar is narrower than the full content.
    let tog = format!("warnings-only: {w_state}");
    let tog_style = if w_state == "on" {
        Style::new().fg(t.warn)
    } else {
        Style::new().fg(t.dim)
    };
    let left = format!(
        "filter: / {}  \u{00b7}  {buffered} lines buffered",
        widgets::truncate_pad(filter_text, 16)
    );
    let avail = inner.width as usize;
    let tog_w = tog.chars().count();
    let mut spans = vec![
        Span::styled("filter: ", Style::new().fg(t.dim)),
        Span::styled(
            format!("/ {}", widgets::truncate_pad(filter_text, 16)),
            Style::new().fg(t.fg),
        ),
    ];
    if left.chars().count() + tog_w <= avail {
        spans.push(Span::styled(
            format!("  \u{00b7}  {buffered} lines buffered"),
            Style::new().fg(t.dim),
        ));
    }
    let used = spans
        .iter()
        .map(|s| s.content.chars().count())
        .sum::<usize>();
    spans.push(Span::styled(
        " ".repeat(avail.saturating_sub(used + tog_w)),
        Style::new(),
    ));
    spans.push(Span::styled(tog, tog_style));
    f.render_widget(Paragraph::new(Line::from(spans)), inner);
}
