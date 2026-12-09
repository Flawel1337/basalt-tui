//! UI entry: header, view routing, status line, footer keymap, help overlay.

pub mod hardware;
pub mod logs;
pub mod overview;
pub mod requests;
pub mod slots;
pub mod theme;
pub mod widgets;

pub use theme::{THEME_COUNT, Theme};

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph},
};

use crate::state::{App, ConnState, View};

/// Inner rect of a bordered panel (1-column inset).
pub fn inner(area: Rect) -> Rect {
    Rect {
        x: area.x.saturating_add(1),
        y: area.y.saturating_add(1),
        width: area.width.saturating_sub(2),
        height: area.height.saturating_sub(2),
    }
}

pub fn draw(app: &App, f: &mut Frame) {
    let t = theme::theme(app.theme_idx);
    let root = f.area();
    f.render_widget(Block::default().style(Style::new().bg(t.bg).fg(t.fg)), root);

    if root.width < 80 {
        compact(app, root, f, t);
        if app.help {
            help(app, root, f, t);
        }
        return;
    }

    let chunks = Layout::vertical([
        Constraint::Length(2), // header: title + tabs
        Constraint::Min(3),    // content
        Constraint::Length(1), // status line
        Constraint::Length(1), // footer keymap
    ])
    .split(root);

    header(app, chunks[0], f, t);
    match app.view {
        View::Overview => overview::render(app, chunks[1], f, t),
        View::Requests => requests::render(app, chunks[1], f, t),
        View::Slots => slots::render(app, chunks[1], f, t),
        View::Hardware => hardware::render(app, chunks[1], f, t),
        View::Logs => logs::render(app, chunks[1], f, t),
    }
    status(app, chunks[2], f, t);
    footer(app, chunks[3], f, t);

    if app.help {
        help(app, root, f, t);
    }
}

fn header(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let inst = app.active_instance();
    let badge = match inst.conn {
        ConnState::Live => ("LIVE", t.good),
        ConnState::Offline => ("OFFLINE", t.bad),
        ConnState::Unauthorized => ("UNAUTH", t.warn),
        ConnState::Unknown => ("...", t.dim),
    };
    let title = Line::from(vec![
        Span::styled(
            " Basalt ",
            Style::new().fg(t.bg).bg(t.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" — {} — {} ", inst.name, inst.model.as_deref().unwrap_or("...")),
            Style::new().fg(t.fg),
        ),
        Span::styled(
            format!(" [{}] ", badge.0),
            Style::new().fg(badge.1).add_modifier(Modifier::BOLD),
        ),
    ]);
    // Instance dots on the right.
    let dots: Vec<Span> = app
        .instances
        .iter()
        .enumerate()
        .map(|(i, inst)| {
            let active = i == app.active;
            let dot = match inst.conn {
                ConnState::Live => "\u{25cf}",
                _ => "\u{25cb}",
            };
            Span::styled(
                format!(" {}{dot} ", inst.name),
                if active {
                    Style::new().fg(t.accent).add_modifier(Modifier::BOLD)
                } else {
                    Style::new().fg(t.dim)
                },
            )
        })
        .collect();
    let title = Line::from(title.spans.into_iter().chain(dots).collect::<Vec<_>>());
    let tabs = {
        let mut spans: Vec<Span> = Vec::new();
        for (i, v) in View::ALL.iter().enumerate() {
            let active = *v == app.view;
            spans.push(Span::styled(
                format!(" {} {} ", i + 1, v.label()),
                if active {
                    Style::new().fg(t.bg).bg(t.accent)
                } else {
                    Style::new().fg(t.dim)
                },
            ));
        }
        if app.frozen {
            spans.push(Span::styled(
                " [FROZEN] ",
                Style::new().fg(t.warn).add_modifier(Modifier::BOLD),
            ));
        }
        spans.push(Span::styled(
            format!(" theme:{} ", t.name),
            Style::new().fg(t.dim),
        ));
        Line::from(spans)
    };
    f.render_widget(
        Paragraph::new(vec![title, tabs]),
        area,
    );
}

fn status(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let inst = app.active_instance();
    let line = if let Some(s) = &app.status {
        Span::styled(format!(" {s} "), Style::new().fg(t.good))
    } else if let Some(d) = &inst.detail {
        Span::styled(format!(" {d} "), Style::new().fg(t.warn))
    } else {
        let hint = match app.view {
            View::Requests => " / filter by text",
            View::Logs => " a all / w warnings",
            _ => "",
        };
        let n = app.instances.len();
        Span::styled(
            format!(" {n} instance(s) · Tab switch{hint} "),
            Style::new().fg(t.dim),
        )
    };
    f.render_widget(Paragraph::new(Line::from(line)), area);
}

