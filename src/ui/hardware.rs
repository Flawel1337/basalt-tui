//! HARDWARE tab (r11 mockup fidelity): the composition mirrors
//! `mockups/hardware.html` — a full-width GPU panel whose head carries
//! the GPU MODEL NAME with a resolved-segments sub-line (driver · CUDA),
//! labelled meter bars ("GPU utilization — 78%", "VRAM — 13.6 / 16.3
//! GiB — 83%") and a stats grid (Temp / Power / Core clock / Fan); CPU
//! and Memory panels side by side (head + capacity segments, utilization
//! meter, stats — Memory adds the swap meter and the ram-experts stat); the
//! experts mosaic below is composed by the content band in `ui::mod`
//! (see `experts_map`).
//!
//! r13 discipline: unresolvable sources DROP their segment (no `n/a`
//! strings) — the engine reports no GPU-architecture, no CPU
//! power/clock and no fan field, so those never render; the swap meter
//! falls back to host /proc/meminfo when the engine reports `swap:
//! null`. Trim order on short panels drops the least important
//! segments first (stats, then meter pairs, then the sub-line; the
//! head always survives) and keeps meter pairs intact.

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
        // r13: segment-wise packing keeps meter pairs intact while
        // trimming on short panels — least important segments drop
        // first (stats, then meters, then the sub-line); the head
        // always survives.
        for seg in gpu_segments(g, inst, width, t) {
            if used + seg.len() > avail {
                break;
            }
            used += seg.len();
            lines.extend(seg);
        }
    }
    f.render_widget(Paragraph::new(lines), inner);
}

