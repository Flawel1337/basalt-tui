//! SLOTS tab: compact, content-sized slot cards in a grid that adapts to
//! the live slot count, anchored at the TOP of the band; the fixed
//! "Slot summary" panel is anchored at the BOTTOM of the band with
//! flexible whitespace between (no vertical stretching). Every card has
//! a FIXED 4-row structure — all fields always render, with
//! placeholders ("—", "idle", "0") when a value is absent, so the layout
//! never shifts between polls.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::format;
use crate::state::App;
use crate::ui::theme::Theme;
use crate::ui::widgets;

/// Max cards per grid row — the grid adapts down for fewer slots
/// (2 slots → 2 cards side by side, never a forced 2×2).
const MAX_COLS: usize = 4;
/// Fixed card height: 4 content rows + 2 border rows. Cards are
/// content-sized and never stretch to the band.
const CARD_H: u16 = 6;
/// Gutter between cards and between the grid and summary bands.
const GUTTER: u16 = 1;
/// Fixed summary panel height: 3 content rows + 2 border rows.
const SUMMARY_H: u16 = 5;

pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let inst = app.active_instance();
    let slots: Vec<&serde_json::Value> = inst
        .slots
        .as_ref()
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().take(8).collect())
        .unwrap_or_default();
    // Grid band anchored at the top, a flexible Min(0) whitespace band in
    // the middle, and the summary panel anchored at the band BOTTOM —
    // cards never stretch to fill the terminal.
    let n = slots.len();
    let rows = if n == 0 {
        1
    } else {
        n.div_ceil(n.min(MAX_COLS))
    };
    let grid_h = (rows as u16) * CARD_H + ((rows - 1) as u16) * GUTTER;
    let bands = Layout::vertical([
        Constraint::Length(grid_h),
        Constraint::Min(0),
        Constraint::Length(SUMMARY_H),
    ])
    .split(area);
    if n == 0 {
        let placeholder = if inst.slots.is_none() {
            "Waiting for /slots data..."
        } else {
            "No slots reported."
        };
        f.render_widget(
            widgets::panel(
                "KV cache slots",
                Style::new().fg(t.panel),
                Style::new().fg(t.accent),
            ),
            bands[0],
        );
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!(" {placeholder}"),
                Style::new().fg(t.dim),
            ))),
            crate::ui::inner(bands[0]),
        );
    } else {
        render_cards(&slots, bands[0], f, t);
    }
    render_summary(if n == 0 { None } else { Some(&slots) }, bands[2], f, t);
}

/// Card grid: `cols = min(n, 4)`, `rows = ceil(n / cols)`, 1-col gutters;
/// every card is exactly `CARD_H` tall (fixed, content-sized) and the grid
/// is top-aligned within the band.
fn render_cards(slots: &[&serde_json::Value], area: Rect, f: &mut Frame, t: &Theme) {
    let n = slots.len();
    let cols = n.min(MAX_COLS);
    let card_w = area
        .width
        .saturating_sub((cols as u16 - 1) * GUTTER)
        .div_ceil(cols as u16);
    for (i, slot) in slots.iter().enumerate() {
        let (r, c) = (i / cols, i % cols);
        let card = Rect {
            x: area.x + (c as u16) * (card_w + GUTTER),
            y: area.y + (r as u16) * (CARD_H + GUTTER),
            width: card_w.min(area.x + area.width - (area.x + (c as u16) * (card_w + GUTTER))),
            height: CARD_H.min(area.y + area.height - (area.y + (r as u16) * (CARD_H + GUTTER))),
        };
        render_card(slot, card, f, t);
    }
}

