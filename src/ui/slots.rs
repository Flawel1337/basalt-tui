//! Slots view: per-slot panels (tok/s, ctx fill, drafting, expert split).

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::format;
use crate::state::App;
use crate::ui::theme::Theme;
use crate::ui::widgets;
use serde_json::Value;

pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let inst = app.active_instance();
    let Some(arr) = inst.slots.as_ref().and_then(|v| v.as_array()) else {
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "Waiting for /slots data...",
                Style::new().fg(t.dim),
            ))),
            area,
        );
        return;
    };
    let n = arr.len().clamp(1, 6);
    let chunks = Layout::horizontal(
        std::iter::repeat_n(Constraint::Min(0), n).collect::<Vec<_>>(),
    )
    .split(area);
    for (i, slot) in arr.iter().enumerate().take(chunks.len()) {
        render_slot(slot, chunks[i], f, t, i);
    }
}

fn render_slot(slot: &Value, area: Rect, f: &mut Frame, t: &Theme, idx: usize) {
    let id = slot.get("id").and_then(|x| x.as_i64()).unwrap_or(idx as i64);
    let state = slot
        .get("state")
        .and_then(|x| x.as_str())
        .unwrap_or("\u{2014}");
    let tok_s = slot.get("tok_s").and_then(|x| x.as_f64()).unwrap_or(0.0);
    f.render_widget(
        widgets::panel(
            format!("Slot {id}"),
            Style::new().fg(t.panel),
            Style::new().fg(t.accent),
        ),
        area,
    );
    let inner = crate::ui::inner(area);

    let mut lines = vec![Line::from(vec![
        Span::styled(format!("{state}  "), Style::new().fg(t.fg)),
        Span::styled(
            format!("{} tok/s", format::tok_s(Some(tok_s))),
            Style::new().fg(t.accent2),
        ),
    ])];

    // Context fill.
    let ctx_used = slot.get("ctx_used").and_then(|x| x.as_f64()).unwrap_or(0.0);
    let n_ctx = slot.get("n_ctx").and_then(|x| x.as_f64()).unwrap_or(0.0);
    let frac = if n_ctx > 0.0 { ctx_used / n_ctx } else { 0.0 };
    let bar_w = (inner.width as usize).saturating_sub(12);
    lines.push(Line::from(Span::styled(
        format!(
            "CTX {}/{}  {}",
            ctx_used as i64,
            n_ctx as i64,
            widgets::bar_str(frac, bar_w, false)
        ),
        Style::new().fg(t.warn),
    )));

    // Drafting acceptance.
    let offered = slot.get("drafts_offered").and_then(|x| x.as_i64()).unwrap_or(0);
    let accepted = slot.get("drafts_accepted").and_then(|x| x.as_i64()).unwrap_or(0);
    if offered > 0 {
        lines.push(Line::from(Span::styled(
            format!(
                "draft acc {}  ({}/{})",
                format::pct(accepted as f64 / offered as f64),
                accepted,
                offered
            ),
            Style::new().fg(t.fg),
        )));
    }

    // Expert-lookup split.
    if let Some(hit) = slot.get("hit") {
        let mut parts = Vec::new();
        for (label, key) in [("VRAM", "vram"), ("peer", "peer"), ("RAM", "cpu")] {
            if let Some(x) = hit.get(key).and_then(|x| x.as_f64()) {
                parts.push(format!("{label} {}", format::pct(x)));
            }
        }
        if !parts.is_empty() {
            lines.push(Line::from(Span::styled(
                parts.join("  "),
                Style::new().fg(t.dim),
            )));
        }
        if let Some(ls) = hit.get("lookups_s").and_then(|x| x.as_f64()) {
            lines.push(Line::from(Span::styled(
                format!("lookups/s {ls:.0}"),
                Style::new().fg(t.dim),
            )));
        }
    }

    f.render_widget(Paragraph::new(lines), inner);
}
