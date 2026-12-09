//! SLOTS panel (v2 row 2, left): one dense line per slot — state, context
//! fill bar, draft acceptance, expert lookups.

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::format;
use crate::state::App;
use crate::ui::theme::Theme;
use crate::ui::widgets;

pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    f.render_widget(
        widgets::panel("SLOTS", Style::new().fg(t.panel), Style::new().fg(t.accent)),
        area,
    );
    let inner = crate::ui::inner(area);
    let inst = app.active_instance();
    let Some(arr) = inst.slots.as_ref().and_then(|v| v.as_array()) else {
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "Waiting for /slots data...",
                Style::new().fg(t.dim),
            ))),
            inner,
        );
        return;
    };
    // v9 fixed grid: sN(3) | state(8) | meter(20, bracketed) | pct(7,
    // right-aligned) | gap(2) | ctx label(4) | ctx value(10-wide
    // right-aligned band). Narrow tiers drop ctx first (<56 inner cols),
    // then pct (<38 = the no-ctx row width); surviving column starts stay
    // constant.
    let inner_w = inner.width as usize;
    let show_pct = inner_w >= 38;
    let show_ctx = inner_w >= 56;
    let mut lines: Vec<Line> = Vec::new();
    for (i, slot) in arr.iter().enumerate().take(inner.height as usize) {
        let id = slot.get("id").and_then(|x| x.as_i64()).unwrap_or(i as i64);
        let state = slot
            .get("state")
            .and_then(|x| x.as_str())
            .unwrap_or("\u{2014}");
        let ctx_used = slot.get("ctx_used").and_then(|x| x.as_f64()).unwrap_or(0.0);
        let n_ctx = slot.get("n_ctx").and_then(|x| x.as_f64()).unwrap_or(0.0);
        let frac = if n_ctx > 0.0 { ctx_used / n_ctx } else { 0.0 };
        let mut spans = vec![
            Span::styled(
                format!("s{id:<2}"),
                Style::new().fg(t.accent).add_modifier(ratatui::style::Modifier::BOLD),
            ),
            Span::styled(format!("{state:<8}"), Style::new().fg(t.fg)),
            // bracketed bar: width 18 fill + 2 brackets = 20 total.
            Span::styled(widgets::bar_str(frac, 18, true), Style::new().fg(t.warn)),
        ];
        if show_pct {
            spans.push(Span::styled(
                format!("{:>7}", format::pct(frac)),
                Style::new().fg(t.fg),
            ));
        }
        if show_ctx {
            // v9.2: 2-space separator between the pct band and the ctx label.
            spans.push(Span::raw("  "));
            spans.push(Span::styled("ctx ".to_string(), Style::new().fg(t.dim)));
            spans.push(Span::styled(
                format!(
                    "{:>10}",
                    format!(
                        "{}/{}",
                        format::compact_count(ctx_used),
                        format::compact_count(n_ctx)
                    )
                ),
                Style::new().fg(t.dim),
            ));
        }
        // Draft acceptance + expert lookups on a continuation line.
        let offered = slot.get("drafts_offered").and_then(|x| x.as_i64()).unwrap_or(0);
        let accepted = slot.get("drafts_accepted").and_then(|x| x.as_i64()).unwrap_or(0);
        let hit = slot.get("hit");
        if offered > 0 || hit.is_some() {
            let mut sub = Vec::new();
            if offered > 0 {
                sub.push(format!(
                    "draft {}",
                    format::pct(accepted as f64 / offered as f64)
                ));
            }
            if let Some(hit) = hit {
                for (label, key) in [("VRAM", "vram"), ("PCIe", "peer"), ("RAM", "cpu")] {
                    if let Some(x) = hit.get(key).and_then(|x| x.as_f64()) {
                        sub.push(format!("{label} {}", format::pct(x)));
                    }
                }
                if let Some(ls) = hit.get("lookups_s").and_then(|x| x.as_f64()) {
                    sub.push(format!("look/s {ls:.0}"));
                }
            }
            lines.push(Line::from(spans));
            lines.push(Line::from(Span::styled(
                // v9: stats indent to the meter start column (11).
                format!("{:11}{}", "", sub.join(" · ")),
                Style::new().fg(t.dim),
            )));
        } else {
            lines.push(Line::from(spans));
        }
    }
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "No slots reported.",
            Style::new().fg(t.dim),
        )));
    }
    f.render_widget(Paragraph::new(lines), inner);
}
