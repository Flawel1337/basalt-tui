//! Overview: hero row (decode / prefill / experts), GPU strip, recent
//! requests mini table, totals strip.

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

pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let chunks = Layout::vertical([
        Constraint::Length(5), // hero row
        Constraint::Length(3), // GPU strip
        Constraint::Min(3),    // recent requests
        Constraint::Length(1), // totals strip
    ])
    .split(area);

    render_hero(app, chunks[0], f, t);
    render_gpu(app, chunks[1], f, t);
    render_recent(app, chunks[2], f, t);
    render_totals(app, chunks[3], f, t);
}

fn live(app: &App) -> bool {
    app.active_instance().conn == crate::state::ConnState::Live
}

fn render_hero(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let chunks = Layout::horizontal([
        Constraint::Percentage(30),
        Constraint::Percentage(30),
        Constraint::Percentage(40),
    ])
    .split(area);
    let inst = app.active_instance();
    let on = live(app);
    let val_style = if on { Style::new().fg(t.fg) } else { Style::new().fg(t.dim) };

    // DECODE
    f.render_widget(
        widgets::panel(
            "DECODE",
            Style::new().fg(t.panel),
            Style::new().fg(t.accent),
        ),
        chunks[0],
    );
    let inner = crate::ui::inner(chunks[0]);
    f.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                format!("{} tok/s", format::tok_s(inst.decode_tps)),
                val_style.add_modifier(ratatui::style::Modifier::BOLD),
            )),
            widgets::sparkline_line(
                &app.rings.decode.values(),
                Style::new().fg(t.spark),
            ),
        ]),
        inner,
    );

    // PREFILL
    f.render_widget(
        widgets::panel(
            "PREFILL",
            Style::new().fg(t.panel),
            Style::new().fg(t.accent2),
        ),
        chunks[1],
    );
    let inner = crate::ui::inner(chunks[1]);
    f.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                format!("{} tok/s", format::tok_s(inst.prefill_tps)),
                val_style.add_modifier(ratatui::style::Modifier::BOLD),
            )),
            widgets::sparkline_line(
                &app.rings.prefill.values(),
                Style::new().fg(t.spark),
            ),
        ]),
        inner,
    );

    // EXPERTS (VRAM / PCIe / RAM split)
    f.render_widget(
        widgets::panel(
            "EXPERTS",
            Style::new().fg(t.panel),
            Style::new().fg(t.warn),
        ),
        chunks[2],
    );
    let inner = crate::ui::inner(chunks[2]);
    let mut lines = Vec::new();
    match &inst.experts {
        Some(e) => {
            let bar_w = inner.width.saturating_sub(14) as usize;
            lines.push(Line::from(Span::styled(
                format!("VRAM {}", format::pct(e.vram.unwrap_or(0.0))),
                val_style.add_modifier(ratatui::style::Modifier::BOLD),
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
            if !split.is_empty() {
                lines.push(Line::from(Span::styled(
                    split.join("  "),
                    Style::new().fg(t.dim),
                )));
            }
        }
        None => lines.push(Line::from(Span::styled(
            "expert data pending...",
            Style::new().fg(t.dim),
        ))),
    }
    f.render_widget(Paragraph::new(lines), inner);
}

fn render_gpu(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let inst = app.active_instance();
    f.render_widget(
        widgets::panel(
            "GPU",
            Style::new().fg(t.panel),
            Style::new().fg(t.accent),
        ),
        area,
    );
    let inner = crate::ui::inner(area);
    if inst.gpus.is_empty() {
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "GPU data pending...",
                Style::new().fg(t.dim),
            ))),
            inner,
        );
        return;
    }
    let mut lines = Vec::new();
    for g in &inst.gpus {
        let power = match (g.power, g.power_limit) {
            (Some(p), Some(l)) => format!("{:.0}W/{:.0}W", p, l),
            (Some(p), None) => format!("{:.0}W", p),
            _ => "\u{2014}".to_string(),
        };
        let util = g
            .util
            .map(|u| format!("util {:.0}%", u))
            .unwrap_or_else(|| "util \u{2014}".into());
        lines.push(Line::from(vec![
            Span::styled(
                format!("GPU{} ", g.index),
                Style::new().fg(t.accent).add_modifier(ratatui::style::Modifier::BOLD),
            ),
            Span::styled(
                format!(
                    "{}C  {}  {}  ",
                    g.temp.map(|x| format!("{x:.0}")).unwrap_or("\u{2014}".into()),
                    power,
                    util
                ),
                Style::new().fg(t.fg),
            ),
            Span::styled(
                widgets::sparkline_str(&app.rings.gpu_util.values()),
                Style::new().fg(t.spark),
            ),
        ]));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

fn render_recent(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    f.render_widget(
        widgets::panel(
            "Recent requests",
            Style::new().fg(t.panel),
            Style::new().fg(t.accent2),
        ),
        area,
    );
    let inner = crate::ui::inner(area);
    let inst = app.active_instance();
    let rows: Vec<Vec<String>> = inst
        .requests
        .iter()
        .take(6)
        .map(|r| {
            vec![
                format::clock(r.time),
                r.id.clone(),
                r.slot.map(|s| format!("s{s}")).unwrap_or_else(|| "-".into()),
                r.path.clone(),
                r.output_tokens
                    .map(format::count)
                    .unwrap_or_else(|| "-".into()),
                format::tok_s(r.decode_tok_s),
                r.duration_s
                    .map(format::duration)
                    .unwrap_or_else(|| "-".into()),
            ]
        })
        .collect();
    let fixed = 8 + 8 + 4 + 8 + 8 + 7 + 6; // columns + gaps
    let endpoint_w = (inner.width as usize).saturating_sub(fixed + 2).max(6);
    let table = widgets::make_table(
        &["TIME", "ID", "SLOT", "ENDPOINT", "OUT", "TOK/S", "DUR"],
        rows,
        &[8, 8, 4, endpoint_w, 8, 8, 7],
        Style::new().fg(t.dim),
    );
    f.render_widget(table, inner);
}

fn render_totals(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let inst = app.active_instance();
    let mut spans = vec![Span::styled(
        format!(
            "{}  ",
            inst.live_state.as_deref().unwrap_or("\u{2014}")
        ),
        Style::new().fg(t.accent),
    )];
    if let Some(tot) = &inst.totals {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        spans.push(Span::styled(
            format!(
                "{} req · {} prompt · {} cache-written · up {}",
                format::tok_s(Some(tot.requests as f64)),
                format::tok_s(Some(tot.prompt as f64)),
                format::tok_s(Some(tot.written as f64)),
                format::duration(now.saturating_sub(tot.since) as f64),
            ),
            Style::new().fg(t.fg),
        ));
    } else {
        spans.push(Span::styled(
            "totals pending...",
            Style::new().fg(t.dim),
        ));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}