/// r13: one GPU's mockup block as trimmable segments — head (model
/// name), sub-line (RESOLVED segments only: driver · CUDA), the two
/// labelled meter bars and the stats grid. Unresolvable segments drop
/// entirely (r13 policy: unresolvable → remove, never `n/a`); the head
/// keeps a composed fallback when the engine reports no name.
fn gpu_segments(g: &GpuInfo, inst: &Instance, width: usize, t: &Theme) -> Vec<Vec<Line<'static>>> {
    let mut segs: Vec<Vec<Line<'static>>> = Vec::with_capacity(5);
    // Head: the GPU model name (the owner's r11 ask) — fallback keeps
    // the slot composed when the engine reports no name.
    let name = g.name.clone().unwrap_or_else(|| format!("GPU {}", g.index));
    segs.push(vec![Line::from(Span::styled(
        name,
        Style::new().fg(t.fg).add_modifier(Modifier::BOLD),
    ))]);
    // Sub-line: resolved segments only — the engine reports no GPU
    // architecture field, so that segment drops instead of showing
    // `n/a` (r13 policy). The line drops entirely when nothing
    // resolves.
    let sub: Vec<String> = [
        inst.driver.as_ref().map(|d| format!("driver {d}")),
        inst.cuda.as_ref().map(|c| format!("CUDA {c}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !sub.is_empty() {
        segs.push(vec![Line::from(Span::styled(
            sub.join(" \u{00b7} "),
            Style::new().fg(t.dim),
        ))]);
    }
    // Labelled meter bars: "GPU utilization — 78%" and the VRAM pair —
    // each meter drops when its source does not resolve.
    if let Some(u) = g.util {
        segs.push(meter_lines(
            "GPU utilization".to_string(),
            format::percent(u),
            u / 100.0,
            t.accent,
            width,
            t,
        ));
    }
    if let (Some(u), Some(tt)) = (g.mem_used, g.mem_total)
        && tt > 0.0
    {
        segs.push(meter_lines(
            format!("VRAM \u{2014} {}", format::mem(g.mem_used, g.mem_total)),
            format::percent(u / tt * 100.0),
            u / tt,
            t.mem,
            width,
            t,
        ));
    }
    // Stats grid: resolved stats only (Temp / Power / Core clock) — the
    // engine reports no fan field, so that segment drops (r13 policy).
    let mut stats: Vec<(&str, String, Color)> = Vec::with_capacity(3);
    if g.temp.is_some() {
        stats.push(("Temp", format::temp(g.temp), t.temp));
    }
    if g.power.is_some() || g.power_limit.is_some() {
        stats.push(("Power", format::power(g.power, g.power_limit), t.power));
    }
    if let Some(c) = g.sm_clock {
        stats.push(("Core clock", format!("{c} MHz"), t.accent2));
    }
    if !stats.is_empty() {
        segs.push(vec![stats_line(&stats, width, t)]);
    }
    segs
}

/// r13 middle band: CPU + Memory panels side by side (1-col gutter).
/// Each panel follows the mockup head + sub + labelled meter(s) +
/// stats-grid composition; Memory adds the swap meter (engine field
/// first, host /proc/meminfo fallback in the state layer) and the
/// ram-experts stat. Unresolvable segments drop entirely (r13 policy:
/// unresolvable → remove, never `n/a`) — swap alone keeps its row as
/// an em-dash placeholder when neither source resolves.
pub fn render_side_panels(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let split = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(1), // gutter
        Constraint::Min(0),
    ])
    .split(area);
    let inst = app.active_instance();
    let width = crate::ui::inner(split[0]).width as usize;
    // CPU panel: head "CPU — <model>" (model segment drops while the
    // engine reports none; the model name already carries the core
    // count, so there is no separate cores sub-line), utilization meter
    // ONLY when the engine reports cpu util, and the Temp stat from
    // `cpu_temp` (r14: host hwmon k10temp/coretemp — the engine reports
    // no CPU temp field and `cpu_ccd` is per-CCD UTILIZATION, not
    // temperature). r13: the engine reports no CPU power/clock fields,
    // so those stats never render.
    let mut lines: Vec<Line<'static>> = Vec::new();
    let head = match inst.cpu_name.clone() {
        Some(name) => format!("CPU \u{2014} {name}"),
        None => "CPU".to_string(),
    };
    lines.push(Line::from(Span::styled(
        head,
        Style::new().fg(t.fg).add_modifier(Modifier::BOLD),
    )));
    if let Some(u) = inst.cpu_util {
        lines.extend(meter_lines(
            "Utilization".to_string(),
            format::percent(u),
            u / 100.0,
            t.accent2,
            width,
            t,
        ));
    }
    // r14: CPU temp from the host hwmon (cpu_temp); drops gracefully
    // when no sensor resolves (no `n/a`).
    if let Some(ct) = inst.cpu_temp {
        lines.push(stats_line(
            &[("Temp", format::temp(Some(ct)), t.temp)],
            width,
            t,
        ));
    }
    render_panel(split[0], "CPU", lines, f, t);

    // Memory panel: r13 dedup — no "Memory —" head label (the panel
    // title already says Memory) and no "host RAM" sub-line; the head
    // carries the capacity info only (resolved segments; the type
    // segment drops while the engine reports none).
    let width = crate::ui::inner(split[2]).width as usize;
    let mut lines: Vec<Line<'static>> = Vec::new();
    let head_segs: Vec<String> = [inst.ram_total.map(format::size), inst.ram_type.clone()]
        .into_iter()
        .flatten()
        .collect();
    if !head_segs.is_empty() {
        lines.push(Line::from(Span::styled(
            head_segs.join(" "),
            Style::new().fg(t.fg).add_modifier(Modifier::BOLD),
        )));
    }
    // Used + swap meter bars — each drops while its source does not
    // resolve, EXCEPT swap: placeholder discipline keeps the swap row
    // (em-dash value, empty bar) when neither the engine nor the host
    // fallback resolves.
    if let (Some(u), Some(tt)) = (inst.ram_used, inst.ram_total)
        && tt > 0.0
    {
        lines.extend(meter_lines(
            format!(
                "Used \u{2014} {}",
                format::mem(inst.ram_used, inst.ram_total)
            ),
            format::percent(u / tt * 100.0),
            u / tt,
            t.mem,
            width,
            t,
        ));
    }
    match (inst.swap_used, inst.swap_total) {
        (Some(u), Some(tt)) if tt > 0.0 => lines.extend(meter_lines(
            format!(
                "Swap \u{2014} {}",
                format::mem(inst.swap_used, inst.swap_total)
            ),
            format::percent(u / tt * 100.0),
            u / tt,
            t.power,
            width,
            t,
        )),
        _ => lines.extend(meter_lines(
            "Swap".to_string(),
            "\u{2014}".to_string(),
            0.0,
            t.power,
            width,
            t,
        )),
    }
    // ram-experts stat — drops while the engine reports no ram_parts.
    if let Some(exp) = inst.ram_experts_bytes {
        lines.push(stats_line(
            &[("ram-experts", format::size(exp), t.ember)],
            width,
            t,
        ));
    }
    render_panel(split[2], "Memory", lines, f, t);
}

