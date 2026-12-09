//! HARDWARE tab (r11 mockup fidelity): the composition mirrors
//! `mockups/hardware.html` — a full-width GPU panel whose head carries
//! the GPU MODEL NAME with an architecture · driver · CUDA sub-line,
//! labelled meter bars ("GPU utilization — 78%", "VRAM — 13.6 / 16.3
//! GiB — 83%") and a stats grid (Temp / Power / Core clock / Fan); CPU
//! and Memory panels side by side (head + sub, utilization meter,
//! stats — Memory adds the swap meter and the ram-experts / engine-RSS
//! stats); the experts mosaic below is composed by the content band in
//! `ui::mod` (see `experts_map`).
//!
//! r8/r9/r11 discipline: every mockup slot renders — unreported engine
//! fields fall back to `n/a` / em-dash placeholders so rows NEVER drop
//! (e.g. GPU fan, CPU power/clock and swap while the engine reports
//! none). Trim order on short panels drops the least important rows
//! first (stats, then meter pairs, then the sub-line; the head always
//! survives).

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::format;
use crate::state::{App, GpuInfo, Instance};
use crate::ui::theme::Theme;
use crate::ui::widgets;

/// r11: placeholder for a word-slot the engine does not report
/// (architecture, RAM type). Numeric slots keep the em-dash convention
/// of the `format::*` helpers.
const NA: &str = "n/a";

pub fn render(app: &App, area: Rect, f: &mut Frame, t: &Theme, _term_height: u16) {
    // r3/r11: full-width GPU detail panel (the CPU/Memory side panels
    // and the experts mosaic are composed by the content band in
    // ui::mod).
    f.render_widget(
        widgets::panel("GPU", Style::new().fg(t.panel), Style::new().fg(t.accent2)),
        area,
    );
    let inner = crate::ui::inner(area);
    let inst = app.active_instance();
    let mut lines: Vec<Line> = Vec::new();
    if inst.gpus.is_empty() && inst.cpu_util.is_none() && inst.ram_total.is_none() {
        lines.push(Line::from(Span::styled(
            "Hardware data pending...",
            Style::new().fg(t.dim),
        )));
        f.render_widget(Paragraph::new(lines), inner);
        return;
    }
    // r11: one mockup composition per GPU (up to 4); with no GPU rows
    // but CPU/RAM data present, a placeholder GPU keeps the panel
    // composed (placeholder discipline — rows never drop).
    let gpus: Vec<GpuInfo> = if inst.gpus.is_empty() {
        vec![placeholder_gpu()]
    } else {
        inst.gpus.iter().take(4).cloned().collect()
    };
    let avail = inner.height as usize;
    let width = inner.width as usize;
    let mut used = 0usize;
    for g in &gpus {
        if used >= avail {
            break;
        }
        let block = gpu_block(g, inst, width, t);
        let room = avail - used;
        // Block shape: head, sub, util meter (2), VRAM meter (2), stats.
        // Keep-boundaries trim pair-aware: 7 full, 6 no stats, 4 no VRAM
        // pair, 2 head+sub only, 1 head only.
        let keep = if room >= 7 {
            7
        } else if room >= 6 {
            6
        } else if room >= 4 {
            4
        } else if room >= 2 {
            2
        } else {
            1
        };
        lines.extend(block.into_iter().take(keep));
        used += keep;
    }
    f.render_widget(Paragraph::new(lines), inner);
}

