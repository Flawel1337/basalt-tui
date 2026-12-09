//! REQUESTS tab: recent-requests table (flexing) above a bottom band
//! with "Last request" and "Session totals" panels (1-col gutter).
//! Status pills are colour-coded: generating (accent), done (good),
//! queued (dim). r6: the table fills the content band — a keyboard-
//! scrollable window over the capped retained-request buffer, with a
//! position indicator in the panel title and mock-aligned columns
//! (# / Model / Endpoint / Prompt / Compl / Total / Decode / TTFT /
//! Status) where the Model column flexes to absorb slack, the Endpoint
//! column ellipsizes at mid widths and drops at narrow ones, and the
//! rest drop only when the width genuinely cannot carry them.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Cell, Paragraph, Row, Table},
};

use crate::format;
use crate::state::{App, RequestInfo};
use crate::ui::theme::Theme;
use crate::ui::widgets;

pub fn render(app: &mut App, area: Rect, f: &mut Frame, t: &Theme) {
    // The filter input row only exists while filtering; the rest flexes.
    let content_area = if app.filtering {
        let chunks = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).split(area);
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("/ ", Style::new().fg(t.accent)),
                Span::styled(format!("{}_", app.filter), Style::new().fg(t.fg)),
            ])),
            chunks[0],
        );
        chunks[1]
    } else {
        area
    };

    // Table band (flexes to fill the content area — r6 full-height
    // usage) + bottom panel band (fixed 7 rows).
    let bands = Layout::vertical([Constraint::Min(0), Constraint::Length(7)]).split(content_area);

    // --- Table panel -----------------------------------------------------
    // r6 scroll window: the header row eats one interior line; the rest
    // is the viewport. The stored offset is clamped to a full viewport
    // and persisted, so scrolling always starts from the displayed
    // window and operates against the capped retained buffer.
    let inner = crate::ui::inner(bands[0]);
    let visible = inner.height.saturating_sub(1) as usize;
    let off = app
        .req_scroll
        .min(app.filtered_requests().len().saturating_sub(visible));
    app.req_scroll = off;
    let shown = app.filtered_requests();
    let total = shown.len();

    let title = if total == 0 {
        "RECENT REQUESTS \u{2014} no requests yet".to_string()
    } else {
        // r6 position indicator (mockup `.sect-hint` style); the scroll
        // keys ride along while the list overflows the viewport.
        let (first, last) = (off + 1, (off + visible).min(total));
        if total > visible {
            format!(
                "RECENT REQUESTS \u{2014} {first}\u{2013}{last} of {total} \u{00b7} \u{2191}/\u{2193} scroll"
            )
        } else {
            format!("RECENT REQUESTS \u{2014} {first}\u{2013}{last} of {total}")
        }
    };
    f.render_widget(
        widgets::panel(title, Style::new().fg(t.panel), Style::new().fg(t.accent2)),
        bands[0],
    );
    // r6/r7 responsive columns (mock `.tbl` column set): the fixed block
    // keeps mock-true widths; MODEL flexes (absorbs all slack — a wider
    // terminal gets a wider model column, never a dropped one). r7:
    // ENDPOINT rides after MODEL — full-width at the owner's width
    // (table inner >= 120, i.e. 124-col terminals and up), ellipsized
    // at mid widths (100-123 cols), dropped only when the width
    // genuinely cannot carry it (the endpoint stays visible in the Last
    // request panel at every tier). Tier thresholds ride on the tab's
    // area width (terminal width minus the 2-col chrome inset); the
    // table inner is area minus the 2-col panel borders.
    let (headers, widths, model_flex): (Vec<&str>, Vec<usize>, bool) = match area.width {
        w if w >= 122 => (
            vec![
                "#", "MODEL", "ENDPOINT", "PROMPT", "COMPL", "TOTAL", "DECODE", "TTFT", "STATUS",
            ],
            vec![7, 15, 28, 7, 7, 7, 7, 6, 13],
            true,
        ),
        w if w >= 98 => (
            vec![
                "#", "MODEL", "ENDPOINT", "PROMPT", "COMPL", "TOTAL", "DECODE", "TTFT", "STATUS",
            ],
            vec![7, 15, 14, 7, 7, 7, 7, 6, 13],
            true,
        ),
        w if w >= 78 => (
            vec![
                "#", "MODEL", "PROMPT", "COMPL", "TOTAL", "DECODE", "TTFT", "STATUS",
            ],
            vec![7, 15, 7, 7, 7, 7, 6, 13],
            true,
        ),
        w if w >= 56 => (
            vec!["#", "PROMPT", "COMPL", "TOTAL", "DECODE", "STATUS"],
            vec![7, 7, 7, 7, 7, 13],
            false,
        ),
        _ => (
            vec!["#", "PROMPT", "DECODE", "STATUS"],
            vec![7, 7, 7, 13],
            false,
        ),
    };
    // MODEL flex width: whatever the fixed block + spacing leave over
    // (never below the tier minimum of 15).
    let model_w = if model_flex {
        let fixed: usize = widths
            .iter()
            .enumerate()
            .filter(|(i, _)| headers[*i] != "MODEL")
            .map(|(_, w)| *w)
            .sum();
        (inner.width as usize)
            .saturating_sub(fixed + widths.len() - 1)
            .max(15)
    } else {
        0
    };
    // r7: ENDPOINT column width (None when the tier drops it); the path
    // ellipsizes via truncate_pad when it outgrows the column.
    let endpoint_w = headers
        .iter()
        .position(|h| *h == "ENDPOINT")
        .map(|i| widths[i]);
    let rows: Vec<Row> = shown
        .iter()
        .skip(off)
        .take(visible)
        .map(|r| {
            // Cell widths mirror the tier grammar above; every cell is
            // padded to its column (overflow gets an ellipsis), with the
            // numeric block right-aligned (mock `.num`).
            let mut cells: Vec<Cell> = Vec::new();
            cells.push(styled_cell(widgets::truncate_pad(&r.id, 7), t));
            if model_flex {
                cells.push(Cell::from(Span::styled(
                    widgets::truncate_pad(&model_name(app), model_w),
                    Style::new().fg(t.accent2),
                )));
            }
            if let Some(ep_w) = endpoint_w {
                cells.push(styled_cell(widgets::truncate_pad(&r.path, ep_w), t));
            }
            cells.push(num_cell(
                format::dash_or(r.prompt_tokens, format::count),
                7,
                t,
            ));
            if headers.contains(&"COMPL") {
                cells.push(num_cell(
                    format::dash_or(r.output_tokens, format::count),
                    7,
                    t,
                ));
            }
            if headers.contains(&"TOTAL") {
                let total_tok = match (r.prompt_tokens, r.output_tokens) {
                    (Some(p), Some(c)) => Some(p + c),
                    _ => None,
                };
                cells.push(num_cell(format::dash_or(total_tok, format::count), 7, t));
            }
            cells.push(num_cell(
                format::dash_or(r.decode_tok_s, |x| format::tok_s(Some(x))),
                7,
                t,
            ));
            if headers.contains(&"TTFT") {
                cells.push(num_cell(format::dash_or(r.ttft_s, format::ttft), 6, t));
            }
            // Colour-coded status pill.
            let (glyph, label, color) = status_pill(r, t);
            cells.push(Cell::from(Span::styled(
                widgets::truncate_pad(&format!(" {glyph} {label}"), 13),
                Style::new().fg(color),
            )));
            Row::new(cells)
        })
        .collect();
    // Table constraints carry the flexed MODEL width (the tier list
    // keeps the 15-col minimum; the flex value replaces it so the row
    // spans the full panel interior).
    let table_widths: Vec<usize> = if model_flex {
        widths
            .iter()
            .enumerate()
            .map(|(i, w)| if headers[i] == "MODEL" { model_w } else { *w })
            .collect()
    } else {
        widths.clone()
    };
    let table = Table::new(
        rows,
        table_widths
            .iter()
            .map(|w| Constraint::Length(*w as u16))
            .collect::<Vec<_>>(),
    )
    .header(Row::new(headers.iter().zip(table_widths.iter()).map(
        |(h, w)| {
            Cell::from(Span::styled(
                widgets::truncate_pad(h, *w),
                Style::new().fg(t.dim),
            ))
        },
    )))
    .column_spacing(1);
    f.render_widget(table, inner);

    // --- Bottom band: Last request | Session totals ----------------------
    let bottom = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(1), // gutter
        Constraint::Min(0),
    ])
    .split(bands[1]);

    // Last request (most recent shown row — the list is newest-first,
    // so that is `first()`); the title carries the id in mockup style
    // (#N) so the row-count helper stays unambiguous.
    let last_title = shown
        .first()
        .map(|r| format!("Last request · #{}", r.id.trim_start_matches("req-")))
        .unwrap_or_else(|| "Last request".to_string());
    f.render_widget(
        widgets::panel(
            last_title,
            Style::new().fg(t.panel),
            Style::new().fg(t.accent),
        ),
        bottom[0],
    );
    let li = crate::ui::inner(bottom[0]);
    let mut last_lines: Vec<Line> = Vec::new();
    match shown.first() {
        Some(r) => {
            let inst = app.active_instance();
            last_lines.push(kv(
                "model",
                inst.model.clone().unwrap_or_else(|| "\u{2014}".into()),
                t.fg,
                li.width,
                t,
            ));
            last_lines.push(kv(
                "prompt / completion",
                format!(
                    "{} / {} tok",
                    format::dash_or(r.prompt_tokens, format::count),
                    format::dash_or(r.output_tokens, format::count),
                ),
                t.fg,
                li.width,
                t,
            ));
            last_lines.push(kv(
                "time-to-first-token",
                format::dash_or(r.ttft_s, format::ttft),
                t.good,
                li.width,
                t,
            ));
            last_lines.push(kv(
                "decode rate",
                format::dash_or(r.decode_tok_s, |x| format::tok_s(Some(x))),
                t.good,
                li.width,
                t,
            ));
            last_lines.push(kv("endpoint", r.path.clone(), t.dim, li.width, t));
        }
        None => last_lines.push(kv("no requests yet", "\u{2014}".into(), t.dim, li.width, t)),
    }
    f.render_widget(Paragraph::new(last_lines), li);

    // Session totals (lifetime counters from the instance totals).
    f.render_widget(
        widgets::panel(
            "Session totals",
            Style::new().fg(t.panel),
            Style::new().fg(t.accent),
        ),
        bottom[2],
    );
    let ti = crate::ui::inner(bottom[2]);
    let mut tot_lines: Vec<Line> = Vec::new();
    match &app.active_instance().totals {
        Some(tot) => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            tot_lines.push(kv(
                "requests",
                crate::format::count(tot.requests as i64),
                t.fg,
                ti.width,
                t,
            ));
            tot_lines.push(kv(
                "prompt tokens",
                crate::format::tok_s(Some(tot.prompt as f64)),
                t.fg,
                ti.width,
                t,
            ));
            tot_lines.push(kv(
                "cache written",
                crate::format::tok_s(Some(tot.written as f64)),
                t.mem,
                ti.width,
                t,
            ));
            tot_lines.push(kv(
                "uptime",
                crate::format::duration(now.saturating_sub(tot.since) as f64),
                t.dim,
                ti.width,
                t,
            ));
        }
        None => tot_lines.push(kv(
            "waiting for totals",
            "\u{2014}".into(),
            t.dim,
            ti.width,
            t,
        )),
    }
    f.render_widget(Paragraph::new(tot_lines), ti);
}

