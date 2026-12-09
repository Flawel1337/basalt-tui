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

    // v6 vertical fill: RECENT REQUESTS is the flexible filler zone — it
    // grows to consume every leftover row (floor: 8 table rows, ceiling:
    // all 12 ring requests); the fixed zones keep their v5 minimums, with
    // SLOTS|HARDWARE and LOGS compressible on tight terminals. Surplus
    // beyond the requests ceiling grows the EXPERTS MAP grid first, then
    // the SLOTS|HARDWARE row. Totals + footer stay bottom-anchored right
    // below the content, so the dead band between them is gone.
    //
    // Logs panel height when open: a quarter of the screen, clamped; at
    // tight heights (<=35 rows) a fifth keeps room for the hardware
    // section's merged rows.
    let logs_h = if app.view == View::Logs {
        if root.height <= 35 {
            (root.height / 5).clamp(5, 12)
        } else {
            (root.height / 4).clamp(5, 12)
        }
    } else {
        0
    };
    // v5 minimums for the fixed zones.
    let header_h = 1u16;
    let hero = 4u16;
    // v7: the SLOTS|HARDWARE zone budgets the hardware panel at ~8 rows
    // (title + 4 merged gauge rows + conditional PCIe headroom); SLOTS
    // shares the zone (title + table header + slot rows). The freed rows
    // flow to the RECENT REQUESTS filler (v6 rule).
    let mut slots_hw = 8u16;
    // v11: the EXPERTS MAP grid adapts to the available height (min 3,
    // max 8 rows); the vertical-fill growth below raises it towards the
    // cap on tall terminals. The inline legend strip (shown when the
    // inner width is >= 60) adds one row to the map zone.
    let legend_rows = if root.width >= experts_map::LEGEND_MIN_INNER + 2 {
        1
    } else {
        0
    };
    let mut map_grid = 3usize;
    let mut logs_h = logs_h;
    // v6: the EXPERTS MAP keeps its width-based grid rows at normal
    // terminal heights (>= 28 rows); only ultra-tight terminals squeeze
    // the grid (the tight branch floors it at 1 row).
    let totals_h = 1u16;
    let footer_h = 1u16;

    let fixed: u16 = header_h
        + hero
        + slots_hw
        + (map_grid as u16 + 3 + legend_rows)
        + logs_h
        + totals_h
        + footer_h;
    // RECENT REQUESTS filler budget: leftover space after the fixed zones
    // take their v5 minimums (i32 — tight terminals can overshoot).
    let budget = root.height as i32 - fixed as i32;
    // Requests zone targets: floor 8 table rows (zone 11 = border + table
    // header + 8 data rows), ceiling all 12 ring requests (zone 15).
    let (requests_floor, requests_ceiling) = (11i32, 15i32);
    let requests;
    if budget >= requests_ceiling {
        // Very tall terminal: requests capped at all 12 rows; surplus grows
        // the EXPERTS MAP grid first (up to +6 rows), then SLOTS|HARDWARE.
        requests = requests_ceiling as u16;
        let surplus = budget - requests_ceiling;
        // Grow the map grid towards the 8-row cap first, then SLOTS|HARDWARE.
        let map_extra = surplus.min(8 - map_grid as i32).max(0);
        map_grid += map_extra as usize;
        slots_hw += (surplus - map_extra) as u16;
    } else if budget >= requests_floor {
        // Mid terminal: requests takes the leftover as-is (fixed zones stay
        // at their v5 minimums).
        requests = budget as u16;
    } else {
        // Tight terminal: squeeze the compressible fixed zones while
        // requests keeps its 8-table-row floor — SLOTS|HARDWARE first
        // (v7 floor 8 at every height: title + 4 merged gauge rows +
        // conditional PCIe headroom, no separate history section), then
        // the logs (floor 5: three log lines + panel chrome). The hero
        // (bordered tiles: title + value + history graph + bottom
        // border = 4 rows) and the map grid (width-based rows) keep
        // their v5 minimums — the requests filler absorbs the deficit.
        // Anything still unfunded comes out of the requests zone
        // (ultra-tight last resort).
        let slots_floor = 8;
        let mut deficit = requests_floor - budget;
        let take = deficit.min((slots_hw - slots_floor) as i32);
        slots_hw -= take as u16;
        deficit -= take;
        let take = deficit.min(logs_h.saturating_sub(5) as i32);
        logs_h -= take as u16;
        deficit -= take;
        requests = (requests_floor - deficit).max(2) as u16;
    }
    let chunks = Layout::vertical([
        Constraint::Length(header_h),
        Constraint::Length(hero),
        Constraint::Length(slots_hw),
        // EXPERTS MAP: grid rows + inline legend strip (when wide) +
        // caption line + border.
        Constraint::Length(map_grid as u16 + 3 + legend_rows),
        Constraint::Length(requests),
        Constraint::Length(logs_h),
        Constraint::Length(totals_h),
        Constraint::Length(footer_h),
    ])
    .split(root);

    header(app, chunks[0], f, t);
    overview::render_hero(app, chunks[1], f, t);
    render_slots_hardware(app, chunks[2], f, t, root.height);
    experts_map::render(app, chunks[3], f, t);
    requests::render(app, chunks[4], f, t);
    // The logs chunk always exists (Length(logs_h), 0 when closed), so the
    // totals/footer indices never shift with the `l` toggle.
    if app.view == View::Logs {
        logs::render(app, chunks[5], f, t);
    }
    totals(app, chunks[6], f, t);
    footer(app, chunks[7], f, t);

    if app.help {
        help(app, root, f, t);
    }
}

/// Row 2: SLOTS | HARDWARE side by side (>=100 cols) or stacked (<100).
fn render_slots_hardware(app: &App, area: Rect, f: &mut Frame, t: &Theme, term_height: u16) {
    if area.width >= 100 {
        let cols = Layout::horizontal([Constraint::Min(0), Constraint::Min(0)]).split(area);
        slots::render(app, cols[0], f, t);
        hardware::render(app, cols[1], f, t, term_height);
    } else {
        let rows = Layout::vertical([Constraint::Min(0), Constraint::Min(0)]).split(area);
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
            Style::new()
                .fg(t.bg)
                .bg(t.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(
                " — {} — {} ",
                inst.name,
                inst.model.as_deref().unwrap_or("...")
            ),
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
        ("^C", "quit"),
    ];
    let mut spans = Vec::new();
    for (i, (k, v)) in parts.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" \u{00b7} ", Style::new().fg(t.dim)));
        }
        spans.push(Span::styled(
            *k,
            Style::new().fg(t.accent).add_modifier(Modifier::BOLD),
        ));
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
    // v14.2: clear the popup rect first (Clear resets symbols + styles) so
    // dashboard glyphs cannot bleed through the overlay; the fill block and
    // the panel's own bg style then paint the solid theme interior.
    f.render_widget(Clear, popup);
    f.render_widget(Block::default().style(Style::new().bg(t.bg)), popup);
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
        "q/^C quit · Tab instance · l logs · / filter · ? help",
        Style::new().fg(t.dim),
    )));
    f.render_widget(
        Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: true }),
        area,
    );
}
