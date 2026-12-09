//! Reusable widgets: Sparkline, Bar/Gauge, fine-grained history graphs
//! (btop gpu-totals style), experts-map glyphs, BoxedPanel, Table helpers.
//! All unicode-block based; pure string helpers are unit-tested directly.

use ratatui::{
    layout::Constraint,
    style::Style,
    text::{Line, Span},
    widgets::{Block, Cell, Row, Table},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Unicode block ramp, low -> high density.
const BLOCKS: [char; 8] = [
    '\u{2581}', '\u{2582}', '\u{2583}', '\u{2584}', '\u{2585}', '\u{2586}', '\u{2587}', '\u{2588}',
];

/// Render values as a sparkline string, scaled over the min..=max range.
pub fn sparkline_str(values: &[f64]) -> String {
    if values.is_empty() {
        return String::new();
    }
    let max = values.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let min = values.iter().cloned().fold(f64::INFINITY, f64::min);
    let range = (max - min).max(f64::EPSILON);
    values
        .iter()
        .map(|v| {
            let frac = ((v - min) / range).clamp(0.0, 1.0);
            let idx = (frac * (BLOCKS.len() as f64 - 1.0)).round() as usize;
            BLOCKS[idx.min(BLOCKS.len() - 1)]
        })
        .collect()
}

/// A sparkline as a styled `Line` (for ring-buffer series).
pub fn sparkline_line(values: &[f64], style: Style) -> Line<'static> {
    Line::from(Span::styled(sparkline_str(values), style))
}

/// Horizontal fill bar: filled block, empty block.
pub fn bar_str(frac: f64, width: usize, bracketed: bool) -> String {
    let frac = if frac.is_finite() {
        frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let filled = (frac * width as f64).round() as usize;
    let mut s = String::new();
    if bracketed {
        s.push('[');
    }
    for i in 0..width {
        s.push(if i < filled { '\u{2588}' } else { '\u{2591}' });
    }
    if bracketed {
        s.push(']');
    }
    s
}

/// v5 discrete cube meter: `width` discrete cube segments, filled vs
/// unfilled (`\u{25b0}` / `\u{25b1}` — squares with built-in gaps, btop-like),
/// never a solid slab. Used by the hardware rows; callers keep the width
/// bounded so segments stay readable.
pub fn segment_meter(frac: f64, width: usize) -> String {
    let frac = if frac.is_finite() {
        frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut filled = (frac * width as f64).round() as usize;
    // Non-zero usage always shows at least one filled segment.
    if frac > 0.0 && filled == 0 {
        filled = 1;
    }
    (0..width)
        .map(|i| if i < filled { '\u{25b0}' } else { '\u{25b1}' })
        .collect()
}

/// Labeled gauge bar line, e.g. `CTX  [#####-----]  42%`.
pub fn gauge_line<'a>(
    label: &'a str,
    frac: f64,
    width: usize,
    value_text: &str,
    bar_style: Style,
    label_style: Style,
) -> Line<'a> {
    Line::from(vec![
        Span::styled(format!("{label:<6}"), label_style),
        Span::styled(bar_str(frac, width, false), bar_style),
        Span::styled(format!(" {value_text}"), label_style),
    ])
}

/// Fine-grained history-graph ramp (btop gpu-totals style), low -> high fill:
/// eight lower-block shades. Height encodes the value relative to the
/// recent-max horizon, so even a fully filled moment reads as shape, not
/// color mass.
const GRAPH_RAMP: [char; 8] = [
    '\u{2581}', '\u{2582}', '\u{2583}', '\u{2584}', '\u{2585}', '\u{2586}', '\u{2587}', '\u{2588}',
];

/// Recent-max horizon for a history graph (finite values only); 0.0 when empty.
pub fn graph_horizon(values: &[f64]) -> f64 {
    values
        .iter()
        .filter(|v| v.is_finite())
        .cloned()
        .fold(0.0f64, f64::max)
}

