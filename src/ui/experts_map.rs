//! EXPERTS MAP (v11 inverted-ember mosaic): full-width row between the
//! SLOTS|HARDWARE row and RECENT REQUESTS. TUI mirror of the web
//! dashboard's hex expert map.
//!
//! v11 reworks the map as an inverted-ember mosaic:
//! - Adaptive coverage: grid rows adapt to the panel zone height (min 3,
//!   max 8); experts are stride-sampled evenly so shown ≈ rows × inner
//!   cols instead of a fixed 640 cap.
//! - Relative heat: routed brightness uses 4 shades quantiled against the
//!   current window max (not absolute counts), so light traffic still
//!   shows contrast.
//! - Inverted ember tiles: experts with `recent < 1.0s` render inverted —
//!   ember background, dark (`ember_fg`) foreground hex glyph — so hot
//!   experts pop as lit tiles; idle experts stay quiet tier-colored hexes
//!   (`⬡`) with the relative brightness shades.
//! - Inline legend strip: one thin row of colored block swatches per tier
//!   (`█vram █peer █ram █ssd`) above the map when the inner width is ≥ 60
//!   cols; narrower maps fold the legend into the caption.
//! - Caption: `{shown} of {total} shown · [tile] = hot (<1s) · brightness
//!   = routed (relative)`; an empty experts_map degrades to caption-only
//!   without panicking.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::state::App;
use crate::ui::theme::Theme;
use crate::ui::widgets;

/// v11: inner width (cols) at which the inline legend strip is shown. Below
/// this the tier legend folds into the caption instead.
pub const LEGEND_MIN_INNER: u16 = 60;

/// v11: experts-map grid rows adapt to the panel zone height (min 3, max 8).
/// The zone budgets `rows + inline legend strip (when wide) + caption +
/// borders`, so the grid takes every zone row beyond the caption line and
/// the legend strip, clamped to 3..=8 so very short/tall terminals stay
/// readable.
pub fn map_grid_rows(area_height: u16, inner_width: u16) -> usize {
    let legend = if inner_width >= LEGEND_MIN_INNER { 1 } else { 0 };
    (area_height.saturating_sub(3 + legend) as usize).clamp(3, 8)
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

/// v11: brightness multipliers for the 4 relative shades.
const SHADES: [f64; 4] = [0.45, 0.65, 0.85, 1.0];

/// v11: relative heat — a routed count mapped to one of 4 shade levels
/// (0..=3) against the current window max (not absolute counts), so light
/// traffic still shows contrast. A zero/empty window collapses to level 0.
fn shade_level(value: f64, max_routed: f64) -> usize {
    if max_routed <= 0.0 || !value.is_finite() {
        0
    } else {
        ((value / max_routed) * 4.0).floor() as usize
    }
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

/// v11: colored block swatches per tier — the shared legend encoding used by
/// the inline strip (wide) and the caption fold (narrow).
fn tier_swatch_spans(t: &Theme) -> Vec<Span<'static>> {
    vec![
        Span::styled("\u{2588}vram  ", Style::new().fg(t.good)),
        Span::styled("\u{2588}peer  ", Style::new().fg(t.accent2)),
        Span::styled("\u{2588}ram  ", Style::new().fg(t.warn)),
        Span::styled("\u{2588}ssd", Style::new().fg(t.panel)),
    ]
}

/// v11: inline legend strip — one thin row above the map (shown when the
/// inner width is ≥ [`LEGEND_MIN_INNER`]).
fn legend_strip_line(t: &Theme) -> Line<'static> {
    Line::from(tier_swatch_spans(t))
}

pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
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
    let inner_w = inner.width as usize;
    // v11: inline legend strip when the inner map is wide enough; narrow
    // maps fold the tier legend into the caption instead.
    let legend_strip = inner.width >= LEGEND_MIN_INNER;
    // v11: grid rows adapt to the zone height (min 3, max 8).
    let rows = map_grid_rows(area.height, inner.width);

    let mut lines: Vec<Line> = Vec::new();
    let Some(m) = app.active_instance().experts_map.as_ref() else {
        // Empty: caption-only, no panic (v11). Legend strip if wide.
        if legend_strip {
            lines.push(legend_strip_line(t));
        }
        lines.push(Line::from(vec![
            Span::styled("no sampled experts yet...", Style::new().fg(t.dim)),
            Span::styled("  \u{00b7}  ", Style::new().fg(t.dim)),
            Span::styled("0 of 0 shown", Style::new().fg(t.dim)),
        ]));
        f.render_widget(Paragraph::new(lines), inner);
        return;
    };

    let n = m.tier.len();
    let cells = inner_w.saturating_mul(rows);
    let total = m.total.max(n as u64);
    // v11: relative heat — window max for the 4 shade levels.
    let max_routed = m.routed.iter().copied().fold(0.0f64, f64::max);

    if legend_strip {
        lines.push(legend_strip_line(t));
    }
    if n == 0 || cells == 0 {
        lines.push(Line::from(Span::styled(
            "no sampled experts yet...",
            Style::new().fg(t.dim),
        )));
    } else {
        // v11: stride-fill — sample `cells` experts evenly (one char per
        // expert, row-major) so shown ≈ rows × inner cols. When there are
        // fewer experts than cells, show each once and pad the rest.
        for r in 0..rows {
            let mut spans = Vec::with_capacity(inner_w);
            for c in 0..inner_w {
                let cell = r * inner_w + c;
                let e = if n >= cells { cell * n / cells } else { cell };
                if e >= n {
                    spans.push(Span::styled(" ", Style::new()));
                    continue;
                }
                let tier = m.tier[e];
                let routed = m.routed.get(e).copied().unwrap_or(0.0);
                let recent = m.recent.get(e).copied().unwrap_or(0.0);
                let hot = recent < 1.0;
                let style = if hot {
                    // v11: inverted ember tile — ember bg, dark fg glyph.
                    Style::new().bg(t.ember).fg(t.ember_fg)
                } else {
                    Style::new().fg(shade(
                        tier_base(t, tier),
                        shade_level(routed, max_routed),
                    ))
                };
                spans.push(Span::styled(glyphs.glyph(tier, hot).to_string(), style));
            }
            lines.push(Line::from(spans));
        }
    }
    // v11: caption — count + hot + relative brightness. Narrow maps fold the
    // tier legend into the caption; wide maps show it as the inline strip.
    let shown = if n == 0 || cells == 0 { 0 } else { n.min(cells) };
    let mut caption = Line::from(vec![
        Span::styled(
            format!("{shown} of {total} shown"),
            Style::new().fg(t.dim),
        ),
        Span::styled("  \u{00b7}  ", Style::new().fg(t.dim)),
        Span::styled(
            format!("[{}] = hot (<1s)", glyphs.glyph(0, true)),
            Style::new().fg(t.dim),
        ),
        Span::styled("  \u{00b7}  ", Style::new().fg(t.dim)),
        Span::styled(
            "brightness = routed (relative)",
            Style::new().fg(t.dim),
        ),
    ]);
    if !legend_strip {
        caption.push_span(Span::styled("  \u{00b7}  ", Style::new().fg(t.dim)));
        caption.spans.extend(tier_swatch_spans(t));
    }
    lines.push(caption);

    f.render_widget(Paragraph::new(lines), inner);
}
