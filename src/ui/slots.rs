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
    // v10 fluid grid: sN(3) | state(8) | fluid meter (inner - 27, min 10,
    // bracketed) | fixed right reservation 16 = gap(2) + ctx label(4) +
    // value band(10 right-aligned). Tier: inner < 37 drops the ctx
    // reservation (meter = inner - 11, min 10); the stats line carries
    // the pct item and stays indented to the meter start at every width.
    let inner_w = inner.width as usize;
    let show_ctx = inner_w >= 37;
    let meter_w = if show_ctx {
        inner_w.saturating_sub(27).max(10)
    } else {
        inner_w.saturating_sub(11).max(10)
    };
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
                Style::new()
                    .fg(t.accent)
                    .add_modifier(ratatui::style::Modifier::BOLD),
            ),
            Span::styled(format!("{state:<8}"), Style::new().fg(t.fg)),
            // bracketed bar: fluid width = fill + 2 brackets.
            Span::styled(
                widgets::bar_str(frac, meter_w - 2, true),
                Style::new().fg(t.warn),
            ),
        ];
        if show_ctx {
            // v10: 2-space gap, then the fixed right reservation block.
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
        let offered = slot
            .get("drafts_offered")
            .and_then(|x| x.as_i64())
            .unwrap_or(0);
        let accepted = slot
            .get("drafts_accepted")
            .and_then(|x| x.as_i64())
            .unwrap_or(0);
        let hit = slot.get("hit");
        if offered > 0 || hit.is_some() {
            let mut sub = Vec::new();
            if offered > 0 {
                sub.push(format!(
                    "draft {}",
                    format::pct(accepted as f64 / offered as f64)
                ));
            }
            // v10: the ctx fill percent moved here from row 1, as the
            // item after draft.
            sub.push(format::pct(frac));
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
                // v10: stats indent to the meter start column (11).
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