/// r13: one labelled meter bar — the mockup `.hw-bar`: a dim label with
/// the value right-aligned on one row, then the fluid bracketed bar
/// (`widgets::bar_str`, the Slots-tab style) sized to span exactly the
/// panel inner width beneath it (respect the border; no overflow).
fn meter_lines(
    label: String,
    value: String,
    frac: f64,
    color: Color,
    width: usize,
    t: &Theme,
) -> Vec<Line<'static>> {
    // The value keeps its natural width (right-aligned via the padded
    // label); truncate_pad would pad it to the full width and starve
    // the label, so clip it manually instead.
    let vw = value.chars().count().min(width);
    let label_row = Line::from(vec![
        Span::styled(
            widgets::truncate_pad(&label, width.saturating_sub(vw)),
            Style::new().fg(t.dim),
        ),
        Span::styled(widgets::truncate_pad(&value, vw), Style::new().fg(t.fg)),
    ]);
    // Slots-tab bar style: bracketed fluid bar — brackets + fill span
    // exactly the inner width (no border overflow).
    let bar_row = Line::from(Span::styled(
        widgets::bar_str(frac, width.saturating_sub(2), true),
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

/// r13: placeholder GPU for the no-GPU-rows-but-CPU/RAM-data case —
/// keeps the panel composed; unresolvable segments drop and the head
/// keeps its composed fallback.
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
                    "cpu_temp": 54.0,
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
        // r13 sub-line: RESOLVED segments only — driver · CUDA. The
        // engine reports no GPU-architecture field, so that segment is
        // dropped (no `n/a`).
        assert!(
            text.contains("driver 590.42.03 \u{00b7} CUDA 13.5"),
            "missing GPU sub-line: {text:?}"
        );
        assert!(
            !text.contains("n/a"),
            "unresolvable segment leaked as n/a: {text:?}"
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
        // r13: Slots-tab bracketed fluid bars (widgets::bar_str) —
        // brackets + filled/unfilled fluid glyphs, not cube segments.
        assert!(
            text.contains('[') && text.contains(']'),
            "missing bracketed bar: {text:?}"
        );
        assert!(text.contains('\u{2588}'), "missing filled bar: {text:?}");
        assert!(text.contains('\u{2591}'), "missing unfilled bar: {text:?}");
        // Stats grid: resolved stats only (Temp / Power / Core clock);
        // the engine reports no fan field, so the fan segment drops.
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
        assert!(
            !text.contains("Fan"),
            "unresolvable fan stat leaked: {text:?}"
        );
    }

    #[test]
    fn cpu_panel_head_meter_stats() {
        let app = sample_app();
        let (text, _) = render_side(&app, 120, 9);
        // Head "CPU — <model>"; the model name carries the core count,
        // so no separate "<n> cores" sub-line renders.
        assert!(
            text.contains("CPU \u{2014} AMD Ryzen 9 5900X 12-Core Processor"),
            "missing CPU head: {text:?}"
        );
        assert!(
            !text.contains(" cores"),
            "redundant cores sub-line leaked: {text:?}"
        );
        // Utilization meter (hardware.cpu resolves).
        assert!(
            text.contains("Utilization") && text.contains("24%"),
            "missing CPU util meter: {text:?}"
        );
        // r14: Temp resolves from cpu_temp (host hwmon k10temp/coretemp);
        // the engine reports no CPU power/clock fields, so those stats
        // never render. cpu_ccd is per-CCD utilization, not temperature.
        assert!(
            text.contains("Temp 54\u{b0}C"),
            "missing CPU temp: {text:?}"
        );
        assert!(
            !text.contains("Power") && !text.contains("Clock"),
            "unresolvable CPU power/clock stats leaked: {text:?}"
        );
    }

    #[test]
    fn memory_panel_head_meters_stats() {
        let app = sample_app();
        let (text, _) = render_side(&app, 120, 9);
        // r13 dedup: no "Memory —" head label (the panel title says
        // Memory) and no "host RAM" sub-line — the head carries the
        // capacity info only.
        assert!(
            text.contains("31.2 GiB"),
            "missing Memory capacity head: {text:?}"
        );
        assert!(
            !text.contains("Memory \u{2014}") && !text.contains("host RAM"),
            "Memory head dedup leaked: {text:?}"
        );
        // Used meter.
        assert!(
            text.contains("Used \u{2014} 21.4 / 31.2GiB") && text.contains("69%"),
            "missing used meter: {text:?}"
        );
        // Swap meter row always present (r13 placeholder discipline):
        // real numbers when a source resolves, em-dash placeholder
        // when neither the engine nor the host fallback does.
        assert!(text.contains("Swap"), "missing swap meter row: {text:?}");
        assert!(
            !text.contains("n/a"),
            "unresolvable segment leaked as n/a: {text:?}"
        );
        // ram-experts stat rendered; the engine reports no engine-RSS
        // field, so that stat drops (r13 policy).
        assert!(
            text.contains("ram-experts 17.5 GiB"),
            "missing ram-experts stat: {text:?}"
        );
        assert!(
            !text.contains("engine RSS"),
            "unresolvable engine-RSS stat leaked: {text:?}"
        );
    }

    /// r13: the swap meter renders engine-reported swap verbatim — the
    /// engine field resolves ahead of the host /proc/meminfo fallback.
    #[test]
    fn swap_meter_engine_field_first() {
        let mut app = App::new(vec![Instance::new("t", "http://x")]);
        app.apply_metrics(
            0,
            &serde_json::json!({
                "hardware": { "cpu": 5.0 },
                "swap": { "used": gib(2.0), "total": gib(8.0) }
            }),
        );
        let (text, _) = render_side(&app, 120, 9);
        assert!(
            text.contains("Swap \u{2014} 2.0 / 8.0GiB"),
            "engine swap values missing: {text:?}"
        );
        assert!(text.contains("25%"), "swap percent missing: {text:?}");
    }

    #[test]
    fn placeholders_keep_rows_when_fields_unreported() {
        // r13 discipline: minimal metrics still keep the composition
        // — but unresolvable segments DROP (no `n/a` strings); only the
        // structural head fallbacks and the swap placeholder row remain.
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
        // No sub-line/meters/stats while nothing but the index reports.
        assert!(
            !text.contains("n/a") && !text.contains("driver") && !text.contains("CUDA"),
            "unresolvable GPU segments leaked: {text:?}"
        );
        let (side, _) = render_side(&app, 90, 9);
        assert!(
            side.contains("CPU") && side.contains("Utilization"),
            "CPU head/util degraded: {side:?}"
        );
        // Swap row kept as the em-dash placeholder when neither the
        // engine nor the host fallback resolves (here: no ram data at
        // all, so the placeholder path is what remains).
        assert!(side.contains("Swap"), "swap row dropped: {side:?}");
        assert!(
            !side.contains("n/a"),
            "unresolvable side segments leaked as n/a: {side:?}"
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
        // cyan, clock accent2 — r13: the fan segment drops while the
        // engine reports no fan field).
        let stats_row = colors
            .iter()
            .find(|row| row.contains(&t.temp) && row.contains(&t.power))
            .expect("stats row with temp+power colours");
        assert!(stats_row.contains(&t.accent2), "clock stat not accent2");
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
