//! EXPERTS MAP (v12 selective ember + calm field): full-width row between
//! the SLOTS|HARDWARE row and RECENT REQUESTS. TUI mirror of the web
//! dashboard's hex expert map.
//!
//! v12 calms the v11 inverted-ember mosaic:
//! v14 warm tint: hot tiles (recent < 1.0s AND routed top decile) paint
//! a dimmed warm-tint background (ember blended 30% toward theme bg via
//! `tint_of`) with the FULL bright ember hex glyph — subtle fill, no
//! solid orange slab. The decile threshold is computed per poll from
//! the routed array, so "hot" means hot, not "touched at all".
//! - Calm field: all other cells render a dim single muted shade per tier
//!   (no background fills); routed activity shows as 3 subtle glyph-shade
//!   steps (dim → mid) by routed quantile within the dim range.
//! - Adaptive coverage (v11, kept): grid rows adapt to the panel zone
//!   height (min 3, max 8); experts are stride-sampled evenly so
//!   shown ≈ rows × inner cols.
//! - Inline legend strip (v13 dot markers): one thin row of `• <name>`
//!   markers per tier (dot in the dim tier hue, name in text —
//!   `• vram · • peer · • ram · • ssd`, no block glyphs) above the map
//!   when the inner width is ≥ 60 cols; narrower maps fold the legend
//!   into the caption.
//! - Glyph size + row density (v13 owner add-on): idle field glyphs use
//!   the FILLED hexagon (bigger read; ember tiles keep it on the ember
//!   bg); grid rows pack contiguously — no blank spacer rows between map
//!   rows — so the 3-8 row cap gives denser coverage per panel height.
//! - Self-explaining caption: `{shown} of {total} experts sampled · R×C
//!   grid · [tile] = hot (<1s, top decile) · shades = routed` where N is
//!   the rows × inner stride coverage and R×C are the live grid
//!   dimensions; narrow maps fold the tier legend into the caption; an
//!   empty experts_map degrades to caption-only without panicking.
//!
//! v14 (warm tint): hot tiles = tint_of(bg, ember, 0.30) background +
//! full-ember glyph (no solid slab); legend dots in full tier hues.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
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
    let legend = if inner_width >= LEGEND_MIN_INNER {
        1
    } else {
        0
    };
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

/// v12: dim-range multipliers for the calm field — 3 subtle steps
/// (dim → mid) within the dim range, applied to the per-tier base hue.
const DIM_SHADES: [f64; 3] = [0.30, 0.45, 0.60];

/// v12: routed quantile step (0..=2) for the calm field — tercile
/// thresholds against the sorted routed sample of the current poll, so
/// the shade steps stay relative under light traffic. Empty/invalid
/// collapses to step 0.
fn routed_step(value: f64, sorted: &[f64]) -> usize {
    if sorted.is_empty() || !value.is_finite() {
        return 0;
    }
    let last = sorted.len() - 1;
    let q33 = sorted[((last as f64 / 3.0).round()) as usize];
    let q67 = sorted[((2.0 * last as f64 / 3.0).round()) as usize];
    if value < q33 {
        0
    } else if value < q67 {
        1
    } else {
        2
    }
}

/// v12: top-decile routed threshold of the current sample — the 90th
/// percentile of the sorted routed array, computed per poll.
fn decile_threshold(sorted: &[f64]) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let last = sorted.len() - 1;
    sorted[((0.9 * last as f64).round()) as usize]
}

fn shade(base: (u8, u8, u8), level: usize) -> Color {
    let m = DIM_SHADES[level.min(DIM_SHADES.len() - 1)];
    Color::Rgb(
        ((base.0 as f64) * m).round() as u8,
        ((base.1 as f64) * m).round() as u8,
        ((base.2 as f64) * m).round() as u8,
    )
}

/// v14: per-channel tint blend — `tint = base + (accent − base) × amount`
/// (rounded per channel); non-Rgb colors fall back to their gray
/// equivalent. Used for the warm-tint hot-tile background so every
/// palette derives its tint from the existing `ember` + `bg` fields.
pub fn tint_of(base: Color, accent: Color, amount: f64) -> Color {
    let gray = |c: Color| match c {
        Color::Rgb(r, g, b) => (r, g, b),
        _ => (0x80, 0x80, 0x80),
    };
    let (b0, b1, b2) = gray(base);
    let (a0, a1, a2) = gray(accent);
    let mix = |b: u8, a: u8| (b as f64 + (a as f64 - b as f64) * amount).round() as u8;
    Color::Rgb(mix(b0, a0), mix(b1, a1), mix(b2, a2))
}

