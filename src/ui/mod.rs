//! UI entry: persistent chrome + tabbed drill-downs.
//!
//! Every tab shares one chrome: title bar, pinned hero strip
//! (decode/prefill/experts/GPU — always visible, never changes across
//! tabs), tab bar (Requests / Slots / Hardware / Logs), the active
//! tab's content band, and a footer keymap. Narrow terminals (<80
//! cols) fall back to the compact single-column dashboard.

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
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph},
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

/// Persistent chrome: title bar → server-stats row → pinned hero
/// strip → tab bar → active tab's content → footer keymap. The hero
/// never changes as tabs flip; only the content band switches.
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

    let area = inner(root);
    let chunks = Layout::vertical([
        Constraint::Length(1), // title bar (identity only)
        Constraint::Length(1), // server-stats row (dim, right-aligned)
        Constraint::Length(3), // pinned hero strip (always visible)
        Constraint::Length(1), // tab bar
        Constraint::Min(0),    // content — active drill-down
        Constraint::Length(1), // footer keymap
    ])
    .split(area);

    title_bar(app, chunks[0], f, t);
    stats_row(app, chunks[1], f, t);
    overview::render_hero(app, chunks[2], f, t);
    render_tab_bar(app, chunks[3], f, t);
    render_content(app, chunks[4], f, t);
    footer(app, chunks[5], f, t);

    if app.help {
        help(app, root, f, t);
    }
}

/// Content band: the active tab's drill-down fills the remaining height.
fn render_content(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    match app.view {
        View::Requests => requests::render(app, area, f, t),
        View::Slots => slots::render(app, area, f, t),
        View::Hardware => {
            // Hardware tab: full-width GPU panel (flexes), CPU + Memory
            // side panels (1-col gutter), experts mosaic below. The
            // mosaic floor (7) keeps border + legend + caption + a
            // 3-row grid; the side panels fit their content rows.
            let map_h = (area.height / 3).clamp(7, 12).min((area.height / 2).max(4));
            let split = Layout::vertical([
                Constraint::Min(0),
                Constraint::Length(5),
                Constraint::Length(map_h),
            ])
            .split(area);
            hardware::render(app, split[0], f, t, split[0].height);
            hardware::render_side_panels(app, split[1], f, t);
            experts_map::render(app, split[2], f, t);
        }
        View::Logs => logs::render(app, area, f, t),
    }
}