/// r11: one GPU's mockup block — head (model name), sub-line
/// (architecture · driver · CUDA), the two labelled meter bars and the
/// stats grid row (Temp / Power / Core clock / Fan).
fn gpu_block(g: &GpuInfo, inst: &Instance, width: usize, t: &Theme) -> Vec<Line<'static>> {
    let mut lines = Vec::with_capacity(7);
    // Head: the GPU model name (the owner's r11 ask) — fallback keeps
    // the slot composed when the engine reports no name.
    let name = g.name.clone().unwrap_or_else(|| format!("GPU {}", g.index));
    lines.push(Line::from(Span::styled(
        name,
        Style::new().fg(t.fg).add_modifier(Modifier::BOLD),
    )));
    // Sub-line: architecture · driver · CUDA — each slot degrades to
    // `n/a` so the line never drops.
    let sub = [
        g.arch.clone().unwrap_or_else(|| NA.to_string()),
        inst.driver
            .as_ref()
            .map(|d| format!("driver {d}"))
            .unwrap_or_else(|| NA.to_string()),
        inst.cuda
            .as_ref()
            .map(|c| format!("CUDA {c}"))
            .unwrap_or_else(|| NA.to_string()),
    ]
    .join(" \u{00b7} ");
    lines.push(Line::from(Span::styled(sub, Style::new().fg(t.dim))));
    // Labelled meter bars: "GPU utilization — 78%" and the VRAM pair.
    lines.extend(meter_lines(
        "GPU utilization".to_string(),
        g.util
            .map(format::percent)
            .unwrap_or_else(|| NA.to_string()),
        g.util.map(|u| u / 100.0),
        t.accent,
        width,
        t,
    ));
    let vram_frac = match (g.mem_used, g.mem_total) {
        (Some(u), Some(tt)) if tt > 0.0 => Some(u / tt),
        _ => None,
    };
    let vram_label = match (g.mem_used, g.mem_total) {
        (Some(_), Some(_)) => format!("VRAM \u{2014} {}", format::mem(g.mem_used, g.mem_total)),
        _ => "VRAM \u{2014} n/a".to_string(),
    };
    lines.extend(meter_lines(
        vram_label,
        vram_frac
            .map(|f| format::percent(f * 100.0))
            .unwrap_or_else(|| NA.to_string()),
        vram_frac,
        t.mem,
        width,
        t,
    ));
    // Stats grid: Temp / Power (used/limit) / Core clock / Fan — the
    // fan slot placeholders while the engine reports none.
    let stats = vec![
        ("Temp", format::temp(g.temp), t.temp),
        ("Power", format::power(g.power, g.power_limit), t.power),
        (
            "Core clock",
            g.sm_clock
                .map(|c| format!("{c} MHz"))
                .unwrap_or_else(|| NA.to_string()),
            t.accent2,
        ),
        (
            "Fan",
            g.fan
                .map(|f| format!("{f:.0}%"))
                .unwrap_or_else(|| "\u{2014}".to_string()),
            t.good,
        ),
    ];
    lines.push(stats_line(&stats, width, t));
    lines
}

