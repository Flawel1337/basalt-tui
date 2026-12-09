//! Pinned hero strip: the always-on overview. Four tiles — DECODE /
//! PREFILL tok/s, EXPERTS % VRAM, GPU temperature — each composed per
//! the mockup: dim uppercase label, prominent value + dim unit, dim
//! sub-line, coloured sparkline. Four rows per tile, no panel borders:
//! the strip never changes across tabs and never scrolls away.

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

/// Pinned hero strip: four equal tiles split by dimmer vertical rules
/// (mockup `.hero-tile` border-right), four rows each — label /
/// value+unit / sub-line / sparkline. No panel borders: the pinned
/// strip stays compact so the content band keeps the remaining height.
pub fn render_hero(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let cols = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(1), // rule
        Constraint::Min(0),
        Constraint::Length(1), // rule
        Constraint::Min(0),
        Constraint::Length(1), // rule
        Constraint::Min(0),
    ])
    .split(area);
    let inst = app.active_instance();
    let on = inst.conn == crate::state::ConnState::Live;
    // Value emphasis: full fg when live, dim while offline/pending.
    let val = if on {
        Style::new().fg(t.fg)
    } else {
        Style::new().fg(t.dim)
    };

    // DECODE — tok/s value + activity sub-line + sparkline; "pinned" tag.
    hero_tile(
        f,
        cols[0],
        t,
        "DECODE",
        &format::tok_s(inst.decode_tps),
        "tok/s",
        inst.live_state.as_deref().unwrap_or("\u{2014}").to_string(),
        Some(widgets::sparkline_line(
            &app.rings.decode.values(),
            Style::new().fg(t.spark),
        )),
        Some("pinned"),
        &val,
    );
    // PREFILL — tok/s value + last-model sub-line + sparkline.
    hero_tile(
        f,
        cols[2],
        t,
        "PREFILL",
        &format::tok_s(inst.prefill_tps),
        "tok/s",
        format!("last: {}", inst.model.as_deref().unwrap_or("\u{2014}")),
        Some(widgets::sparkline_line(
            &app.rings.prefill.values(),
            Style::new().fg(t.spark),
        )),
        None,
        &val,
    );
    // EXPERTS — % VRAM value + PCIe/RAM split sub-line + ember
    // sparkline (mockup `.spark.ember`).
    let (experts_value, experts_sub) = match &inst.experts {
        Some(e) => {
            let mut split = Vec::new();
            if let Some(x) = e.pcie {
                split.push(format!("PCIe {}", format::pct(x)));
            }
            if let Some(x) = e.ram {
                split.push(format!("RAM {}", format::pct(x)));
            }
            if split.is_empty() {
                split.push("split pending...".to_string());
            }
            (format::pct(e.vram.unwrap_or(0.0)), split.join("  "))
        }
        None => ("pending...".to_string(), "awaiting data".to_string()),
    };
    hero_tile(
        f,
        cols[4],
        t,
        "EXPERTS",
        &experts_value,
        "VRAM",
        experts_sub,
        Some(widgets::sparkline_line(
            &app.rings.vram_util.values(),
            Style::new().fg(t.ember),
        )),
        None,
        &val,
    );
    // GPU — temperature value + power/util sub-line + util sparkline in
    // the temp colour (mockup's inline `--temp` spark); the throttle
    // note replaces the sub-line when a throttle is active.
    let (gpu_value, gpu_sub) = match inst.gpus.first() {
        None => ("pending...".to_string(), "awaiting data".to_string()),
        Some(g) => {
            let util = g
                .util
                .map(format::percent)
                .unwrap_or_else(|| "\u{2014}".into());
            (
                format::temp(g.temp),
                if g.throttle.is_empty() {
                    format!(
                        "{} \u{00b7} {} util",
                        format::power(g.power, g.power_limit),
                        util
                    )
                } else {
                    format!("throttle: {}", g.throttle)
                },
            )
        }
    };
    hero_tile(
        f,
        cols[6],
        t,
        "GPU",
        &gpu_value,
        "",
        gpu_sub,
        Some(widgets::sparkline_line(
            &app.rings.gpu_util.values(),
            Style::new().fg(t.temp),
        )),
        None,
        &val,
    );
    // Dimmer vertical rules between the tiles (mockup border-right).
    for rule in [&cols[1], &cols[3], &cols[5]] {
        f.render_widget(
            Paragraph::new(
                (0..rule.height)
                    .map(|_| Line::from(Span::styled("\u{2502}", Style::new().fg(t.dimmer))))
                    .collect::<Vec<_>>(),
            ),
            *rule,
        );
    }
}

/// One hero tile in four rows — the mockup composition: dim uppercase
/// label (with an optional right-aligned tag, e.g. "pinned"), prominent
/// value + dim unit, dim sub-line, coloured sparkline. No panel
/// borders — the pinned strip stays compact so the content band keeps
/// the remaining height.
#[allow(clippy::too_many_arguments)]
fn hero_tile(
    f: &mut Frame,
    area: Rect,
    t: &Theme,
    label: &'static str,
    value: &str,
    unit: &str,
    sub: String,
    spark: Option<Line<'static>>,
    tag: Option<&str>,
    val: &Style,
) {
    let w = area.width as usize;
    // Row 1: dim label; the optional tag rides the right edge.
    let mut row1 = vec![Span::styled(format!(" {label}"), Style::new().fg(t.dim))];
    if let Some(tag) = tag {
        let tag = tag.to_uppercase();
        let pad = w
            .saturating_sub(1 + label.chars().count() + 1 + tag.chars().count() + 1)
            .max(1);
        row1.push(Span::styled(
            format!("{}{}", " ".repeat(pad), tag),
            Style::new().fg(t.dimmer),
        ));
    }
    // Row 2: prominent value + dim unit (empty unit => value only, e.g.
    // the GPU temperature string carries its own degree mark).
    let mut row2 = vec![Span::styled(
        format!(" {value}"),
        val.add_modifier(Modifier::BOLD),
    )];
    if !unit.is_empty() {
        row2.push(Span::styled(format!(" {unit}"), Style::new().fg(t.dim)));
    }
    let mut lines = vec![Line::from(row1), Line::from(row2)];
    // Row 3: dim sub-line (dropped when there is no data to show).
    if !sub.is_empty() {
        lines.push(Line::from(Span::styled(
            format!(" {sub}"),
            Style::new().fg(t.dim),
        )));
    }
    // Row 4: sparkline (dropped when the ring has no samples yet).
    if let Some(spark) = spark {
        lines.push(spark);
    }
    f.render_widget(Paragraph::new(lines), area);
}