/// Ramp character for one value against the scale horizon.
fn ramp_char(value: f64, scale: f64) -> char {
    let frac = if value.is_finite() && value > 0.0 {
        (value / scale).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let idx = (frac * (GRAPH_RAMP.len() as f64 - 1.0)).round() as usize;
    GRAPH_RAMP[idx.min(GRAPH_RAMP.len() - 1)]
}

/// Fine-grained character history graph over a sample series: the series is
/// aggregated per cell (max) into `width` cells and scaled against the
/// recent-max horizon. Returns the graph string and the horizon value.
pub fn history_graph(values: &[f64], width: usize) -> (String, f64) {
    let horizon = graph_horizon(values);
    let scale = if horizon > 0.0 { horizon } else { 1.0 };
    let n = values.len();
    let mut s = String::with_capacity(width);
    if n == 0 {
        // Empty history: baseline cells only.
        s.push_str(&GRAPH_RAMP[0].to_string().repeat(width));
        return (s, horizon);
    }
    for i in 0..width {
        let m = if n >= width {
            // Even contiguous chunks per cell, aggregated by max.
            let lo = (i * n) / width;
            let hi = (((i + 1) * n) / width).max(lo + 1).min(n);
            values[lo..hi]
                .iter()
                .cloned()
                .fold(f64::NEG_INFINITY, f64::max)
        } else {
            // Series shorter than the graph: one sample per cell,
            // baseline-padded to the right.
            values.get(i).copied().unwrap_or(0.0)
        };
        s.push(ramp_char(m, scale));
    }
    (s, horizon)
}

/// Scale label for a history-graph horizon, e.g. `max 1.8K`.
pub fn max_label(horizon: f64) -> String {
    format!("max {}", crate::format::compact_count(horizon))
}

/// Minimum history-graph width before the max-label column is reserved;
/// callers size the graph so the reserved column never collides with it.
pub const MAX_GRAPH_MIN: usize = 8;

/// v5 history-graph line: fine-grained ramp chars over the series
/// (recent-max scaled) + the `max NNN` scale right-aligned in its own
/// reserved column (MAX_LABEL_W wide, +1 space separator). Below
/// MAX_GRAPH_MIN + MAX_LABEL_W + 1 the label column is dropped so the
/// graph never overflows.
pub fn history_graph_line(
    values: &[f64],
    width: usize,
    style: Style,
    label_style: Style,
) -> Line<'static> {
    const MAX_LABEL_W: usize = 8;
    if width >= MAX_GRAPH_MIN + MAX_LABEL_W + 1 {
        let graph_w = width - MAX_LABEL_W - 1;
        let (graph, _) = history_graph(values, graph_w);
        let horizon = graph_horizon(values);
        Line::from(vec![
            Span::styled(graph, style),
            Span::styled(
                format!(" {:>width$}", max_label(horizon), width = MAX_LABEL_W),
                label_style,
            ),
        ])
    } else {
        let (graph, _) = history_graph(values, width);
        Line::from(Span::styled(graph, style))
    }
}

/// Experts-map glyph modes (config `map_glyphs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapGlyphs {
    /// Hex glyphs echoing the web map: the FILLED hexagon `\u{2b22}` for
    /// every cell (v13) — the idle/ember distinction is carried by the
    /// cell style (dim tier-hue fg vs inverted ember tile), not glyph.
    #[default]
    Hex,
    /// v2 block symbols per tier: `\u{2588} \u{2593} \u{2592} \u{2591}`.
    Blocks,
}

impl MapGlyphs {
    /// Parse the config value; anything unknown falls back to hex.
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "blocks" => MapGlyphs::Blocks,
            _ => MapGlyphs::Hex,
        }
    }

    /// Glyph for one experts-map cell: ember vs plain hex in hex mode;
    /// tier symbol (vram/peer/ram/ssd) in blocks mode.
    pub fn glyph(&self, tier: i64, ember: bool) -> char {
        match self {
            MapGlyphs::Hex => {
                // v13: filled hexagon for every cell (bigger read);
                // ember tiles stay distinguishable by their inverted
                // style (ember bg + dark fg), not the glyph.
                let _ = ember;
                '\u{2b22}' // \u{2b22}
            }
            MapGlyphs::Blocks => match tier {
                0 => '\u{2588}', // vram
                1 => '\u{2593}', // peer
                2 => '\u{2592}', // ram
                _ => '\u{2591}', // ssd (and unknown tiers)
            },
        }
    }
}

/// Titled, bordered panel.
pub fn panel<'a>(title: impl Into<String>, border_style: Style, title_style: Style) -> Block<'a> {
    let title: String = title.into();
    Block::bordered()
        .title(Span::styled(title, title_style))
        .border_style(border_style)
}

/// Truncate or pad `s` to exactly `w` display columns (unicode-width aware).
pub fn truncate_pad(s: &str, w: usize) -> String {
    let width = UnicodeWidthStr::width(s);
    if width == w {
        return s.to_string();
    }
    if width < w {
        let mut out = s.to_string();
        out.push_str(&" ".repeat(w - width));
        return out;
    }
    // Truncate with an ellipsis when there is room.
    let ellipsis = w >= 1;
    let budget = if ellipsis { w - 1 } else { w };
    let mut out = String::new();
    let mut cur = 0;
    for c in s.chars() {
        let cw = UnicodeWidthChar::width(c).unwrap_or(0);
        if cur + cw > budget {
            break;
        }
        out.push(c);
        cur += cw;
    }
    if ellipsis {
        out.push('\u{2026}');
    }
    out
}