/// r11 middle band: CPU + Memory panels side by side (1-col gutter).
/// Each panel follows the mockup head + sub + labelled meter(s) +
/// stats-grid composition; Memory adds the swap meter and the
/// ram-experts / engine-RSS stats.
pub fn render_side_panels(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let split = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(1), // gutter
        Constraint::Min(0),
    ])
    .split(area);
    let inst = app.active_instance();
    let width = crate::ui::inner(split[0]).width as usize;
    // CPU panel: head "CPU — <model>" + "<n> cores" sub, utilization
    // meter, Temp / Power / Clock stats (power/clock placeholder while
    // unreported).
    let mut lines = vec![
        Line::from(Span::styled(
            format!(
                "CPU \u{2014} {}",
                inst.cpu_name.clone().unwrap_or_else(|| NA.to_string())
            ),
            Style::new().fg(t.fg).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            inst.cores
                .map(|c| format!("{c} cores"))
                .unwrap_or_else(|| NA.to_string()),
            Style::new().fg(t.dim),
        )),
    ];
    lines.extend(meter_lines(
        "Utilization".to_string(),
        inst.cpu_util
            .map(format::percent)
            .unwrap_or_else(|| NA.to_string()),
        inst.cpu_util.map(|c| c / 100.0),
        t.accent2,
        width,
        t,
    ));
    let cpu_temp = inst
        .cpu_ccd
        .iter()
        .cloned()
        .fold(None as Option<f64>, |acc, x| Some(x.max(acc.unwrap_or(x))));
    let cpu_stats = vec![
        ("Temp", format::temp(cpu_temp), t.temp),
        (
            "Power",
            inst.cpu_power
                .map(|p| format!("{p:.0} W"))
                .unwrap_or_else(|| "\u{2014}".to_string()),
            t.power,
        ),
        (
            "Clock",
            inst.cpu_clock_ghz
                .map(|c| format!("{c:.2} GHz"))
                .unwrap_or_else(|| "\u{2014}".to_string()),
            t.accent2,
        ),
    ];
    lines.push(stats_line(&cpu_stats, width, t));
    render_panel(split[0], "CPU", lines, f, t);

    // Memory panel: head "Memory — <capacity> <type>" + "host RAM" sub,
    // used AND swap meter bars, ram-experts / engine-RSS stats.
    let width = crate::ui::inner(split[2]).width as usize;
    let mut lines = vec![
        Line::from(Span::styled(
            format!(
                "Memory \u{2014} {} {}",
                inst.ram_total
                    .map(format::size)
                    .unwrap_or_else(|| NA.to_string()),
                inst.ram_type.clone().unwrap_or_else(|| NA.to_string()),
            ),
            Style::new().fg(t.fg).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled("host RAM", Style::new().fg(t.dim))),
    ];
    let used_frac = match (inst.ram_used, inst.ram_total) {
        (Some(u), Some(tt)) if tt > 0.0 => Some(u / tt),
        _ => None,
    };
    let used_label = match (inst.ram_used, inst.ram_total) {
        (Some(_), Some(_)) => format!(
            "Used \u{2014} {}",
            format::mem(inst.ram_used, inst.ram_total)
        ),
        _ => "Used \u{2014} n/a".to_string(),
    };
    lines.extend(meter_lines(
        used_label,
        used_frac
            .map(|f| format::percent(f * 100.0))
            .unwrap_or_else(|| NA.to_string()),
        used_frac,
        t.mem,
        width,
        t,
    ));
    let swap_frac = match (inst.swap_used, inst.swap_total) {
        (Some(u), Some(tt)) if tt > 0.0 => Some(u / tt),
        _ => None,
    };
    let swap_label = match (inst.swap_used, inst.swap_total) {
        (Some(_), Some(_)) => format!(
            "Swap \u{2014} {}",
            format::mem(inst.swap_used, inst.swap_total)
        ),
        _ => "Swap \u{2014} n/a".to_string(),
    };
    lines.extend(meter_lines(
        swap_label,
        swap_frac
            .map(|f| format::percent(f * 100.0))
            .unwrap_or_else(|| NA.to_string()),
        swap_frac,
        t.power,
        width,
        t,
    ));
    let mem_stats = vec![
        (
            "ram-experts",
            inst.ram_experts_bytes
                .map(format::size)
                .unwrap_or_else(|| NA.to_string()),
            t.ember,
        ),
        (
            "engine RSS",
            inst.engine_rss_bytes
                .map(format::size)
                .unwrap_or_else(|| NA.to_string()),
            t.accent2,
        ),
    ];
    lines.push(stats_line(&mem_stats, width, t));
    render_panel(split[2], "Memory", lines, f, t);
}

/// r11: one labelled meter bar — the mockup `.hw-bar`: a dim label with
/// the value right-aligned on one row, then the full-width cube meter
/// beneath it. Unreported fractions keep the row (empty meter, `n/a`
/// value).
fn meter_lines(
    label: String,
    value: String,
    frac: Option<f64>,
    color: Color,
    width: usize,
    t: &Theme,
) -> Vec<Line<'static>> {
    let vw = value.chars().count();
    let label_row = Line::from(vec![
        Span::styled(
            widgets::truncate_pad(&label, width.saturating_sub(vw)),
            Style::new().fg(t.dim),
        ),
        Span::styled(value, Style::new().fg(t.fg)),
    ]);
    let bar_row = Line::from(Span::styled(
        widgets::segment_meter(frac.unwrap_or(0.0), width),
        Style::new().fg(color),
    ));
    vec![label_row, bar_row]
}

/// r11: one stats-grid row — each stat is `Label value` (label dim,
/// value in its kind colour), cells sized to share the panel width
/// evenly (the mockup `.hw-stats` grid), truncated when narrow.
fn stats_line(stats: &[(&str, String, Color)], width: usize, t: &Theme) -> Line<'static> {
    let n = stats.len().max(1);
    // Cell budget shares the width with the 1-col inter-cell gaps so
    // the grid row never overflows the panel.
    let cell = width.saturating_sub(n - 1) / n;
    let mut spans = Vec::with_capacity(n * 4);
    for (i, (label, value, color)) in stats.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw(" "));
        }
        let lw = label.chars().count();
        let value = widgets::truncate_pad(value, cell.saturating_sub(lw + 1));
        spans.push(Span::styled(format!("{label} "), Style::new().fg(t.dim)));
        let vlen = value.chars().count();
        spans.push(Span::styled(value, Style::new().fg(*color)));
        // Pad the cell to the grid column so stats stay column-aligned.
        let used = lw + 1 + vlen;
        if used < cell {
            spans.push(Span::raw(" ".repeat(cell - used)));
        }
    }
    Line::from(spans)
}

