//! REQUESTS tab: recent-requests table (flexing) above a bottom band
//! with "Last request" and "Session totals" panels (1-col gutter).
//! Status pills are colour-coded: generating (accent), done (good),
//! queued (dim). The table fills the band — no top-aligned dead space.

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

pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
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

    // Table band (flexes) + bottom panel band (fixed 7 rows).
    let bands = Layout::vertical([Constraint::Min(0), Constraint::Length(7)]).split(content_area);
    let shown = app.filtered_requests();

    // --- Table panel -----------------------------------------------------
    f.render_widget(
        widgets::panel(
            format!("RECENT REQUESTS — {} shown", shown.len()),
            Style::new().fg(t.panel),
            Style::new().fg(t.accent2),
        ),
        bands[0],
    );
    let inner = crate::ui::inner(bands[0]);
    // v8 width tiers: left columns TIME(9) ID(7) SLOT(4) ENDPOINT(capped
    // 18, ellipsis via truncate_pad); the numeric block is LEFT-ALIGNED at
    // a fixed inner column — columns append rightward per tier, and a
    // colour-coded STATUS pill closes every tier. Missing values render
    // `\u{2014}`. Tier thresholds account for the chrome inset: the panel
    // zone is the terminal width minus 2 (1-col padding each side), so
    // 138/118/98 keep the v8 tiers at 140/120/100-col terminals.
    let (headers, widths): (Vec<&str>, Vec<usize>) = match area.width {
        w if w >= 138 => (
            vec![
                "TIME", "ID", "SLOT", "ENDPOINT", "OUT", "TOK/S", "DUR", "PROMPT", "CACHE", "TTFT",
                "HIT%", "STATUS",
            ],
            vec![9, 7, 4, 24, 7, 7, 6, 7, 7, 6, 5, 13],
        ),
        w if w >= 118 => (
            vec![
                "TIME", "ID", "SLOT", "ENDPOINT", "OUT", "TOK/S", "DUR", "PROMPT", "CACHE", "TTFT",
                "STATUS",
            ],
            vec![9, 7, 4, 24, 7, 7, 6, 7, 7, 6, 13],
        ),
        w if w >= 98 => (
            vec![
                "TIME", "ID", "SLOT", "ENDPOINT", "OUT", "TOK/S", "DUR", "STATUS",
            ],
            vec![9, 7, 4, 24, 7, 7, 6, 13],
        ),
        // <100: SLOT/ENDPOINT drop; a 7-wide spacer keeps the numeric
        // block at inner col 26.
        _ => (
            vec!["TIME", "ID", "", "OUT", "TOK/S", "STATUS"],
            vec![9, 7, 7, 7, 7, 13],
        ),
    };
    let rows: Vec<Row> = shown
        .iter()
        .map(|r| {
            // Cell widths mirror the tier grammar above; every cell is
            // truncate_pad'd so overflow gets an ellipsis (v8 rule).
            let mut cells: Vec<Cell> = Vec::new();
            let narrow = area.width < 98;
            cells.push(styled_cell(
                widgets::truncate_pad(&format::clock(r.time), 9),
                t,
            ));
            cells.push(styled_cell(widgets::truncate_pad(&r.id, 7), t));
            if !narrow {
                cells.push(styled_cell(
                    widgets::truncate_pad(&format::dash_or(r.slot, |s| format!("s{s}")), 4),
                    t,
                ));
                cells.push(styled_cell(widgets::truncate_pad(&r.path, 24), t));
            } else {
                // Narrow tier: SLOT/ENDPOINT drop; a blank spacer keeps the
                // numeric block at inner col 26.
                cells.push(styled_cell(widgets::truncate_pad("", 7), t));
            }
            // Numeric block (left-aligned at the fixed column above).
            cells.push(styled_cell(
                widgets::truncate_pad(&format::dash_or(r.output_tokens, format::count), 7),
                t,
            ));
            cells.push(styled_cell(
                widgets::truncate_pad(
                    &format::dash_or(r.decode_tok_s, |x| format::tok_s(Some(x))),
                    7,
                ),
                t,
            ));
            if !narrow {
                cells.push(styled_cell(
                    widgets::truncate_pad(&format::dash_or(r.duration_s, format::duration), 6),
                    t,
                ));
            }
            if area.width >= 118 {
                cells.push(styled_cell(
                    widgets::truncate_pad(&format::dash_or(r.prompt_tokens, format::k_tokens), 7),
                    t,
                ));
                cells.push(styled_cell(
                    widgets::truncate_pad(&format::dash_or(r.reused, format::k_tokens), 7),
                    t,
                ));
                cells.push(styled_cell(
                    widgets::truncate_pad(&format::dash_or(r.ttft_s, format::ttft), 6),
                    t,
                ));
            }
            if area.width >= 138 {
                cells.push(styled_cell(
                    widgets::truncate_pad(&format::dash_or(r.hit_rate, format::hit_pct), 5),
                    t,
                ));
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
    let table = Table::new(
        rows,
        widths
            .iter()
            .map(|w| Constraint::Length(*w as u16))
            .collect::<Vec<_>>(),
    )
    .header(Row::new(headers.iter().zip(widths.iter()).map(|(h, w)| {
        Cell::from(Span::styled(
            widgets::truncate_pad(h, *w),
            Style::new().fg(t.dim),
        ))
    })))
    .column_spacing(1);
    f.render_widget(table, inner);

    // --- Bottom band: Last request | Session totals ----------------------
    let bottom = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(1), // gutter
        Constraint::Min(0),
    ])
    .split(bands[1]);

    // Last request (most recent shown row); the title carries the id
    // in mockup style (#N) so the row-count helper stays unambiguous.
    let last_title = shown
        .last()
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
    match shown.last() {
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
