//! Requests view: recent requests table with `/` text filter.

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
    let chunks = if app.filtering {
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).split(area)
    } else {
        Layout::vertical([Constraint::Min(0)]).split(area)
    };
    if app.filtering {
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("/ ", Style::new().fg(t.accent)),
                Span::styled(format!("{}_", app.filter), Style::new().fg(t.fg)),
            ])),
            chunks[0],
        );
    }

    let shown = app.filtered_requests().len();
    f.render_widget(
        widgets::panel(
            format!("Requests — {shown} shown"),
            Style::new().fg(t.panel),
            Style::new().fg(t.accent2),
        ),
        chunks[1],
    );
    let inner = crate::ui::inner(chunks[1]);
    let rows: Vec<Vec<String>> = app
        .filtered_requests()
        .into_iter()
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
    let fixed = 8 + 8 + 4 + 8 + 8 + 7 + 6;
    let endpoint_w = (inner.width as usize).saturating_sub(fixed + 2).max(6);
    let table = widgets::make_table(
        &["TIME", "ID", "SLOT", "ENDPOINT", "OUT", "TOK/S", "DUR"],
        rows,
        &[8, 8, 4, endpoint_w, 8, 8, 7],
        Style::new().fg(t.dim),
    );
    f.render_widget(table, inner);
}