/// r11: bordered panel wrapper for the side-band panels.
fn render_panel(area: Rect, title: &str, lines: Vec<Line<'static>>, f: &mut Frame, t: &Theme) {
    f.render_widget(
        widgets::panel(title, Style::new().fg(t.panel), Style::new().fg(t.accent2)),
        area,
    );
    let inner = crate::ui::inner(area);
    f.render_widget(Paragraph::new(lines), inner);
}

/// r11: placeholder GPU for the no-GPU-rows-but-CPU/RAM-data case —
/// keeps the panel composed with placeholders (rows never drop).
fn placeholder_gpu() -> GpuInfo {
    GpuInfo {
        index: 0,
        name: None,
        arch: None,
        fan: None,
        util: None,
        temp: None,
        power: None,
        power_limit: None,
        mem_used: None,
        mem_total: None,
        pcie_rx_mb: None,
        pcie_tx_mb: None,
        sm_clock: None,
        mem_clock: None,
        throttle: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Instance;
    use crate::ui::{hardware, theme};
    use ratatui::{Terminal, backend::TestBackend};

    fn gib(v: f64) -> f64 {
        v * 1024f64.powi(3)
    }

    /// r11 sample: mirrors the live engine shape — dynamic hardware
    /// rows + `hardware_static` (name/cores/driver/CUDA) + ram_parts.
    fn sample_app() -> App {
        let mut app = App::new(vec![Instance::new("t", "http://x")]);
        app.apply_metrics(
            0,
            &serde_json::json!({
                "hardware": {
                    "cpu": 24.0,
                    "ram_used": gib(21.4),
                    "ram_total": gib(31.2),
                    "cpu_ccd": [52.0, 49.5],
                    "ram_parts": { "experts": gib(17.5) },
                    "gpus": [{
                        "index": 0, "util": 78, "temp": 46.0, "power": 210.0,
                        "power_limit": 360.0, "sm_clock": 2880,
                        "mem_used": gib(13.6), "mem_total": gib(16.3),
                        "pcie_rx_mb": 14.0, "pcie_tx_mb": 7.0, "throttle": ""
                    }]
                },
                "hardware_static": {
                    "gpus": [{ "index": 0, "name": "NVIDIA GeForce RTX 5080" }],
                    "cpu_name": "AMD Ryzen 9 5900X 12-Core Processor",
                    "cores": 12, "threads": 24,
                    "driver": "590.42.03", "cuda": "13.5"
                },
                "engine": { "expert_slots": 28, "expert_total": 30 }
            }),
        );
        app
    }

    /// Render a hardware panel function into a TestBackend and return
    /// (text, per-cell fg colours) for assertions.
    fn render_with(
        app: &App,
        width: u16,
        height: u16,
        draw: impl FnOnce(&App, Rect, &mut Frame, &Theme),
    ) -> (String, Vec<Vec<Color>>) {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|f| {
                let area = Rect::new(0, 0, width, height);
                draw(app, area, f, theme::theme(0));
            })
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let text: String = buf
            .content()
            .chunks(width as usize)
            .map(|row| row.iter().map(|c| c.symbol()).collect::<String>())
            .collect::<Vec<String>>()
            .join("\n");
        let colors: Vec<Vec<Color>> = buf
            .content()
            .chunks(width as usize)
            .map(|row| row.iter().map(|c| c.fg).collect())
            .collect();
        (text, colors)
    }

    fn render_gpu(app: &App, width: u16, height: u16) -> (String, Vec<Vec<Color>>) {
        render_with(app, width, height, |app, area, f, t| {
            hardware::render(app, area, f, t, height);
        })
    }

    fn render_side(app: &App, width: u16, height: u16) -> (String, Vec<Vec<Color>>) {
        render_with(app, width, height, |app, area, f, t| {
            hardware::render_side_panels(app, area, f, t);
        })
    }

    #[test]
    fn gpu_head_carries_model_name_and_subline() {
        let app = sample_app();
        let (text, _) = render_gpu(&app, 100, 14);
        // r11: the GPU model name is the panel head (owner ask).
        assert!(
            text.contains("NVIDIA GeForce RTX 5080"),
            "missing GPU model-name head: {text:?}"
        );
        // Sub-line: architecture · driver · CUDA (arch unreported -> n/a).
        assert!(
            text.contains("n/a \u{00b7} driver 590.42.03 \u{00b7} CUDA 13.5"),
            "missing GPU sub-line: {text:?}"
        );
    }

    #[test]
    fn gpu_labelled_meters_and_stats_grid() {
        let app = sample_app();
        let (text, _) = render_gpu(&app, 100, 14);
        // Labelled meter bars per the mockup.
        assert!(
            text.contains("GPU utilization") && text.contains("78%"),
            "missing util meter: {text:?}"
        );
        assert!(
            text.contains("VRAM \u{2014} 13.6 / 16.3GiB") && text.contains("83%"),
            "missing VRAM meter: {text:?}"
        );
        // Cube meters render (filled vs unfilled).
        assert!(text.contains('\u{25b0}'), "missing filled cubes: {text:?}");
        assert!(
            text.contains('\u{25b1}'),
            "missing unfilled cubes: {text:?}"
        );
        // Stats grid: Temp / Power (used/limit) / Core clock / Fan.
        assert!(
            text.contains("Temp 46\u{b0}C"),
            "missing temp stat: {text:?}"
        );
        assert!(
            text.contains("Power 210 / 360W"),
            "missing power stat: {text:?}"
        );
        assert!(
            text.contains("Core clock 2880 MHz"),
            "missing core-clock stat: {text:?}"
        );
        // Fan unreported -> placeholder, row never drops.
        assert!(text.contains("Fan \u{2014}"), "missing fan stat: {text:?}");
    }

    #[test]
    fn cpu_panel_head_meter_stats() {
        let app = sample_app();
        let (text, _) = render_side(&app, 120, 9);
        // Head "CPU — <model>" + "<n> cores" sub.
        assert!(
            text.contains("CPU \u{2014} AMD Ryzen 9 5900X 12-Core Processor"),
            "missing CPU head: {text:?}"
        );
        assert!(text.contains("12 cores"), "missing cores sub: {text:?}");
        // Utilization meter.
        assert!(
            text.contains("Utilization") && text.contains("24%"),
            "missing CPU util meter: {text:?}"
        );
        // Stats: Temp from cpu_ccd max; Power/Clock unreported -> em dash.
        assert!(
            text.contains("Temp 52\u{b0}C"),
            "missing CPU temp: {text:?}"
        );
        assert!(
            text.contains("Power \u{2014}") && text.contains("Clock \u{2014}"),
            "missing CPU power/clock placeholders: {text:?}"
        );
    }

    #[test]
    fn memory_panel_head_meters_stats() {
        let app = sample_app();
        let (text, _) = render_side(&app, 120, 9);
        // Head "Memory — <capacity> <type>" (type unreported -> n/a) +
        // "host RAM" sub.
        assert!(
            text.contains("Memory \u{2014} 31.2 GiB n/a"),
            "missing Memory head: {text:?}"
        );
        assert!(text.contains("host RAM"), "missing host-RAM sub: {text:?}");
        // Used meter.
        assert!(
            text.contains("Used \u{2014} 21.4 / 31.2GiB") && text.contains("69%"),
            "missing used meter: {text:?}"
        );
        // Swap meter row present with placeholders while unreported.
        assert!(
            text.contains("Swap \u{2014} n/a"),
            "missing swap meter row: {text:?}"
        );
        // ram-experts stat rendered; engine RSS unreported -> n/a.
        assert!(
            text.contains("ram-experts 17.5 GiB"),
            "missing ram-experts stat: {text:?}"
        );
        assert!(
            text.contains("engine RSS n/a"),
            "missing engine-RSS placeholder: {text:?}"
        );
    }

    #[test]
    fn placeholders_keep_rows_when_fields_unreported() {
        // r8/r9/r11 discipline: minimal metrics still render every
        // composition slot with placeholders.
        let mut app = App::new(vec![Instance::new("t", "http://x")]);
        app.apply_metrics(
            0,
            &serde_json::json!({
                "hardware": { "cpu": 1.0, "gpus": [{ "index": 0 }] }
            }),
        );
        let (text, _) = render_gpu(&app, 90, 14);
        assert!(
            text.contains("GPU 0"),
            "missing GPU head fallback: {text:?}"
        );
        assert!(
            text.contains("n/a \u{00b7} n/a \u{00b7} n/a"),
            "missing sub-line placeholders: {text:?}"
        );
        assert!(
            text.contains("GPU utilization") && text.contains("n/a"),
            "util meter dropped: {text:?}"
        );
        assert!(
            text.contains("VRAM \u{2014} n/a"),
            "VRAM meter dropped: {text:?}"
        );
        assert!(
            text.contains("Temp \u{2014}")
                && text.contains("Power \u{2014}")
                && text.contains("Core clock n/a")
                && text.contains("Fan \u{2014}"),
            "stats grid dropped: {text:?}"
        );
        let (side, _) = render_side(&app, 90, 9);
        assert!(
            side.contains("CPU \u{2014} n/a") && side.contains("n/a"),
            "CPU head degraded: {side:?}"
        );
        assert!(
            side.contains("Memory \u{2014} n/a n/a"),
            "Memory head degraded: {side:?}"
        );
        assert!(
            side.contains("Swap \u{2014} n/a"),
            "swap row dropped: {side:?}"
        );
    }

    #[test]
    fn width_smoke_no_overflow() {
        // Keep the r7-r10 width-smoke coverage: every width renders
        // without row overflow (heads/meters/stats stay inside).
        for width in [80u16, 100, 120, 140, 200] {
            let app = sample_app();
            let (text, _) = render_gpu(&app, width, 14);
            for line in text.lines() {
                assert!(
                    line.chars().count() <= width as usize,
                    "GPU row overflow at {width} cols: {line:?}"
                );
            }
            let (side, _) = render_side(&app, width, 9);
            for line in side.lines() {
                assert!(
                    line.chars().count() <= width as usize,
                    "side row overflow at {width} cols: {line:?}"
                );
            }
        }
    }

    #[test]
    fn tight_height_trims_pairwise() {
        // Trim order: stats -> VRAM pair -> sub-line; the head always
        // survives, no panic at extreme tightness.
        let app = sample_app();
        let (text, _) = render_gpu(&app, 80, 8);
        assert!(
            text.contains("NVIDIA GeForce RTX 5080"),
            "tight: head lost: {text:?}"
        );
        let (text2, _) = render_gpu(&app, 80, 5);
        assert!(
            text2.contains("NVIDIA GeForce RTX 5080"),
            "very tight: head lost: {text2:?}"
        );
        let (text3, _) = render_gpu(&app, 80, 2);
        assert!(!text3.is_empty(), "extreme tight produced nothing");
    }

    #[test]
    fn stat_value_colours_per_kind() {
        let t = theme::theme(0);
        let app = sample_app();
        let (_, colors) = render_gpu(&app, 100, 14);
        // The stats row carries the kind colours (temp blue, power
        // cyan, clock accent2, fan good-green).
        let stats_row = colors
            .iter()
            .find(|row| row.contains(&t.temp) && row.contains(&t.power))
            .expect("stats row with temp+power colours");
        assert!(stats_row.contains(&t.accent2), "clock stat not accent2");
        assert!(stats_row.contains(&t.good), "fan stat not good");
        // Meter rows carry their kind colours.
        assert!(
            colors.iter().any(|row| row.contains(&t.mem)),
            "VRAM meter not mem-coloured"
        );
        assert!(
            colors.iter().any(|row| row.contains(&t.accent)),
            "util meter not accent-coloured"
        );
    }

    #[test]
    fn pending_when_no_data() {
        let app = App::new(vec![Instance::new("t", "http://x")]);
        let (text, _) = render_gpu(&app, 80, 10);
        assert!(text.contains("Hardware data pending..."), "{text:?}");
    }
}