/// Tab bar: the four drill-down tabs with digit prefixes (matching the
/// `1`–`4` keys); the active tab is highlighted as an accent chip, the
/// rest stay dim.
fn render_tab_bar(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let mut spans = Vec::new();
    for (i, v) in View::ALL.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ", Style::new().fg(t.dim)));
        }
        let active = *v == app.view;
        let style = if active {
            Style::new()
                .fg(t.bg)
                .bg(t.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(t.dim)
        };
        spans.push(Span::styled(format!(" {} {} ", i + 1, v.label()), style));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// Title bar: connection dot + brand, instance, endpoint, model,
/// connection badge, and instance dots (multi-instance). Identity only
/// — server stats live on the dedicated stats row below.
fn title_bar(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let inst = app.active_instance();
    let (badge, dot, badge_color) = match inst.conn {
        ConnState::Live => ("LIVE", "\u{25cf}", t.good),
        ConnState::Offline => ("OFFLINE", "\u{25cb}", t.bad),
        ConnState::Unauthorized => ("UNAUTH", "\u{25cb}", t.warn),
        ConnState::Unknown => ("...", "\u{25cb}", t.dim),
    };
    let mut spans = vec![
        Span::styled(format!(" {dot} "), Style::new().fg(badge_color)),
        Span::styled(
            " basalt-tui ",
            Style::new()
                .fg(t.bg)
                .bg(t.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" {} ", inst.name),
            Style::new().fg(t.fg).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(
                "— {} — {} ",
                inst.url,
                inst.model.as_deref().unwrap_or("...")
            ),
            Style::new().fg(t.dim),
        ),
        Span::styled(
            format!(" [{}] ", badge),
            Style::new().fg(badge_color).add_modifier(Modifier::BOLD),
        ),
    ];
    // Instance dots (multi-instance setups only).
    if app.instances.len() > 1 {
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
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// Server-stats row: dim, right-aligned, directly beneath the title row.
/// Lifetime totals render as segments (`state · N req · … prompt ·
/// … cache · up …`); when the row is too narrow the oldest (leftmost)
/// segments drop first — graceful truncation, never a hard clip. A
/// transient status or instance detail wins when present; the frozen
/// marker prefixes whatever the row carries.
fn stats_row(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let inst = app.active_instance();
    let width = area.width as usize;
    let mut spans: Vec<Span> = Vec::new();
    if app.frozen {
        spans.push(Span::styled(
            " [FROZEN] ",
            Style::new().fg(t.warn).add_modifier(Modifier::BOLD),
        ));
    }
    // Priority: transient status > instance detail > lifetime totals > theme.
    if let Some(s) = &app.status {
        let avail = width.saturating_sub(if app.frozen { 9 } else { 0 });
        spans.push(Span::styled(
            format!("{} ", widgets::truncate_pad(s, avail)),
            Style::new().fg(t.good).add_modifier(Modifier::BOLD),
        ));
    } else if let Some(d) = &inst.detail {
        let avail = width.saturating_sub(if app.frozen { 9 } else { 0 });
        spans.push(Span::styled(
            format!("{} ", widgets::truncate_pad(d, avail)),
            Style::new().fg(t.warn),
        ));
    } else if let Some(tot) = &inst.totals {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let segments = [
            inst.live_state.as_deref().unwrap_or("\u{2014}").to_string(),
            format!("{} req", crate::format::count(tot.requests as i64)),
            format!("{} prompt", crate::format::tok_s(Some(tot.prompt as f64))),
            format!("{} cache", crate::format::tok_s(Some(tot.written as f64))),
            format!(
                "up {}",
                crate::format::duration(now.saturating_sub(tot.since) as f64)
            ),
        ];
        // Graceful truncation: drop the oldest (leftmost) segments first.
        let mut kept: Vec<String> = segments.to_vec();
        while kept.len() > 1 {
            let w: usize = kept.iter().map(|s| s.chars().count()).sum::<usize>()
                + 3 * (kept.len() - 1)
                + if app.frozen { 9 } else { 0 };
            if w <= width {
                break;
            }
            kept.remove(0);
        }
        spans.push(Span::styled(
            format!("{} ", kept.join(" \u{00b7} ")),
            Style::new().fg(t.dim),
        ));
    } else {
        spans.push(Span::styled(
            format!("theme:{} ", t.name),
            Style::new().fg(t.dim),
        ));
    }
    f.render_widget(
        Paragraph::new(Line::from(spans)).alignment(Alignment::Right),
        area,
    );
}

/// Footer keymap: context-sensitive — global keys (persist across every
/// tab) + tab-local hints. Hints drop in priority order until the row
/// fits the area; the help overlay (`?`) carries the full list.
fn footer(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let _ = app;
    // Priority order: navigation + quit first, details later.
    let hints: Vec<(&str, &str)> = vec![
        ("Tab", "instance"),
        ("1-4", "tabs"),
        ("^C", "quit"),
        ("/", "filter"),
        ("Space", "freeze"),
        ("r", "refresh"),
        ("u", "model"),
        ("x", "evict"),
        ("t", "theme"),
        ("b", "browser"),
        ("?", "help"),
    ];
    const SEP_W: usize = 3; // " \u{00b7} "
    let mut total = 0usize;
    let mut spans = Vec::new();
    for (i, (k, v)) in hints.iter().enumerate() {
        let w = k.chars().count() + 1 + v.chars().count();
        let need = if i == 0 { w } else { total + SEP_W + w };
        if need > area.width as usize && !spans.is_empty() {
            break;
        }
        if i > 0 {
            spans.push(Span::styled(" \u{00b7} ", Style::new().fg(t.dim)));
        }
        spans.push(Span::styled(
            *k,
            Style::new().fg(t.accent).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(format!(" {v}"), Style::new().fg(t.dim)));
        total = need;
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
    // v14.2: clear the popup rect first (Clear resets symbols + styles) so
    // dashboard glyphs cannot bleed through the overlay; the fill block and
    // the panel's own bg style then paint the solid theme interior.
    f.render_widget(Clear, popup);
    f.render_widget(Block::default().style(Style::new().bg(t.bg)), popup);
    let keys = [
        ("Tab / S-Tab", "switch instance"),
        ("1-4", "switch tabs (Requests/Slots/Hardware/Logs)"),
        ("w", "logs: warnings-only (in Logs tab)"),
        ("/", "filter requests by text"),
        ("u", "unload or load model"),
        ("x", "evict conversation cache"),
        ("b", "open instance URL in browser"),
        ("Space", "freeze rendering (keeps collecting)"),
        ("r", "force refresh"),
        ("t", "cycle theme"),
        ("?", "toggle this help"),
        ("q / ^C", "quit"),
    ];
    let mut lines: Vec<Line> = vec![Line::from(Span::styled(
        " basalt-tui keys ",
        Style::new()
            .fg(t.bg)
            .bg(t.accent)
            .add_modifier(Modifier::BOLD),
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
        format!(" instances: {} · theme: {}", app.instances.len(), t.name),
        Style::new().fg(t.dim),
    )));
    f.render_widget(
        widgets::panel("Help", Style::new().fg(t.accent), Style::new().fg(t.accent))
            // v14.2: carry the bg on the panel itself so the interior stays
            // solid t.bg regardless of block-render ordering (Block::render
            // patches self.style over the whole area).
            .style(Style::new().bg(t.bg))
            .title_alignment(ratatui::layout::Alignment::Center),
        popup,
    );
    f.render_widget(
        Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: true }),
        inner(popup),
    );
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
                Style::new()
                    .fg(t.bg)
                    .bg(t.accent)
                    .add_modifier(Modifier::BOLD),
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
                    .map(crate::format::percent)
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
        "q/^C quit · Tab instance · 1-4 tabs · / filter · ? help",
        Style::new().fg(t.dim),
    )));
    f.render_widget(
        Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: true }),
        area,
    );
}
