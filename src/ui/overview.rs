//! Pinned hero strip: the always-on overview. Four tiles — DECODE /
//! PREFILL tok/s + fine-grained history graphs (btop gpu-totals style,
//! recent-max scaled), EXPERTS % VRAM bar, GPU compact (temp/power/
//! util + sparkline). Three rows per tile, no panel borders: the strip
//! never changes across tabs and never scrolls away.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::format;
use crate::state::App;
use crate::ui::theme::Theme;
use crate::ui::widgets;

/// Pinned hero strip: four equal tiles, three rows each (label chip +
/// value / history graph or meter bar / dim sub-line).
pub fn render_hero(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let cols = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Min(0),
        Constraint::Min(0),
        Constraint::Min(0),
    ])
    .split(area);
    let inst = app.active_instance();
    let on = inst.conn == crate::state::ConnState::Live;
    let val = if on {
        Style::new().fg(t.fg)
    } else {
        Style::new().fg(t.dim)
    };

    // DECODE — tok/s + sparkline + activity state.
    hero_tile(
        f,
        cols[0],
        t,
        "DECODE",
        t.accent,
        &format!("{} tok/s", format::tok_s(inst.decode_tps)),
        Some(widgets::history_graph_line(
            &app.rings.decode.values(),
            cols[0].width as usize,
            Style::new().fg(t.spark),
            Style::new().fg(t.dim),
        )),
        inst.live_state.as_deref().unwrap_or("\u{2014}"),
        &val,
    );
    // PREFILL — tok/s + sparkline + last model.
    hero_tile(
        f,
        cols[1],
        t,
        "PREFILL",
        t.accent2,
        &format!("{} tok/s", format::tok_s(inst.prefill_tps)),
        Some(widgets::history_graph_line(
            &app.rings.prefill.values(),
            cols[1].width as usize,
            Style::new().fg(t.spark),
            Style::new().fg(t.dim),
        )),
        &format!("last: {}", inst.model.as_deref().unwrap_or("\u{2014}")),
        &val,
    );
    // EXPERTS — % in VRAM + meter bar + PCIe/RAM split.
    let (experts_value, experts_graph, experts_sub) = match &inst.experts {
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
            (
                format!("VRAM {}", format::pct(e.vram.unwrap_or(0.0))),
                widgets::bar_str(e.vram.unwrap_or(0.0), cols[2].width as usize, false),
                split.join("  "),
            )
        }
        None => (
            // The chip carries the "EXPERTS" label; keep the pending
            // value short so it never wraps in the narrowest tile.
            "pending...".to_string(),
            String::new(),
            String::new(),
        ),
    };
    let experts_graph = if experts_graph.is_empty() {
        None
    } else {
        Some(Line::from(Span::styled(
            experts_graph,
            Style::new().fg(t.warn),
        )))
    };
    hero_tile(
        f,
        cols[2],
        t,
        "EXPERTS",
        t.warn,
        &experts_value,
        experts_graph,
        &experts_sub,
        &val,
    );
    // GPU — °C / W / util% + sparkline; throttle note as the sub-line.
    let (gpu_value, gpu_graph, gpu_sub) = match inst.gpus.first() {
        None => (
            "data pending...".to_string(),
            None,
            String::new(),
        ),
        Some(g) => {
            let util = g
                .util
                .map(format::percent)
                .unwrap_or_else(|| "\u{2014}".into());
            (
                // The chip carries the "GPU" label; the value keeps the
                // spec grammar: util% + °C + W (index lives in the
                // Hardware tab's full panel).
                format!(
                    "{} {} {}",
                    util,
                    format::temp(g.temp),
                    format::power(g.power, g.power_limit),
                ),
                Some(widgets::history_graph_line(
                    &app.rings.gpu_util.values(),
                    cols[3].width as usize,
                    Style::new().fg(t.spark),
                    Style::new().fg(t.dim),
                )),
                if g.throttle.is_empty() {
                    "no throttle".to_string()
                } else {
                    format!("throttle: {}", g.throttle)
                },
            )
        }
    };
    hero_tile(
        f,
        cols[3],
        t,
        "GPU",
        t.accent2,
        &gpu_value,
        gpu_graph,
        &gpu_sub,
        &val,
    );
}

/// One hero tile in three rows: label chip + value, history graph (or
/// meter bar), dim sub-line. No panel borders — the pinned strip stays
/// compact so the content band keeps the remaining height.
#[allow(clippy::too_many_arguments)]
fn hero_tile(
    f: &mut Frame,
    area: Rect,
    t: &Theme,
    label: &'static str,
    label_color: Color,
    value: &str,
    graph: Option<Line<'static>>,
    sub: &str,
    val: &Style,
) {
    let mut lines = vec![Line::from(vec![
        Span::styled(
            format!(" {label} "),
            Style::new()
                .fg(t.bg)
                .bg(label_color)
                .add_modifier(Modifier::BOLD),
        ),
        // The chip's trailing space separates label from value; no
        // extra leading space keeps the pair inside narrow tiles.
        Span::styled(value.to_string(), val.add_modifier(Modifier::BOLD)),
    ])];
    if let Some(g) = graph {
        lines.push(g);
    }
    if !sub.is_empty() {
        lines.push(Line::from(Span::styled(
            sub.to_string(),
            Style::new().fg(t.dim),
        )));
    }
    f.render_widget(Paragraph::new(lines), area);
}