//! UI entry: dense single-view dashboard (v2).
//!
//! One screen: header, hero strip (decode/prefill/experts/GPU),
//! SLOTS | HARDWARE row, full-width RECENT REQUESTS table, optional
//! in-place LOGS panel (`l` toggle), totals strip + keymap footer.
//! Responsive: >=100 cols side-by-side slots/hardware; <100 cols stacked;
//! <80 cols the compact single-column fallback.

pub mod experts_map;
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

use crate::state::{App, ConnState};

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

    // Logs panel height when open: a quarter of the screen, clamped; at
    // tight heights (<=35 rows) a fifth keeps room for the hardware
    // section's Min(16) breathing-room spacing.
    let logs_h = if root.height <= 35 {
        (root.height / 5).clamp(5, 12)
    } else {
        (root.height / 4).clamp(5, 12)
    };
    let map_rows = experts_map::rows_for(app.logs_open, root.width);
    // v5: all dashboard zones are Min-sized so a tight terminal compresses
    // them evenly (the hardware section keeps its Min(16) breathing-room
    // budget) instead of the solver crushing one panel (e.g. the logs).
    let mut constraints = vec![
        Constraint::Length(1), // header
        Constraint::Min(4),    // hero: title + value + graph (+ sub w/ spare)
        Constraint::Min(16),   // SLOTS | HARDWARE (v5 breathing room)
        // EXPERTS MAP: grid rows + merged caption/legend line + border.
        Constraint::Min(map_rows as u16 + 3),
        Constraint::Min(5), // RECENT REQUESTS: title + header + 2 rows
    ];
    if app.logs_open {
        constraints.push(Constraint::Min(logs_h)); // LOGS: grows with spare
    }
    constraints.push(Constraint::Min(1)); // totals strip
    // Footer keymap: yields first at tight heights (help overlay `?`
    // covers key discoverability), grows back with spare height.
    constraints.push(Constraint::Min(0));
    let chunks = Layout::vertical(constraints).split(root);

    header(app, chunks[0], f, t);
    overview::render_hero(app, chunks[1], f, t);
    render_slots_hardware(app, chunks[2], f, t, root.height);
    experts_map::render(app, chunks[3], f, t);
    requests::render(app, chunks[4], f, t);
    let mut i = 5;
    if app.logs_open {
        logs::render(app, chunks[i], f, t);
        i += 1;
    }
    totals(app, chunks[i], f, t);
    footer(app, chunks[i + 1], f, t);

    if app.help {
        help(app, root, f, t);
    }
}

/// Row 2: SLOTS | HARDWARE side by side (>=100 cols) or stacked (<100).
fn render_slots_hardware(app: &App, area: Rect, f: &mut Frame, t: &Theme, term_height: u16) {
    if area.width >= 100 {
        let cols =
            Layout::horizontal([Constraint::Min(0), Constraint::Min(0)]).split(area);
        slots::render(app, cols[0], f, t);
        hardware::render(app, cols[1], f, t, term_height);
    } else {
        let rows =
            Layout::vertical([Constraint::Min(0), Constraint::Min(0)]).split(area);
        slots::render(app, rows[0], f, t);
        hardware::render(app, rows[1], f, t, term_height);
    }
}

/// Single-line header: title, instance/model, state badge, instance dots,
/// frozen marker, theme name.
fn header(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let inst = app.active_instance();
    let badge = match inst.conn {
        ConnState::Live => ("LIVE", t.good),
        ConnState::Offline => ("OFFLINE", t.bad),
        ConnState::Unauthorized => ("UNAUTH", t.warn),
        ConnState::Unknown => ("...", t.dim),
    };
    let mut spans = vec![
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
    ];
    // Instance dots.
    spans.extend(app.instances.iter().enumerate().map(|(i, inst)| {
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
    }));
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
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// Totals strip: transient status/detail, else lifetime totals.
fn totals(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let inst = app.active_instance();
    let line = if let Some(s) = &app.status {
        Span::styled(format!(" {s} "), Style::new().fg(t.good))
    } else if let Some(d) = &inst.detail {
        Span::styled(format!(" {d} "), Style::new().fg(t.warn))
    } else if let Some(tot) = &inst.totals {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Span::styled(
            format!(
                " {} · {} req · {} prompt · {} cache · up {} ",
                inst.live_state.as_deref().unwrap_or("\u{2014}"),
                crate::format::count(tot.requests as i64),
                crate::format::tok_s(Some(tot.prompt as f64)),
                crate::format::tok_s(Some(tot.written as f64)),
                crate::format::duration(now.saturating_sub(tot.since) as f64),
            ),
            Style::new().fg(t.fg),
        )
    } else {
        Span::styled(" totals pending... ", Style::new().fg(t.dim))
    };
    f.render_widget(Paragraph::new(Line::from(vec![line])), area);
}

/// Footer keymap (v2: no 1-5 view keys).
fn footer(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let _ = app;
    let parts: Vec<(&str, &str)> = vec![
        ("Tab", "instance"),
        ("u", "model"),
        ("x", "evict"),
        ("b", "browser"),
        ("Space", "freeze"),
        ("r", "refresh"),
        ("t", "theme"),
        ("l", "logs"),
        ("/", "filter"),
        ("?", "help"),
        ("q", "quit"),
    ];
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
        ("Tab / S-Tab", "switch instance"),
        ("l", "toggle the logs panel"),
        ("w", "logs: warnings-only (while panel open)"),
        ("/", "filter requests by text"),
        ("u", "unload or load model"),
        ("x", "evict conversation cache"),
        ("b", "open instance URL in browser"),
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

/// Compact fallback (<80 cols): dense single column, no panels.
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
                "GPU{} {} {} util {}",
                g.index,
                crate::format::temp(g.temp),
                crate::format::power(g.power, None),
                g.util
                    .map(|x| crate::format::percent(x))
                    .unwrap_or_else(|| "?".into()),
            ),
            Style::new().fg(t.fg),
        )));
    }
    if let Some(tot) = &inst.totals {
        lines.push(Line::from(Span::styled(
            format!(
                "{} req · {} prompt · up {}",
                crate::format::count(tot.requests as i64),
                crate::format::tok_s(Some(tot.prompt as f64)),
                crate::format::tok_s(Some(tot.written as f64)),
            ),
            Style::new().fg(t.dim),
        )));
    }
    lines.push(Line::from(Span::styled(
        "q quit · Tab instance · l logs · / filter · ? help",
        Style::new().fg(t.dim),
    )));
    f.render_widget(
        Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: true }),
        area,
    );
}