/// One slot card with a FIXED 4-row structure — every row always renders
/// (placeholders when a value is absent), so the layout never shifts as
/// slot state changes between polls:
///   1. ctx size (left) + status pill (right, flush at the inner edge)
///   2. fluid ctx meter spanning the full inner width
///   3. used/total tokens + labelled used % (left) + generations (right, flush)
///   4. resident-expert hit breakdown
fn render_card(slot: &serde_json::Value, area: Rect, f: &mut Frame, t: &Theme) {
    let id = slot.get("id").and_then(|x| x.as_i64()).unwrap_or(0);
    // Missing state falls back to the "idle" placeholder, never dropped.
    let state = slot.get("state").and_then(|x| x.as_str()).unwrap_or("idle");
    let (glyph, st_color) = match state {
        s if s.contains("load") || s.contains("active") || s.contains("run") => {
            ("\u{25cf}", t.accent)
        }
        s if s.contains("frozen") => ("\u{2744}", t.temp),
        _ => ("\u{25cb}", t.dim),
    };
    f.render_widget(
        widgets::panel(
            format!("slot-{id}"),
            Style::new().fg(t.panel),
            Style::new().fg(st_color).add_modifier(Modifier::BOLD),
        ),
        area,
    );
    let inner = crate::ui::inner(area);
    let w = inner.width as usize;
    let ctx_used = slot.get("ctx_used").and_then(|x| x.as_f64()).unwrap_or(0.0);
    let n_ctx = slot.get("n_ctx").and_then(|x| x.as_f64()).unwrap_or(0.0);
    let frac = if n_ctx > 0.0 { ctx_used / n_ctx } else { 0.0 };
    let offered = slot
        .get("drafts_offered")
        .and_then(|x| x.as_i64())
        .unwrap_or(0);
    let accepted = slot
        .get("drafts_accepted")
        .and_then(|x| x.as_i64())
        .unwrap_or(0);

    // Row 1: true two-column layout — ctx size in the left column,
    // status pill right-aligned in the right column so it ends FLUSH at
    // the card's inner right edge. The pad is computed from the
    // DISPLAYED widths (leading indent included), so the pill's flush
    // edge never shifts with the status-text length (IDLE vs DECODING).
    let ctx_label = format!("ctx {}", format::compact_count(n_ctx));
    let pill = format!("{glyph} {}", state.to_uppercase());
    let ctx_col = ctx_label.chars().count() + 1; // " ctx ..."
    let pad1 = w.saturating_sub(ctx_col + pill.chars().count());
    // Row 2: the ctx meter spans the FULL inner width — no trailing bare
    // number to clip at the card edge; the used % is labelled in the
    // token row below.
    let bar = widgets::bar_str(frac, w.saturating_sub(3), true);
    // Row 3: used/total tokens + labelled ctx-used % (left) and
    // generations (right); "gen 0" placeholder when draft stats are
    // unreported.
    let used_text = format!(
        " {} / {} tok \u{00b7} {} used",
        format::compact_count(ctx_used),
        format::compact_count(n_ctx),
        format::pct(frac)
    );
    let gen_text = if offered > 0 {
        format!(
            "gen {} {}",
            accepted,
            format::pct(accepted as f64 / offered as f64)
        )
    } else {
        "gen 0".to_string()
    };
    // Right-aligned from the DISPLAYED widths (no decorative trailing
    // space): the right-alignment field spans the REMAINING inner width
    // (text included), so the gen block ends FLUSH at the card's inner
    // right edge.
    let pad2 = w.saturating_sub(used_text.chars().count());
    // Row 4: resident-expert hit breakdown; "experts —" placeholder when
    // no hit data is reported.
    let mut detail = Vec::new();
    if let Some(hit) = slot.get("hit") {
        for (label, key) in [("VRAM", "vram"), ("PCIe", "peer"), ("RAM", "cpu")] {
            if let Some(x) = hit.get(key).and_then(|x| x.as_f64()) {
                detail.push(format!("{label} {}", format::pct(x)));
            }
        }
    }
    let detail_text = if detail.is_empty() {
        "experts \u{2014}".to_string()
    } else {
        format!("experts {}", detail.join(" \u{00b7} "))
    };
    let lines = vec![
        Line::from(vec![
            Span::styled(format!(" {ctx_label}"), Style::new().fg(t.dim)),
            Span::styled(
                format!("{}{pill}", " ".repeat(pad1)),
                Style::new().fg(st_color).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(format!(" {bar}"), Style::new().fg(t.warn))),
        Line::from(vec![
            Span::styled(used_text, Style::new().fg(t.fg)),
            Span::styled(format!("{gen_text:>pad2$}"), Style::new().fg(t.dim)),
        ]),
        Line::from(Span::styled(
            format!(" {detail_text}"),
            Style::new().fg(t.dim),
        )),
    ];
    f.render_widget(Paragraph::new(lines), inner);
}

/// Slot summary panel (fixed height): ctx capacity + in-use, state counts,
/// and the aggregate expert-hit rate (placeholder when unreported).
fn render_summary(slots: Option<&Vec<&serde_json::Value>>, area: Rect, f: &mut Frame, t: &Theme) {
    f.render_widget(
        widgets::panel(
            "Slot summary",
            Style::new().fg(t.panel),
            Style::new().fg(t.accent),
        ),
        area,
    );
    let inner = crate::ui::inner(area);
    let mut lines: Vec<Line> = Vec::new();
    match slots {
        Some(slots) => {
            let cap: f64 = slots
                .iter()
                .map(|s| s.get("n_ctx").and_then(|x| x.as_f64()).unwrap_or(0.0))
                .sum();
            let used: f64 = slots
                .iter()
                .map(|s| s.get("ctx_used").and_then(|x| x.as_f64()).unwrap_or(0.0))
                .sum();
            let pct = if cap > 0.0 { used / cap } else { 0.0 };
            let mut active = 0usize;
            let mut idle = 0usize;
            let mut frozen = 0usize;
            for s in slots.iter() {
                let state = s.get("state").and_then(|x| x.as_str()).unwrap_or("idle");
                if state.contains("load") || state.contains("active") || state.contains("run") {
                    active += 1;
                } else if state.contains("frozen") {
                    frozen += 1;
                } else {
                    idle += 1;
                }
            }
            lines.push(Line::from(Span::styled(
                format!(
                    " capacity {} tok \u{00b7} in use {} ({})",
                    format::compact_count(cap),
                    format::compact_count(used),
                    format::pct(pct)
                ),
                Style::new().fg(t.dim),
            )));
            lines.push(Line::from(Span::styled(
                format!(
                    " active {} \u{00b7} idle {} \u{00b7} frozen {}",
                    active, idle, frozen
                ),
                Style::new().fg(t.fg),
            )));
            // Aggregate expert-hit rate across slots that report it.
            let mut vram_sum = 0.0f64;
            let mut vram_n = 0usize;
            for s in slots.iter() {
                if let Some(x) = s
                    .get("hit")
                    .and_then(|h| h.get("vram"))
                    .and_then(|x| x.as_f64())
                {
                    vram_sum += x;
                    vram_n += 1;
                }
            }
            lines.push(Line::from(Span::styled(
                if vram_n > 0 {
                    format!(" experts VRAM {}", format::pct(vram_sum / vram_n as f64))
                } else {
                    " experts \u{2014}".to_string()
                },
                Style::new().fg(t.ember),
            )));
        }
        None => lines.push(Line::from(Span::styled(
            " waiting for /slots data...",
            Style::new().fg(t.dim),
        ))),
    }
    f.render_widget(Paragraph::new(lines), inner);
}
