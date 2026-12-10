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
pub fn draw(app: &mut App, f: &mut Frame) {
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
        Constraint::Length(4), // pinned hero strip (label/value/sub/spark)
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
fn render_content(app: &mut App, area: Rect, f: &mut Frame, t: &Theme) {
    match app.view {
        View::Requests => requests::render(app, area, f, t),
        View::Slots => slots::render(app, area, f, t),
        View::Hardware => {
            // Hardware tab (r11 mockup composition, r13 data fixes):
            // full-width GPU panel (flexes), CPU + Memory side panels
            // (1-col gutter), experts mosaic below. The side band fits
            // the tallest side panel (Memory: head + used/swap meters
            // + stats = 6 inner rows); the mosaic floor (8) keeps
            // border + head-sub + legend + caption + a 3-row grid.
            let map_h = (area.height / 3).clamp(8, 12).min((area.height / 2).max(4));
            let split = Layout::vertical([
                Constraint::Min(0),
                Constraint::Length(9),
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

/// Tab bar (mockup `.tabbar`): the four drill-down tabs with digit
/// prefixes (matching the `1`–`4` keys); the active tab is highlighted
/// (accent + bold + underline — the mockup's accent border-bottom), the
/// rest stay dim. Badges ride only where the data exists in state and
/// the tab earns one: the Logs warn/error count (mockup `.warnbadge`
/// pill); Requests (r6 owner feedback), Slots (no mockup badge) and
/// Hardware (r10 owner directive — calm tab bar) stay badge-free. The
/// right edge carries the dimmer quick-hint pair, dropped first on
/// narrow rows.
fn render_tab_bar(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let warns = app
        .filtered_log_lines()
        .iter()
        .filter(|l| {
            matches!(
                l.get("lvl").and_then(|v| v.as_str()),
                Some("warn") | Some("warning") | Some("error")
            )
        })
        .count();
    // Per-tab badge: (text, is_warning) — only where state has data.
    // r6: Requests carries no count badge (owner feedback); r10:
    // Hardware is badge-free too (owner directive — calm tab bar);
    // only Logs keeps a data-driven badge (the warn/error count).
    let badges: [(Option<String>, bool); 4] = [
        (None, false), // Requests: badge-free per r6 owner feedback.
        (None, false), // Slots: no badge in the mockup.
        (None, false), // Hardware: badge-free per r10 owner directive.
        ((warns > 0).then(|| format!("{warns}\u{26a0}")), true),
    ];
    let mut spans = Vec::new();
    let mut used = 0usize;
    for (i, v) in View::ALL.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ", Style::new()));
            used += 2;
        }
        let active = *v == app.view;
        let fg = if active { t.accent } else { t.dim };
        let mut label_style = Style::new().fg(fg);
        if active {
            label_style = label_style.add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
        }
        let label = format!(" {} {} ", i + 1, v.label());
        used += label.chars().count();
        spans.push(Span::styled(label, label_style));
        if let (Some(b), is_warn) = (&badges[i].0, badges[i].1) {
            // Pill badge (mockup `.n` / `.warnbadge`): tab-coloured —
            // warn-yellow for the warning pill — on the dimmer chip bg.
            let badge_fg = if is_warn { t.warn } else { fg };
            let badge = format!(" {b} ");
            used += badge.chars().count();
            spans.push(Span::styled(badge, Style::new().fg(badge_fg).bg(t.dimmer)));
        }
    }
    // Right-aligned quick hints (mockup `.tabbar .right`), dimmer; they
    // drop in order (refresh first) when the row is narrow.
    let hints = ["freeze: Space", "refresh: r"];
    let hint_w: usize = hints.iter().map(|h| h.chars().count()).sum::<usize>() + 2;
    if area.width as usize >= used + hint_w + 2 {
        spans.push(Span::styled(
            " ".repeat(area.width as usize - used - hint_w),
            Style::new(),
        ));
        for (i, h) in hints.iter().enumerate() {
            if i > 0 {
                spans.push(Span::styled("  ", Style::new().fg(t.dimmer)));
            }
            spans.push(Span::styled(*h, Style::new().fg(t.dimmer)));
        }
    }
    f.render_widget(
        Paragraph::new(Line::from(spans)).block(Block::default().style(Style::new().bg(t.bar))),
        area,
    );
}

/// Connection-state label wording shared by the title bar and the
/// compact fallback (`[LIVE]`-style brackets are added by the caller).
fn conn_label(conn: ConnState) -> &'static str {
    match conn {
        ConnState::Live => "LIVE",
        ConnState::Offline => "OFFLINE",
        ConnState::Unauthorized => "UNAUTH",
        ConnState::Unknown => "...",
    }
}

/// Title bar (mockup `.titlebar`): brand left — `● basalt-tui` in
/// accent bold plus a dim `· <instance>` suffix — and the endpoint with
/// its bracketed connection state right, on the darker `bar` band.
/// Identity only; server stats live on the dedicated stats row below.
/// The connection state rides the `[LIVE]`-style label's colour
/// (r15: bracketed state text replaces the status dot); multi-instance
/// setups append `· <name> <dot>` pairs to the right meta, which
/// tail-truncate first on narrow rows.
fn title_bar(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let inst = app.active_instance();
    let state_color = match inst.conn {
        ConnState::Live => t.good,
        ConnState::Offline => t.bad,
        ConnState::Unauthorized => t.warn,
        ConnState::Unknown => t.dim,
    };
    // Left: accent brand + dim instance suffix (mockup `.brand` + `.mut`).
    let brand = "\u{25cf} basalt-tui";
    let suffix = format!(" \u{00b7} {}", inst.name);
    let left_w = brand.chars().count() + suffix.chars().count();
    // Right: endpoint + bracketed state (mockup `.meta` + r15 `[LIVE]`);
    // the other instances' name+dot pairs append after the endpoint and
    // drop first (tail-truncated) when the row is narrow.
    let mut meta = inst.url.to_string();
    if app.instances.len() > 1 {
        for (i, other) in app.instances.iter().enumerate() {
            if i == app.active {
                continue;
            }
            let odot = if other.conn == ConnState::Live {
                "\u{25cf}"
            } else {
                "\u{25cb}"
            };
            meta.push_str(&format!(" \u{00b7} {} {odot}", other.name));
        }
    }
    let width = area.width as usize;
    // Reserve " [<state>]" after the meta so the bracketed state label
    // never clips (space + brackets + label).
    let state_w = conn_label(inst.conn).chars().count() + 3;
    let meta_avail = width.saturating_sub(left_w + state_w);
    let meta: String = meta.chars().take(meta_avail).collect();
    let gap = width
        .saturating_sub(left_w + meta.chars().count() + state_w)
        .max(1);
    let spans = vec![
        Span::styled(
            brand,
            Style::new().fg(t.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(suffix, Style::new().fg(t.dim)),
        Span::styled(" ".repeat(gap), Style::new()),
        Span::styled(meta, Style::new().fg(t.dim)),
        Span::styled(
            format!(" [{}]", conn_label(inst.conn)),
            Style::new().fg(state_color).add_modifier(Modifier::BOLD),
        ),
    ];
    f.render_widget(
        Paragraph::new(Line::from(spans)).block(Block::default().style(Style::new().bg(t.bar))),
        area,
    );
}

/// Server-stats row: dim, right-aligned, directly beneath the title row.
/// Lifetime totals render as segments (`N req · … prompt ·
/// … cache · up …`); when the row is too narrow the oldest (leftmost)
/// segments drop first — graceful truncation, never a hard clip. A
/// transient status or instance detail wins when present; the frozen
/// marker prefixes whatever the row carries. (r15: the idle/generating
/// state prefix is gone — activity lives on the DECODE hero tile.)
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
        // r15: lifetime totals only — the idle/generating state prefix
        // moved to the DECODE hero tile (colour-coded activity sub).
        let segments = [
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

/// Footer keymap strip (mockup `.footer`): accent key + dim description
/// pairs separated by dimmer dots, on the darker `bar` band. Hints drop
/// in priority order until the row fits the area; the help overlay (`?`)
/// carries the full list.
fn footer(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    // Mockup order; priority drops from the tail on narrow rows. r13:
    // the Logs tab carries a scroll hint (the stream scrolls like the
    // requests table); every other tab keeps the base keymap.
    let mut hints: Vec<(&str, &str)> = vec![("1-4", "view"), ("Tab", "instance")];
    if app.view == View::Logs {
        hints.push(("\u{2191}\u{2193} PgUp/PgDn", "scroll"));
    }
    hints.extend(vec![
        ("u", "unload/load"),
        ("x", "evict"),
        ("b", "browser"),
        ("Space", "freeze"),
        ("?", "help"),
        ("q", "quit"),
    ]);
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
            spans.push(Span::styled(" \u{00b7} ", Style::new().fg(t.dimmer)));
        }
        spans.push(Span::styled(
            *k,
            Style::new().fg(t.accent).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(format!(" {v}"), Style::new().fg(t.dim)));
        total = need;
    }
    f.render_widget(
        Paragraph::new(Line::from(spans)).block(Block::default().style(Style::new().bg(t.bar))),
        area,
    );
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
        ("\u{2191}\u{2193} PgUp/PgDn", "scroll requests / logs list"),
        ("Home / End", "requests + logs: top / bottom"),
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
    let badge = conn_label(inst.conn);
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
