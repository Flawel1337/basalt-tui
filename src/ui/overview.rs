//! Hero strip (v2 row 1): DECODE / PREFILL tok/s + fine-grained history
//! graphs (btop gpu-totals style, recent-max scaled), EXPERTS % bar
//! (VRAM/PCIe/RAM split), GPU compact (temp/power/util history graph).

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

    render_metric(
        "DECODE",
        &format!("{} tok/s", format::tok_s(inst.decode_tps)),
        &app.rings.decode.values(),
        inst.live_state.as_deref().unwrap_or("\u{2014}").to_string(),
        cols[0],
        f,
        t,
        &val,
    );
    render_metric(
        "PREFILL",
        &format!("{} tok/s", format::tok_s(inst.prefill_tps)),
        &app.rings.prefill.values(),
        format!("live: {}", inst.live_state.as_deref().unwrap_or("\u{2014}")),
        cols[1],
        f,
        t,
        &val,
    );
    render_experts(inst, cols[2], f, t, &val);
    render_gpu_compact(app, inst, cols[3], f, t);
}

/// One tok/s metric tile: value, fine-grained history graph, sub-line.
/// v3: the graph replaces the solid fill bar — ramp chars scaled to a
/// recent-max horizon with a small `max NNN` label, so height encodes the
/// rate and a fully filled moment still reads as shape.
#[allow(clippy::too_many_arguments)]
fn render_metric(
    title: &'static str,
    value: &str,
    series: &[f64],
    sub: String,
    area: Rect,
    f: &mut Frame,
    t: &Theme,
    val: &Style,
) {
    f.render_widget(
        widgets::panel(title, Style::new().fg(t.panel), Style::new().fg(t.accent)),
        area,
    );
    let inner = crate::ui::inner(area);
    f.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                value.to_string(),
                val.add_modifier(Modifier::BOLD),
            )),
            widgets::history_graph_line(
                series,
                inner.width as usize,
                Style::new().fg(t.spark),
                Style::new().fg(t.dim),
            ),
            Line::from(Span::styled(sub, Style::new().fg(t.dim))),
        ]),
        inner,
    );
}

/// EXPERTS tile: headline share + bar, then the VRAM/PCIe/RAM split.
fn render_experts(
    inst: &crate::state::Instance,
    area: Rect,
    f: &mut Frame,
    t: &Theme,
    val: &Style,
) {
    f.render_widget(
        widgets::panel("EXPERTS", Style::new().fg(t.panel), Style::new().fg(t.warn)),
        area,
    );
    let inner = crate::ui::inner(area);
    let mut lines = Vec::new();
    match &inst.experts {
        Some(e) => {
            let bar_w = (inner.width as usize).saturating_sub(14).max(4);
            lines.push(Line::from(Span::styled(
                format!("VRAM {}", format::pct(e.vram.unwrap_or(0.0))),
                val.add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                widgets::bar_str(e.vram.unwrap_or(0.0), bar_w, false),
                Style::new().fg(t.warn),
            )));
            let mut split = Vec::new();
            if let Some(x) = e.pcie {
                split.push(format!("PCIe {}", format::pct(x)));
            }
            if let Some(x) = e.ram {
                split.push(format!("RAM {}", format::pct(x)));
            }
            if split.is_empty() {
                split.push("split pending...".into());
            }
            lines.push(Line::from(Span::styled(
                split.join("  "),
                Style::new().fg(t.dim),
            )));
        }
        None => lines.push(Line::from(Span::styled(
            "expert data pending...",
            Style::new().fg(t.dim),
        ))),
    }
    f.render_widget(Paragraph::new(lines), inner);
}

/// GPU compact tile: first GPU's temp/power/util + util sparkline.
fn render_gpu_compact(
    app: &App,
    inst: &crate::state::Instance,
    area: Rect,
    f: &mut Frame,
    t: &Theme,
) {
    f.render_widget(
        widgets::panel("GPU", Style::new().fg(t.panel), Style::new().fg(t.accent2)),
        area,
    );
    let inner = crate::ui::inner(area);
    let Some(g) = inst.gpus.first() else {
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "GPU data pending...",
                Style::new().fg(t.dim),
            ))),
            inner,
        );
        return;
    };
    // v7: shared unit formatters (tight: `NN°C`, `N / NW`); the value
    // group mirrors the hardware GPU0 grammar — percent, temp, power —
    // so the tight values fit the tile without a `util` label.
    let util = g
        .util
        .map(format::percent)
        .unwrap_or_else(|| "\u{2014}".into());
    f.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                Span::styled(
                    format!("GPU{} ", g.index),
                    Style::new().fg(t.accent2).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!(
                        "{}  {}  {}",
                        util,
                        format::temp(g.temp),
                        format::power(g.power, g.power_limit)
                    ),
                    Style::new().fg(t.fg),
                ),
            ]),
            widgets::history_graph_line(
                &app.rings.gpu_util.values(),
                inner.width as usize,
                Style::new().fg(t.spark),
                Style::new().fg(t.dim),
            ),
            Line::from(Span::styled(
                if g.throttle.is_empty() {
                    "no throttle".to_string()
                } else {
                    format!("throttle: {}", g.throttle)
                },
                if g.throttle.is_empty() {
                    Style::new().fg(t.dim)
                } else {
                    Style::new().fg(t.bad)
                },
            )),
        ]),
        inner,
    );
}