fn footer(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let mut parts: Vec<(&str, &str)> = vec![
        ("1-5", "views"),
        ("Tab", "instance"),
        ("u", "unload/load"),
        ("x", "evict"),
        ("b", "browser"),
        ("Space", "freeze"),
        ("r", "refresh"),
        ("t", "theme"),
        ("?", "help"),
        ("q", "quit"),
    ];
    if app.view == View::Requests {
        parts.push(("/", "filter"));
    }
    if app.view == View::Logs {
        parts.push(("a/w", "log filter"));
    }
    let mut spans = Vec::new();
    for (i, (k, v)) in parts.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" \u{00b7} ", Style::new().fg(t.dim)));
        }
        spans.push(Span::styled(*k, Style::new().fg(t.accent).add_modifier(Modifier::BOLD)));
        spans.push(Span::styled(format!(" {v}"), Style::new().fg(t.dim)));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn help(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let w = (area.width * 3 / 5).clamp(44, 72);
    let h = (area.height * 2 / 3).clamp(12, 20);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    let popup = Rect {
        x,
        y,
        width: w,
        height: h,
    };
    f.render_widget(
        Block::default().style(Style::new().bg(t.bg)),
        popup,
    );
    let keys = [
        ("1-5", "switch view (Overview/Requests/Slots/Hardware/Logs)"),
        ("Tab / S-Tab", "switch instance"),
        ("u", "unload or load model"),
        ("x", "evict conversation cache"),
        ("b", "open instance URL in browser"),
        ("/", "filter requests (Requests view)"),
        ("a / w", "logs: all / warnings-only"),
        ("Space", "freeze rendering (keeps collecting)"),
        ("r", "force refresh"),
        ("t", "cycle theme"),
        ("?", "toggle this help"),
        ("q", "quit"),
    ];
    let mut lines: Vec<Line> = vec![Line::from(Span::styled(
        " basalt-tui keys ",
        Style::new().fg(t.bg).bg(t.accent).add_modifier(Modifier::BOLD),
    ))];
    for (k, v) in keys {
        lines.push(Line::from(vec![
            Span::styled(
                format!(" {k:<12}"),
                Style::new().fg(t.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(v, Style::new().fg(t.fg)),
        ]));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!(
            " instances: {} · theme: {}",
            app.instances.len(),
            t.name
        ),
        Style::new().fg(t.dim),
    )));
    f.render_widget(
        widgets::panel(
            "Help",
            Style::new().fg(t.accent),
            Style::new().fg(t.accent),
        )
        .title_alignment(ratatui::layout::Alignment::Center),
        popup,
    );
    f.render_widget(Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: true }), inner(popup));
}

fn compact(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let inst = app.active_instance();
    let badge = match inst.conn {
        ConnState::Live => "LIVE",
        ConnState::Offline => "OFFLINE",
        ConnState::Unauthorized => "UNAUTH",
        ConnState::Unknown => "...",
    };
    let mut lines: Vec<Line> = vec![
        Line::from(vec![
            Span::styled(
                format!(" {} ", inst.name),
                Style::new().fg(t.bg).bg(t.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {} [{}] ", inst.model.as_deref().unwrap_or("..."), badge),
                Style::new().fg(t.fg),
            ),
        ]),
        Line::from(Span::styled(
            format!("view: {}", app.view.label()),
            Style::new().fg(t.dim),
        )),
        Line::from(Span::styled(
            format!(
                "DECODE {} tok/s  PREFILL {} tok/s",
                crate::format::tok_s(inst.decode_tps),
                crate::format::tok_s(inst.prefill_tps)
            ),
            Style::new().fg(t.fg),
        )),
    ];
    if let Some(g) = inst.gpus.first() {
        lines.push(Line::from(Span::styled(
            format!(
                "GPU{} {}C {}W util {}%",
                g.index,
                g.temp.map(|x| format!("{x:.0}")).unwrap_or_else(|| "?".into()),
                g.power.map(|x| format!("{x:.0}")).unwrap_or_else(|| "?".into()),
                g.util.map(|x| format!("{x:.0}")).unwrap_or_else(|| "?".into()),
            ),
            Style::new().fg(t.fg),
        )));
    }
    if let Some(tot) = &inst.totals {
        lines.push(Line::from(Span::styled(
            format!("{} req", crate::format::tok_s(Some(tot.requests as f64))),
            Style::new().fg(t.dim),
        )));
    }
    lines.push(Line::from(Span::styled(
        "q quit · Tab instance · 1-5 views · ? help",
        Style::new().fg(t.dim),
    )));
    f.render_widget(
        Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: true }),
        area,
    );
}
