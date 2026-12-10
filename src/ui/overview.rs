//! Pinned hero strip: the always-on overview. Four tiles — DECODE /
//! PREFILL tok/s (accent values), EXPERTS count, GPU temperature — each
//! composed per the mockup: dim uppercase label, prominent value + dim
//! unit, sub-line, coloured sparkline. Four rows per tile, no panel
//! borders: the strip never changes across tabs and never scrolls away.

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
    // r15: DECODE/PREFILL tok/s values ride the accent colour so they
    // dominate the dim label/unit (hero_tile adds the bold itself).
    let val_accent = if on {
        Style::new().fg(t.good)
    } else {
        Style::new().fg(t.dim)
    };

    // DECODE — tok/s value + activity sub-line + sparkline (r15: no
    // pinned tag; the activity sub-line is colour-coded by state).
    let decode_sub = inst.live_state.as_deref().unwrap_or("\u{2014}").to_string();
    let decode_active = inst
        .live_state
        .as_deref()
        .map(|s| {
            let s = s.to_lowercase();
            s.contains("generat") || s.contains("run") || s.contains("active") || s.contains("busy")
        })
        .unwrap_or(false);
    let decode_sub_style = if decode_active {
        Style::new().fg(t.good)
    } else {
        Style::new().fg(t.dim)
    };
    hero_tile(
        f,
        cols[0],
        t,
        "DECODE",
        &format::tok_s(inst.decode_tps),
        "tok/s",
        (decode_sub, decode_sub_style),
        Some(widgets::sparkline_line(
            &app.rings.decode.values(),
            Style::new().fg(t.spark),
        )),
        None,
        &val_accent,
    );
    // PREFILL — tok/s value + sparkline (r15: accent value; the
    // `last: {model}` sub-line is gone — model name not needed here).
    hero_tile(
        f,
        cols[2],
        t,
        "PREFILL",
        &format::tok_s(inst.prefill_tps),
        "tok/s",
        (String::new(), Style::new()),
        Some(widgets::sparkline_line(
            &app.rings.prefill.values(),
            Style::new().fg(t.spark),
        )),
        None,
        &val_accent,
    );
    // EXPERTS — expert COUNT value (r15: `resident/total`, e.g.
    // `28/30`) + VRAM % / PCIe / RAM split sub-line + ember sparkline
    // (mockup `.spark.ember`).
    let experts_value = match (inst.expert_resident, inst.expert_total) {
        (Some(r), Some(t)) => format!("{r}/{t}"),
        _ => "pending...".to_string(),
    };
    let mut experts_split = Vec::new();
    if let Some(e) = &inst.experts {
        if let Some(x) = e.vram {
            experts_split.push(format!("VRAM {}", format::pct(x)));
        }
        if let Some(x) = e.pcie {
            experts_split.push(format!("PCIe {}", format::pct(x)));
        }
        if let Some(x) = e.ram {
            experts_split.push(format!("RAM {}", format::pct(x)));
        }
    }
    if experts_split.is_empty() {
        experts_split.push("awaiting data".to_string());
    }
    let experts_sub = experts_split.join("  ");
    hero_tile(
        f,
        cols[4],
        t,
        "EXPERTS",
        &experts_value,
        "experts",
        (experts_sub, Style::new().fg(t.dim)),
        Some(widgets::sparkline_line(
            &app.rings.vram_util.values(),
            Style::new().fg(t.ember),
        )),
        None,
        &val,
    );
    // GPU — temperature value + VRAM / power / util sub-line + util
    // sparkline in the temp colour (mockup's inline `--temp` spark);
    // r15: the tile owns the hardware VRAM segment (Experts owns the
    // count); the throttle note replaces the sub-line when a throttle
    // is active.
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
                        "{} \u{00b7} {} \u{00b7} {}",
                        format::mem(g.mem_used, g.mem_total),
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
        (gpu_sub, Style::new().fg(t.dim)),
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
/// label (with an optional right-aligned tag), prominent value + dim
/// unit, sub-line (own style), coloured sparkline. No panel borders —
/// the pinned strip stays compact so the content band keeps the
/// remaining height.
#[allow(clippy::too_many_arguments)]
fn hero_tile(
    f: &mut Frame,
    area: Rect,
    t: &Theme,
    label: &'static str,
    value: &str,
    unit: &str,
    sub: (String, Style),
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
    // Row 3: sub-line in its own style — always emitted (an empty sub
    // keeps the four-row composition so the sparkline stays aligned
    // across tiles).
    let (sub, sub_style) = sub;
    lines.push(Line::from(Span::styled(format!(" {sub}"), sub_style)));
    // Row 4: sparkline (dropped when the ring has no samples yet).
    if let Some(spark) = spark {
        lines.push(spark);
    }
    f.render_widget(Paragraph::new(lines), area);
}