/// v13: dot-marker legend — `• <name>` per tier (dot in the full tier
/// hue, name in text); the shared legend encoding used by the inline
/// strip (wide) and the caption fold (narrow). No block glyphs.
fn tier_legend_spans(t: &Theme) -> Vec<Span<'static>> {
    let tiers = [
        ("vram", tier_base(t, 0)),
        ("peer", tier_base(t, 1)),
        ("ram", tier_base(t, 2)),
        ("ssd", tier_base(t, 3)),
    ];
    let mut spans = Vec::new();
    for (i, (name, base)) in tiers.into_iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" · ", Style::new().fg(t.dim)));
        }
        // v14: brighter legend dots — full tier hue (not the 0.45 dim shade).
        spans.push(Span::styled(
            "• ",
            Style::new().fg(Color::Rgb(base.0, base.1, base.2)),
        ));
        spans.push(Span::styled(name, Style::new().fg(t.fg)));
    }
    spans
}

/// v13: inline legend strip — one thin row of `• <name>` dot markers
/// above the map (shown when the inner width is ≥ [`LEGEND_MIN_INNER`]).
fn legend_strip_line(t: &Theme) -> Line<'static> {
    Line::from(tier_legend_spans(t))
}

/// v12: self-explaining caption — `N of TOTAL experts sampled · R×C grid ·
/// [tile] = hot (<1s, top decile) · shades = routed` where N is the rows ×
/// inner stride coverage and R×C are the live grid dimensions, so the
/// caption changes with window size/height by construction. Narrow maps
/// fold the tier legend into the caption instead of the inline strip.
fn caption_line(
    t: &Theme,
    shown: usize,
    total: u64,
    rows: usize,
    inner_w: usize,
    glyph: char,
    legend_strip: bool,
) -> Line<'static> {
    let mut caption = Line::from(vec![
        Span::styled(
            format!("{shown} of {total} experts sampled"),
            Style::new().fg(t.dim),
        ),
        Span::styled("  \u{00b7}  ", Style::new().fg(t.dim)),
        Span::styled(
            format!("{rows}\u{00d7}{inner_w} grid"),
            Style::new().fg(t.dim),
        ),
        Span::styled("  \u{00b7}  ", Style::new().fg(t.dim)),
        Span::styled(
            format!("[{glyph}] = hot (<1s, top decile)"),
            Style::new().fg(t.dim),
        ),
        Span::styled("  \u{00b7}  ", Style::new().fg(t.dim)),
        Span::styled("shades = routed", Style::new().fg(t.dim)),
    ]);
    if !legend_strip {
        caption.push_span(Span::styled("  \u{00b7}  ", Style::new().fg(t.dim)));
        caption.spans.extend(tier_legend_spans(t));
    }
    caption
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
        ]));
        lines.push(caption_line(
            t,
            0,
            0,
            rows,
            inner_w,
            glyphs.glyph(0, true),
            legend_strip,
        ));
        f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
        return;
    };

    let n = m.tier.len();
    let cells = inner_w.saturating_mul(rows);
    let total = m.total.max(n as u64);
    // v12: per-poll routed quantiles — the top-decile threshold for ember
    // selection and the tercile steps for the calm field's dim shades.
    let mut sorted = m.routed.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let decile = decile_threshold(&sorted);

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
                // v12: selective ember — hot means recent < 1s AND routed
                // in the top decile of the current sample; everything else
                // stays in the dim calm field.
                let hot = recent < 1.0 && routed >= decile;
                let style = if hot {
                    // v14: warm tint — dimmed ember (30% toward theme bg)
                    // as the tile background, FULL bright ember glyph on
                    // top. No solid ember slab.
                    Style::new().bg(tint_of(t.bg, t.ember, 0.30)).fg(t.ember)
                } else {
                    // Calm field: dim single muted shade per tier, 3 subtle
                    // routed-quantile steps within the dim range, no bg.
                    Style::new().fg(shade(tier_base(t, tier), routed_step(routed, &sorted)))
                };
                spans.push(Span::styled(glyphs.glyph(tier, hot).to_string(), style));
            }
            lines.push(Line::from(spans));
        }
    }
    // v12: self-explaining caption — stride-coverage count, live grid
    // dims, hot rule and shade encoding. Narrow maps fold the tier legend
    // into the caption; wide maps show it as the inline strip.
    let shown = if n == 0 || cells == 0 {
        0
    } else {
        n.min(cells)
    };
    lines.push(caption_line(
        t,
        shown,
        total,
        rows,
        inner_w,
        glyphs.glyph(0, true),
        legend_strip,
    ));

    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
}