/// Build a `Table` from headers + rows with fixed per-column widths.
pub fn make_table<'a>(
    headers: &[&'a str],
    rows: Vec<Vec<String>>,
    widths: &[usize],
    header_style: Style,
) -> Table<'a> {
    let header = Row::new(
        headers
            .iter()
            .zip(widths)
            .map(|(h, w)| Cell::from(truncate_pad(h, *w)).style(header_style)),
    );
    let rows = rows
        .into_iter()
        .map(|cells| {
            Row::new(
                cells
                    .into_iter()
                    .zip(widths)
                    .map(|(c, w)| Cell::from(truncate_pad(&c, *w))),
            )
        })
        .collect::<Vec<_>>();
    Table::new(
        rows,
        widths
            .iter()
            .map(|w| Constraint::Length((*w).min(u16::MAX as usize) as u16)),
    )
    .header(header)
    .column_spacing(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::layout::Layout;
    use ratatui::widgets::Paragraph;

    #[test]
    fn sparkline_scales_and_empty() {
        assert_eq!(sparkline_str(&[]), "");
        let s = sparkline_str(&[0.0, 5.0, 10.0]);
        assert_eq!(s.chars().count(), 3);
        assert_eq!(s.chars().next().unwrap(), BLOCKS[0]);
        assert_eq!(s.chars().last().unwrap(), BLOCKS[7]);
        // Constant series -> no panic, same length.
        let s2 = sparkline_str(&[3.0, 3.0, 3.0]);
        assert_eq!(s2.chars().count(), 3);
    }

    #[test]
    fn bar_str_fills_fraction() {
        assert_eq!(bar_str(0.5, 4, false), "\u{2588}\u{2588}\u{2591}\u{2591}");
        assert_eq!(bar_str(1.0, 3, true), "[\u{2588}\u{2588}\u{2588}]");
        assert_eq!(bar_str(0.0, 3, false), "\u{2591}\u{2591}\u{2591}");
        // Out-of-range fracs clamp.
        assert_eq!(bar_str(2.5, 2, false), "\u{2588}\u{2588}");
        assert_eq!(bar_str(-1.0, 2, false), "\u{2591}\u{2591}");
    }

    #[test]
    fn segment_meter_filled_vs_unfilled() {
        // v5 cube glyphs: filled \u{25b0} vs unfilled \u{25b1}.
        assert_eq!(segment_meter(0.5, 4), "\u{25b0}\u{25b0}\u{25b1}\u{25b1}");
        assert_eq!(segment_meter(1.0, 3), "\u{25b0}\u{25b0}\u{25b0}");
        assert_eq!(segment_meter(0.0, 3), "\u{25b1}\u{25b1}\u{25b1}");
        // Out-of-range fracs clamp; exact width preserved.
        assert_eq!(segment_meter(2.5, 2), "\u{25b0}\u{25b0}");
        assert_eq!(segment_meter(-1.0, 2), "\u{25b1}\u{25b1}");
        assert_eq!(segment_meter(f64::NAN, 3), "\u{25b1}\u{25b1}\u{25b1}");
        // Non-zero usage always shows at least one filled segment.
        assert_eq!(
            segment_meter(0.01, 20),
            "\u{25b0}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}\u{25b1}"
        );
    }

    #[test]
    fn history_graph_ramp_across_fill_levels() {
        // One ramp step per unit of fill: 0..=7 scaled to horizon 7.
        let values: Vec<f64> = (0..=7).map(|x| x as f64).collect();
        let (s, horizon) = history_graph(&values, 8);
        assert_eq!(horizon, 7.0);
        assert_eq!(
            s,
            "\u{2581}\u{2582}\u{2583}\u{2584}\u{2585}\u{2586}\u{2587}\u{2588}"
        );
    }

    #[test]
    fn history_graph_full_fill_and_edges() {
        // A value at the horizon renders the top ramp char (100% filled).
        let (s, horizon) = history_graph(&[7.0], 1);
        assert_eq!(horizon, 7.0);
        assert_eq!(s, "\u{2588}");
        // Zero / negative / NaN values stay at the baseline char; the
        // horizon is the max finite value (2.0 here), so it renders full.
        let (s, horizon) = history_graph(&[0.0, -3.0, f64::NAN, 2.0], 4);
        assert_eq!(horizon, 2.0);
        assert_eq!(s.chars().count(), 4);
        assert_eq!(s.chars().next().unwrap(), '\u{2581}');
        assert_eq!(s.chars().nth(1).unwrap(), '\u{2581}');
        assert_eq!(s.chars().nth(2).unwrap(), '\u{2581}');
        assert_eq!(s.chars().nth(3).unwrap(), '\u{2588}');
        // Empty series: baseline cells, no panic.
        let (s, horizon) = history_graph(&[], 5);
        assert_eq!(horizon, 0.0);
        assert_eq!(s, "\u{2581}\u{2581}\u{2581}\u{2581}\u{2581}");
        // Downsampled: 120 samples into 10 cells keeps cell maxes.
        let vals: Vec<f64> = (0..120).map(|i| (i % 30) as f64).collect();
        let (s, horizon) = history_graph(&vals, 10);
        assert_eq!(horizon, 29.0);
        assert_eq!(s.chars().count(), 10);
    }

    #[test]
    fn history_graph_line_has_max_label() {
        let line = history_graph_line(&[10.0, 20.0, 30.0], 20, Style::new(), Style::new());
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        // v5: ramp graph + `max NNN` right-aligned in its reserved column.
        assert!(
            text.contains('\u{2588}'),
            "missing full ramp char: {text:?}"
        );
        assert!(text.contains("max 30"), "missing max label: {text:?}");
        assert_eq!(text.chars().count(), 20, "row width not honoured: {text:?}");
        // Narrow widths drop the label column instead of overflowing.
        let line = history_graph_line(&[10.0], 4, Style::new(), Style::new());
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(
            !text.contains("max"),
            "label leaked at narrow width: {text:?}"
        );
        assert_eq!(
            text.chars().count(),
            4,
            "narrow graph width wrong: {text:?}"
        );
    }

    #[test]
    fn max_label_formats_horizons() {
        assert_eq!(max_label(0.0), "max 0");
        assert_eq!(max_label(250.5), "max 250");
        assert_eq!(max_label(1800.0), "max 2K");
    }

    #[test]
    fn map_glyph_modes() {
        // Hex mode (v13): filled hexagon for every cell, regardless of
        // tier/ember — the cell style carries the distinction.
        assert_eq!(MapGlyphs::Hex.glyph(0, true), '\u{2b22}');
        assert_eq!(MapGlyphs::Hex.glyph(3, false), '\u{2b22}');
        // Blocks mode: tier symbols (v2 fallback).
        assert_eq!(MapGlyphs::Blocks.glyph(0, true), '\u{2588}');
        assert_eq!(MapGlyphs::Blocks.glyph(1, false), '\u{2593}');
        assert_eq!(MapGlyphs::Blocks.glyph(2, true), '\u{2592}');
        assert_eq!(MapGlyphs::Blocks.glyph(9, false), '\u{2591}');
        // Parse: case/space tolerant, unknown -> hex default.
        assert_eq!(MapGlyphs::parse("hex"), MapGlyphs::Hex);
        assert_eq!(MapGlyphs::parse("BLOCKS"), MapGlyphs::Blocks);
        assert_eq!(MapGlyphs::parse(" blocks "), MapGlyphs::Blocks);
        assert_eq!(MapGlyphs::parse("sparkles"), MapGlyphs::Hex);
        assert_eq!(MapGlyphs::default(), MapGlyphs::Hex);
    }

    #[test]
    fn truncate_pads_and_truncates() {
        assert_eq!(truncate_pad("abc", 5), "abc  ");
        assert_eq!(truncate_pad("abcdefg", 4), "abc\u{2026}");
        assert_eq!(truncate_pad("", 3), "   ");
        // Wide chars count as 2 columns.
        assert_eq!(truncate_pad("\u{4f60}\u{597d}", 4), "\u{4f60}\u{597d}");
    }

    #[test]
    fn widgets_render_into_test_buffer() {
        let mut terminal = Terminal::new(TestBackend::new(40, 8)).unwrap();
        terminal
            .draw(|f| {
                let area = f.area();
                let chunks = Layout::default()
                    .direction(ratatui::layout::Direction::Vertical)
                    .constraints([
                        Constraint::Length(3),
                        Constraint::Length(1),
                        Constraint::Min(0),
                    ])
                    .split(area);
                f.render_widget(
                    panel(
                        "Test",
                        Style::new().fg(ratatui::style::Color::Green),
                        Style::new(),
                    ),
                    chunks[0],
                );
                f.render_widget(
                    Paragraph::new(sparkline_line(
                        &[1.0, 4.0, 9.0, 2.0],
                        Style::new().fg(ratatui::style::Color::Cyan),
                    )),
                    chunks[1],
                );
                f.render_widget(
                    make_table(
                        &["id", "tok/s"],
                        vec![vec!["r_1".into(), "301.6".into()]],
                        &[6, 7],
                        Style::new(),
                    ),
                    chunks[2],
                );
            })
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let text: String = buf.content().iter().map(|c| c.symbol()).collect();
        assert!(text.contains("Test"));
        assert!(text.contains("r_1"));
    }
}