/// Styled table cell: value in `t.fg` by default.
fn styled_cell(value: String, t: &Theme) -> Cell<'static> {
    Cell::from(Span::styled(value, Style::new().fg(t.fg)))
}

/// Right-aligned numeric cell (mock `.num`): the value is truncated to
/// `w` display columns with an ellipsis if needed, then padded on the
/// left so it sits flush right.
fn num_cell(value: String, w: usize, t: &Theme) -> Cell<'static> {
    let width = unicode_width::UnicodeWidthStr::width(value.as_str());
    let text = if width > w {
        if w >= 2 {
            let budget = w - 1;
            let mut out = String::new();
            let mut used = 0usize;
            for c in value.chars() {
                let cw = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
                if used + cw > budget {
                    break;
                }
                out.push(c);
                used += cw;
            }
            out.push('\u{2026}');
            out
        } else {
            value.chars().take(w).collect()
        }
    } else {
        value
    };
    let pad = w.saturating_sub(unicode_width::UnicodeWidthStr::width(text.as_str()));
    Cell::from(Span::styled(
        format!("{}{}", " ".repeat(pad), text),
        Style::new().fg(t.fg),
    ))
}

/// Model name for the flexing MODEL column: the active instance's model
/// (mockup shows the model per row), `\u{2014}` when not loaded yet.
fn model_name(app: &App) -> String {
    app.active_instance()
        .model
        .clone()
        .unwrap_or_else(|| "\u{2014}".into())
}

/// Status pill per request: done (finished), generating (in flight with
/// output), queued (in flight, not started yet). Colour-coded per the
/// mockups: good / accent / dim.
fn status_pill(r: &RequestInfo, t: &Theme) -> (&'static str, &'static str, ratatui::style::Color) {
    match r.finish {
        Some(_) => ("\u{2713}", "done", t.good),
        None if r.output_tokens.is_some() || r.decode_tok_s.is_some() => {
            ("\u{25cf}", "generating", t.accent)
        }
        None => ("\u{25cb}", "queued", t.dim),
    }
}

/// Key-value line: dim key padded to 22 cols, value in `color`, truncated
/// to the panel inner width.
fn kv(
    key: &str,
    value: String,
    color: ratatui::style::Color,
    width: u16,
    t: &Theme,
) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!(" {key:<22}"), Style::new().fg(t.dim)),
        Span::styled(
            widgets::truncate_pad(&value, width.saturating_sub(24) as usize),
            Style::new().fg(color),
        ),
    ])
}
