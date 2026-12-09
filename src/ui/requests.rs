//! RECENT REQUESTS (v2 row 3): full-width table with `/` text filter.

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
    // The filter input row only exists while filtering; the table panel owns
    // the remaining space in both states, so the panel rect never depends on
    // which layout branch was taken.
    let panel_area = if app.filtering {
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

    let shown = app.filtered_requests().len();
    f.render_widget(
        widgets::panel(
            format!("RECENT REQUESTS — {shown} shown"),
            Style::new().fg(t.panel),
            Style::new().fg(t.accent2),
        ),
        panel_area,
    );
    let inner = crate::ui::inner(panel_area);
    // v8 width tiers: left columns TIME(9) ID(7) SLOT(4) ENDPOINT(capped
    // 24, ellipsis via truncate_pad); the numeric block is LEFT-ALIGNED at
    // a fixed inner column — 48 with SLOT/ENDPOINT shown, 26 without — and
    // columns append rightward per tier. Missing values render `\u{2013}`.
    // Tier thresholds account for the chrome inset: the panel zone is the
    // terminal width minus 2 (1-col padding each side), so 138/118/98 keep
    // the v8 tiers at 140/120/100-col terminals.
    let (headers, widths): (Vec<&str>, Vec<usize>) = match area.width {
        w if w >= 138 => (
            vec![
                "TIME", "ID", "SLOT", "ENDPOINT", "OUT", "TOK/S", "DUR", "PROMPT", "CACHE", "TTFT",
                "HIT%",
            ],
            vec![9, 7, 4, 24, 7, 7, 6, 7, 7, 6, 5],
        ),
        w if w >= 118 => (
            vec![
                "TIME", "ID", "SLOT", "ENDPOINT", "OUT", "TOK/S", "DUR", "PROMPT", "CACHE", "TTFT",
            ],
            vec![9, 7, 4, 24, 7, 7, 6, 7, 7, 6],
        ),
        w if w >= 98 => (
            vec!["TIME", "ID", "SLOT", "ENDPOINT", "OUT", "TOK/S", "DUR"],
            vec![9, 7, 4, 24, 7, 7, 6],
        ),
        // <100: SLOT/ENDPOINT drop; a 7-wide spacer keeps the numeric
        // block at inner col 26.
        _ => (vec!["TIME", "ID", "", "OUT", "TOK/S"], vec![9, 7, 7, 7, 7]),
    };
    let rows: Vec<Vec<String>> = app
        .filtered_requests()
        .into_iter()
        .map(|r| {
            let mut cells = vec![format::clock(r.time), r.id.clone()];
            if area.width >= 98 {
                cells.push(format::dash_or(r.slot, |s| format!("s{s}")));
                cells.push(r.path.clone());
            } else {
                // Narrow tier: SLOT/ENDPOINT drop; a blank spacer keeps the
                // numeric block at inner col 26.
                cells.push(String::new());
            }
            // Numeric block (left-aligned at the fixed column above).
            cells.push(format::dash_or(r.output_tokens, format::count));
            cells.push(format::dash_or(r.decode_tok_s, |x| format::tok_s(Some(x))));
            if area.width >= 98 {
                cells.push(format::dash_or(r.duration_s, format::duration));
            }
            if area.width >= 118 {
                cells.push(format::dash_or(r.prompt_tokens, format::k_tokens));
                cells.push(format::dash_or(r.reused, format::k_tokens));
                cells.push(format::dash_or(r.ttft_s, format::ttft));
            }
            if area.width >= 138 {
                cells.push(format::dash_or(r.hit_rate, format::hit_pct));
            }
            cells
        })
        .collect();
    let table = widgets::make_table(&headers, rows, &widths, Style::new().fg(t.dim));
    f.render_widget(table, inner);
}
