//! SLOTS tab: per-slot cards (name + status, fluid ctx meter,
//! used/total tokens, generations, resident-expert hints) in a grid
//! that adapts to the live slot count, above a "Slot summary" panel.
//! 1-col gutters between cards; the grid flexes, the summary is fixed.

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

pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    // Grid band (flexes) + summary band (fixed 5 rows).
    let bands = Layout::vertical([Constraint::Min(0), Constraint::Length(5)]).split(area);
    let inst = app.active_instance();
    let Some(arr) = inst.slots.as_ref().and_then(|v| v.as_array()) else {
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "Waiting for /slots data...",
                Style::new().fg(t.dim),
            ))),
            crate::ui::inner(bands[0]),
        );
        render_summary(None, bands[1], f, t);
        return;
    };
    let slots: Vec<&serde_json::Value> = arr.iter().take(8).collect();
    if slots.is_empty() {
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "No slots reported.",
                Style::new().fg(t.dim),
            ))),
            crate::ui::inner(bands[0]),
        );
        render_summary(None, bands[1], f, t);
        return;
    }
    render_cards(&slots, bands[0], f, t);
    render_summary(Some(&slots), bands[1], f, t);
}

/// Card grid: `cols = min(n, 4)`, `rows = ceil(n / cols)`, 1-col gutters;
/// cards stretch to fill the band and their content is vertically centred
/// (no top-aligned dead space at any height).
fn render_cards(slots: &[&serde_json::Value], area: Rect, f: &mut Frame, t: &Theme) {
    let n = slots.len();
    let cols = n.min(MAX_COLS);
    let rows = n.div_ceil(cols);
    let gutter = 1u16;
    let card_w = area
        .width
        .saturating_sub((cols as u16 - 1) * gutter)
        .div_ceil(cols as u16);
    let card_h = area
        .height
        .saturating_sub((rows as u16 - 1) * gutter)
        .div_ceil(rows as u16);
    for (i, slot) in slots.iter().enumerate() {
        let (r, c) = (i / cols, i % cols);
        let card = Rect {
            x: area.x + (c as u16) * (card_w + gutter),
            y: area.y + (r as u16) * (card_h + gutter),
            width: card_w.min(area.x + area.width - (area.x + (c as u16) * (card_w + gutter))),
            height: card_h.min(area.y + area.height - (area.y + (r as u16) * (card_h + gutter))),
        };
        render_card(slot, card, f, t);
    }
}

/// One slot card: status line, fluid ctx meter + pct, used/total tokens
/// + generations, and a detail line (draft acceptance / expert hits).
fn render_card(slot: &serde_json::Value, area: Rect, f: &mut Frame, t: &Theme) {
    let id = slot.get("id").and_then(|x| x.as_i64()).unwrap_or(0);
    let state = slot
        .get("state")
        .and_then(|x| x.as_str())
        .unwrap_or("\u{2014}");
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
    let hit = slot.get("hit");

    // Content rows (4): status, meter, ctx tokens, detail. Vertically
    // centred in tall cards.
    let status_text = format!(" {glyph} {state}");
    let ctx_text = format!("ctx {}", format::compact_count(n_ctx));
    let pad1 = (inner.width as usize).saturating_sub(status_text.chars().count());
    let used_text = format!(
        " {} / {} tok",
        format::compact_count(ctx_used),
        format::compact_count(n_ctx)
    );
    let gen_text = if offered > 0 {
        format!(
            "gen {} {}",
            accepted,
            format::pct(accepted as f64 / offered as f64)
        )
    } else {
        "\u{2014}".to_string()
    };
    let pad2 = (inner.width as usize).saturating_sub(used_text.chars().count());
    let mut lines: Vec<Line> = vec![
        Line::from(vec![
            Span::styled(status_text, Style::new().fg(st_color)),
            Span::styled(format!("{ctx_text:>pad1$}"), Style::new().fg(t.dim)),
        ]),
        Line::from(vec![
            Span::styled(
                format!(
                    " {}",
                    widgets::bar_str(frac, inner.width.saturating_sub(7) as usize, true)
                ),
                Style::new().fg(t.warn),
            ),
            Span::styled(format!(" {:>3}", format::pct(frac)), Style::new().fg(t.fg)),
        ]),
        Line::from(vec![
            Span::styled(used_text, Style::new().fg(t.fg)),
            Span::styled(format!("{gen_text:>pad2$}"), Style::new().fg(t.dim)),
        ]),
    ];
    // Detail line: expert-hit breakdown when reported.
    let mut detail = Vec::new();
    if let Some(hit) = hit {
        for (label, key) in [("VRAM", "vram"), ("PCIe", "peer"), ("RAM", "cpu")] {
            if let Some(x) = hit.get(key).and_then(|x| x.as_f64()) {
                detail.push(format!("{label} {}", format::pct(x)));
            }
        }
    }
    lines.push(Line::from(Span::styled(
        if detail.is_empty() {
            " \u{2014}".to_string()
        } else {
            format!(" {}", detail.join(" \u{00b7} "))
        },
        Style::new().fg(t.dim),
    )));

    // Vertically centre: offset when the card is taller than the content.
    let y_off = inner
        .height
        .saturating_sub(lines.len() as u16)
        .div_ceil(2)
        .min(inner.height);
    let padded_area = Rect {
        x: inner.x,
        y: inner.y + y_off,
        width: inner.width,
        height: inner.height.saturating_sub(y_off),
    };
    f.render_widget(Paragraph::new(lines), padded_area);
}

/// Slot summary panel: ctx capacity + in-use, state counts, and the
/// aggregate expert-hit rate (when reported).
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
