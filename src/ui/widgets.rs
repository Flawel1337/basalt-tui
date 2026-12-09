//! Reusable widgets: Sparkline, Bar/Gauge, BoxedPanel, Table helpers.
//! All unicode-block based; pure string helpers are unit-tested directly.

use ratatui::{
    layout::Constraint,
    style::Style,
    text::{Line, Span},
    widgets::{Block, Cell, Row, Table},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Unicode block ramp, low -> high density.
const BLOCKS: [char; 8] = ['\u{2581}', '\u{2582}', '\u{2583}', '\u{2584}', '\u{2585}', '\u{2586}', '\u{2587}', '\u{2588}'];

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
    let frac = if frac.is_finite() { frac.clamp(0.0, 1.0) } else { 0.0 };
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
                let chunks =
                    Layout::default()
                        .direction(ratatui::layout::Direction::Vertical)
                        .constraints([
                            Constraint::Length(3),
                            Constraint::Length(1),
                            Constraint::Min(0),
                        ])
                        .split(area);
                f.render_widget(
                    panel("Test", Style::new().fg(ratatui::style::Color::Green), Style::new()),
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
