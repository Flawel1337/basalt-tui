//! EXPERTS MAP (v2.1, v3 glyph modes): full-width row between the
//! SLOTS|HARDWARE row and RECENT REQUESTS. TUI mirror of the web
//! dashboard's hex expert map.
//!
//! One char per sampled expert, row-major. Glyph mode (config
//! `map_glyphs`): hex — `⬢` ember (lookup <1 s) / `⬡` otherwise, echoing
//! the web map; blocks — v2 tier symbols (`█ ▓ ▒ ░` = vram/peer/ram/ssd).
//! Color brightness = routed lookups within `window_s` (4 quartile
//! shades) except ember cells, which use the ember accent. Stride-samples
//! evenly when there are more experts than cells; caption reports
//! "{shown} of {total} shown".

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::state::App;
use crate::ui::theme::Theme;
use crate::ui::widgets::{self, MapGlyphs};

/// Grid rows: 2-3 normally, shrunk to 1 when the logs panel is open or
/// width < 100 cols.
pub fn rows_for(logs_open: bool, width: u16) -> usize {
    if logs_open || width < 100 {
        1
    } else if width >= 130 {
        3
    } else {
        2
    }
}

/// v6: grid rows for a map panel of a given zone height. The vertical-fill
/// layout budgets the panel as `grid rows + merged caption/legend line +
/// top/bottom border`, so the grid takes every zone row beyond the caption
/// line and borders — shrinking on tight terminals and growing with the
/// tall-terminal surplus the requests ceiling leaves over, clamped to
/// 1..=8 so very tall terminals stay readable.
pub fn grid_rows(zone_height: u16) -> usize {
    (zone_height.saturating_sub(3) as usize).clamp(1, 8)
}

/// Base color per tier.
fn tier_base(t: &Theme, tier: i64) -> (u8, u8, u8) {
    match tier {
        0 => rgb(t.good),    // vram
        1 => rgb(t.accent2), // peer
        2 => rgb(t.warn),    // ram
        _ => rgb(t.panel),   // ssd
    }
}

fn rgb(c: Color) -> (u8, u8, u8) {
    match c {
        Color::Rgb(r, g, b) => (r, g, b),
        _ => (0x80, 0x80, 0x80),
    }
}

/// Brightness multipliers for the 4 quartile shades.
const SHADES: [f64; 4] = [0.45, 0.65, 0.85, 1.0];

/// Quartile shade level (0..=3) from a routed count.
fn shade_level(value: f64, thresholds: &[f64; 3]) -> usize {
    thresholds
        .iter()
        .filter(|&&t| value >= t)
        .count()
        .min(3)
}

fn shade(base: (u8, u8, u8), level: usize) -> Color {
    let m = SHADES[level.min(3)];
    Color::Rgb(
        ((base.0 as f64) * m).round() as u8,
        ((base.1 as f64) * m).round() as u8,
        ((base.2 as f64) * m).round() as u8,
    )
}

pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    // v6: grid rows adapt to the zone height the vertical-fill layout
    // gave the panel (base rows + surplus on tall terminals).
    let rows = grid_rows(area.height);
    f.render_widget(
        widgets::panel(
            "EXPERTS MAP",
            Style::new().fg(t.panel),
            Style::new().fg(t.accent),
        ),
        area,
    );
    let inner = crate::ui::inner(area);
    let glyphs = app.map_glyphs;
    let mut lines: Vec<Line> = Vec::new();
    let Some(m) = app.active_instance().experts_map.as_ref() else {
        // Caption-only panel: no experts sampled yet. v5: caption +
        // legend merged onto one line.
        lines.push(Line::from(Span::styled(
            "no sampled experts yet...",
            Style::new().fg(t.dim),
        )));
        let mut caption = Line::from(vec![
            Span::styled("0 of 0 shown", Style::new().fg(t.dim)),
            Span::styled("  \u{00b7}  ", Style::new().fg(t.dim)),
        ]);
        let legend = legend_line(t, glyphs);
        caption.spans.extend(legend.spans);
        lines.push(caption);
        f.render_widget(Paragraph::new(lines), inner);
        return;
    };

    let inner_w = inner.width as usize;
    let cells = inner_w * rows;
    let n = m.tier.len();
    // Even stride sampling when there are more experts than cells.
    let stride = if n > cells && cells > 0 { n.div_ceil(cells) } else { 1 };
    let shown = if n == 0 { 0 } else { n.div_ceil(stride).min(cells) };
    let total = m.total.max(n as u64);

    // Brightness quartiles from the routed counts.
    let mut sorted: Vec<f64> = m
        .routed
        .iter()
        .cloned()
        .filter(|x| x.is_finite())
        .collect();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let q = |p: f64| -> f64 {
        if sorted.is_empty() {
            0.0
        } else {
            let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
            sorted[idx]
        }
    };
    let thresholds = [q(0.25), q(0.5), q(0.75)];

    if n == 0 {
        lines.push(Line::from(Span::styled(
            "no sampled experts yet...",
            Style::new().fg(t.dim),
        )));
    } else {
        for r in 0..rows {
            let mut spans = Vec::with_capacity(inner_w);
            let mut x = 0usize;
            let mut idx = r * inner_w;
            while x < inner_w {
                let e = idx * stride;
                if e >= n {
                    break;
                }
                let tier = m.tier[e];
                let routed = m.routed.get(e).copied().unwrap_or(0.0);
                let recent = m.recent.get(e).copied().unwrap_or(0.0);
                let color = if recent < 1.0 {
                    t.ember
                } else {
                    shade(tier_base(t, tier), shade_level(routed, &thresholds))
                };
                spans.push(Span::styled(
                    glyphs.glyph(tier, recent < 1.0).to_string(),
                    Style::new().fg(color),
                ));
                x += 1;
                idx += 1;
            }
            while x < inner_w {
                spans.push(Span::styled(" ", Style::new()));
                x += 1;
            }
            lines.push(Line::from(spans));
        }
    }
    // v5: caption + legend merged onto one line so the panel fits tighter
    // terminals (the hardware section keeps Min(16) rows).
    lines.push(Line::from(vec![
        Span::styled(
            format!("{shown} of {total} shown"),
            Style::new().fg(t.dim),
        ),
        Span::styled("  \u{00b7}  ", Style::new().fg(t.dim)),
    ]));
    // Legend spans appended to the same line.
    let legend = legend_line(t, glyphs);
    if let Some(last) = lines.last_mut() {
        last.spans.extend(legend.spans);
    }
    f.render_widget(Paragraph::new(lines), inner);
}

/// Legend/caption line mirroring the web hex map encoding; glyph marks
/// match the active glyph mode.
fn legend_line(t: &Theme, glyphs: MapGlyphs) -> Line<'static> {
    match glyphs {
        MapGlyphs::Hex => Line::from(vec![
            Span::styled(
                "\u{2b22} ember (lookup <1s)  ",
                Style::new().fg(t.ember),
            ),
            Span::styled(
                "\u{2b21} sampled  ·  bright = recent routed lookups",
                Style::new().fg(t.dim),
            ),
        ]),
        MapGlyphs::Blocks => Line::from(vec![
            Span::styled(
                "\u{2588} VRAM  ",
                Style::new().fg(t.good),
            ),
            Span::styled("\u{2593} peer  ", Style::new().fg(t.accent2)),
            Span::styled("\u{2592} RAM  ", Style::new().fg(t.warn)),
            Span::styled(
                "\u{2591} SSD · bright = recent lookups · ember = lookup <1s",
                Style::new().fg(t.dim),
            ),
        ]),
    }
}
