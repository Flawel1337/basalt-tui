//! EXPERTS MAP (r10 calm grey field + accent states, r11 mockup head):
//! full-width row below the CPU/Memory panels of the Hardware tab.
//! TUI mirror of the web dashboard's hex expert map. r11 adds the
//! mockup head-sub — `{resident} / {total} resident · {pct}% · looked
//! up {age}` — as the first inner row under the `Experts in VRAM`
//! panel title (unreported slots degrade to `n/a`, the line never
//! drops); the mosaic budget grew by that one row.
//!
//! r10 calms the mosaic per owner directive — no orange block
//! backgrounds anywhere:
//! - Recent/hot cells (recent < 1.0s AND routed top decile, decile
//!   computed per poll from the routed array) stand out in the EMBER
//!   accent (fg glyph, no bg fill).
//! - Active in-VRAM cells (tier 0, not hot) stand out in the theme
//!   ACCENT (fg glyph, no bg fill).
//! - Inactive cells rest in a calm GREY field — 3 grey shades of depth
//!   (dim ink blended toward the panel bg) picked by routed quantile,
//!   like the owner's basalt-browser reference.
//! - Adaptive coverage (v11, kept): grid rows adapt to the panel zone
//!   height (min 3, max 8); experts are stride-sampled evenly so
//!   shown ≈ rows × inner cols.
//! - Inline legend strip (v13 dot markers, r13 bigger glyphs): one
//!   thin row of `● <name>` markers per cell state (dot in the state
//!   hue, name in text — `● recent lookup · ● in VRAM · ● offloaded /
//!   RAM`, no block glyphs) above the map when the inner width is
//!   ≥ 60 cols; narrower maps fold the legend into the caption.
//! - Glyph size + row density (v13 owner add-on): idle field glyphs use
//!   the FILLED hexagon (bigger read; states differ by fg hue only — no
//!   bg fills); grid rows pack contiguously — no blank spacer rows
//!   between map rows — so the 3-8 row cap gives denser coverage per
//!   panel height.
//! - Self-explaining caption: `{shown} of {total} experts sampled · R×C
//!   grid · [tile] = hot (<1s, top decile) · shades = routed` where N is
//!   the rows × inner stride coverage and R×C are the live grid
//!   dimensions; narrow maps fold the tier legend into the caption; an
//!   empty experts_map degrades to caption-only without panicking.
//!
//! r10 (calm grey field): inactive cells = grey ramp (dim ink toward
//! panel bg, 3 routed shades); hot cells = ember fg; in-VRAM cells =
//! accent fg; legend dots in full state hues. No orange block bg.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

use crate::format;
use crate::state::{App, Instance};
use crate::ui::theme::Theme;
use crate::ui::widgets;

/// v11: inner width (cols) at which the inline legend strip is shown. Below
/// this the tier legend folds into the caption instead.
pub const LEGEND_MIN_INNER: u16 = 60;

/// v11: experts-map grid rows adapt to the panel zone height (min 3, max 8).
/// The zone budgets the r11 head-sub, the inline legend strip (when wide),
/// the caption and borders, so the grid takes every zone row beyond those,
/// clamped to 3..=8 so very short/tall terminals stay readable.
pub fn map_grid_rows(area_height: u16, inner_width: u16) -> usize {
    let legend = if inner_width >= LEGEND_MIN_INNER {
        1
    } else {
        0
    };
    (area_height.saturating_sub(4 + legend) as usize).clamp(3, 8)
}

/// r11: experts head-sub — `{resident} / {total} resident · {pct}% ·
/// looked up {age}` (mockup `.hw-sub`): resident/total come from the
/// engine expert counters, the age from the last successful `/metrics`
/// apply. Unreported slots degrade to `n/a` so the line never drops.
fn head_sub_line(inst: &Instance, t: &Theme) -> Line<'static> {
    let resident = inst
        .expert_resident
        .map(|x| x.to_string())
        .unwrap_or_else(|| "n/a".into());
    let total = inst
        .expert_total
        .map(|x| x.to_string())
        .unwrap_or_else(|| "n/a".into());
    let pct = match (inst.expert_resident, inst.expert_total) {
        (Some(r), Some(tt)) if tt > 0 => format::pct(r as f64 / tt as f64),
        _ => "n/a".into(),
    };
    let age = inst
        .metrics_at
        .map(|at| format::duration(at.elapsed().as_secs_f64()))
        .unwrap_or_else(|| "n/a".into());
    Line::from(Span::styled(
        format!("{resident} / {total} resident \u{00b7} {pct} \u{00b7} looked up {age} ago"),
        Style::new().fg(t.dim),
    ))
}

/// r10: grey-ramp amounts for the calm inactive field — three shades of
/// depth blending the theme's dim ink toward the panel bg (dark → mid →
/// light), so the field stays calm on every palette. The routed
/// quantile step (see `routed_step`) picks the shade.
pub const GREY_SHADES: [f64; 3] = [0.40, 0.62, 0.85];

/// r10: the grey shade of an inactive mosaic cell for its
/// routed-quantile step.
fn grey_shade(t: &Theme, step: usize) -> Color {
    tint_of(t.bg, t.dim, GREY_SHADES[step.min(GREY_SHADES.len() - 1)])
}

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

/// r13: bigger-dot legend — `● <name>` per cell state (bigger circle
/// glyph in the state hue, name in text; r10's thin • markers read too
/// small); the shared legend encoding used by the inline strip (wide)
/// and the caption fold (narrow). No block glyphs.
fn state_legend_spans(t: &Theme) -> Vec<Span<'static>> {
    let states = [
        ("recent lookup", t.ember),
        ("in VRAM", t.accent),
        ("offloaded / RAM", grey_shade(t, 1)),
    ];
    let mut spans = Vec::new();
    for (i, (name, hue)) in states.into_iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" · ", Style::new().fg(t.dim)));
        }
        // Bigger circle markers carry the full state hue (r13: the
        // thin • dots read too small at a glance).
        spans.push(Span::styled("● ", Style::new().fg(hue)));
        spans.push(Span::styled(name, Style::new().fg(t.fg)));
    }
    spans
}

/// v13: inline legend strip — one thin row of `● <name>` bigger-dot
/// markers above the map (shown when the inner width is ≥ [`LEGEND_MIN_INNER`]).
fn legend_strip_line(t: &Theme) -> Line<'static> {
    Line::from(state_legend_spans(t))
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
        caption.spans.extend(state_legend_spans(t));
    }
    caption
}

pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    f.render_widget(
        widgets::panel(
            "Experts in VRAM",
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

    // r11: head-sub first (mockup `.hw-sub`), in both data branches.
    let mut lines: Vec<Line> = vec![head_sub_line(app.active_instance(), t)];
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
                // in the top decile of the current sample.
                let hot = recent < 1.0 && routed >= decile;
                // r10 calm mosaic: no orange block backgrounds anywhere —
                // recent/hot cells stand out in the ember accent, active
                // in-VRAM cells in the theme accent, everything else rests
                // in the calm grey field (3 routed-quantile shades).
                let style = if hot {
                    Style::new().fg(t.ember)
                } else if tier == 0 {
                    Style::new().fg(t.accent)
                } else {
                    Style::new().fg(grey_shade(t, routed_step(routed, &sorted)))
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
