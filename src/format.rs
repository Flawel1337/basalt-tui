//! Display formatters: tok/s, sizes, durations, percentages, clock times.

/// Tokens/sec with thousands separators; adaptive decimals. `None` -> em dash.
pub fn tok_s(v: Option<f64>) -> String {
    match v {
        Some(x) if x.is_finite() && x >= 0.0 => {
            if x >= 1000.0 {
                let s = (x.round() as i64).to_string();
                let mut out = String::new();
                for (idx, c) in s.chars().enumerate() {
                    if idx > 0 && (s.len() - idx).is_multiple_of(3) {
                        out.push(',');
                    }
                    out.push(c);
                }
                out
            } else {
                format!("{x:.1}")
            }
        }
        _ => "\u{2014}".into(),
    }
}

/// Integer with thousands separators, e.g. `38,578`.
pub fn count(v: i64) -> String {
    if v < 0 {
        format!("-{}", count(-v))
    } else {
        let s = v.to_string();
        let mut out = String::new();
        for (idx, c) in s.chars().enumerate() {
            if idx > 0 && (s.len() - idx).is_multiple_of(3) {
                out.push(',');
            }
            out.push(c);
        }
        out
    }
}

/// Byte count -> human size (`B`, `KiB`, `MiB`, `GiB`, `TiB`).
pub fn size(bytes: f64) -> String {
    if !bytes.is_finite() || bytes < 0.0 {
        return "\u{2014}".into();
    }
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut v = bytes;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 || v >= 100.0 {
        format!("{v:.0} {}", UNITS[u])
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

/// Seconds -> compact duration: `4.1 s`, `2.5 m`, `94.4 h`, `3.2 d`.
pub fn duration(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "\u{2014}".into();
    }
    if secs < 60.0 {
        format!("{secs:.1} s")
    } else if secs < 3600.0 {
        format!("{:.1} m", secs / 60.0)
    } else if secs < 86400.0 {
        format!("{:.1} h", secs / 3600.0)
    } else {
        format!("{:.1} d", secs / 86400.0)
    }
}

/// Compact count with K/M/B suffixes, e.g. `39K`, `1.5M`, `2.2B`.
pub fn compact_count(v: f64) -> String {
    if !v.is_finite() || v < 0.0 {
        return "\u{2014}".into();
    }
    if v < 1000.0 {
        format!("{v:.0}")
    } else if v < 1e6 {
        format!("{:.0}K", v / 1e3)
    } else if v < 1e9 {
        format!("{:.1}M", v / 1e6)
    } else {
        format!("{:.1}B", v / 1e9)
    }
}

/// Ratio (0..=1+) -> percent string, e.g. `97.3%`.
pub fn pct(ratio: f64) -> String {
    if !ratio.is_finite() {
        return "\u{2014}".into();
    }
    format!("{:.1}%", ratio * 100.0)
}

/// Unix epoch seconds -> `HH:MM:SS` (UTC day fraction).
pub fn clock(ts: f64) -> String {
    if !ts.is_finite() || ts <= 0.0 {
        return "\u{2014}".into();
    }
    let secs_of_day = (ts as i64).rem_euclid(86_400);
    format!(
        "{:02}:{:02}:{:02}",
        secs_of_day / 3600,
        (secs_of_day % 3600) / 60,
        secs_of_day % 60
    )
}

/// v7 hardware value formatters — one set reused by every view that shows
/// hardware numbers (hardware panel, hero GPU tile, compact fallback).
/// Tight units: no space between value and unit (`44°C`, `26 / 360W`,
/// `14.8 / 15.9GiB`).

/// Temperature: `44°C` (tight degree sign). `None` -> em dash.
pub fn temp(v: Option<f64>) -> String {
    match v {
        Some(x) if x.is_finite() => format!("{:.0}\u{b0}C", x),
        _ => "\u{2014}".into(),
    }
}

/// Power against its limit: `26 / 360W`; no limit -> `26W`; `None` -> em dash.
pub fn power(used: Option<f64>, limit: Option<f64>) -> String {
    match (used, limit) {
        (Some(u), Some(l)) if u.is_finite() && l.is_finite() && l > 0.0 => {
            format!("{:.0} / {:.0}W", u, l)
        }
        (Some(u), _) if u.is_finite() => format!("{:.0}W", u),
        _ => "\u{2014}".into(),
    }
}

/// Memory pair in one shared unit: `14.8 / 15.9GiB`. The unit is chosen
/// from the total so both sides read in the same scale; `None`-ish totals
/// fall back to em dash.
pub fn mem(used: Option<f64>, total: Option<f64>) -> String {
    match (used, total) {
        (Some(u), Some(t)) if u.is_finite() && t.is_finite() && t > 0.0 => {
            // Pick the unit from the total, then scale both values into it.
            let units = ["B", "KiB", "MiB", "GiB", "TiB"];
            let mut v = t;
            let mut idx = 0;
            while v >= 1024.0 && idx < units.len() - 1 {
                v /= 1024.0;
                idx += 1;
            }
            let factor = 1024f64.powi(idx as i32);
            format!("{:.1} / {:.1}{}", u / factor, v, units[idx])
        }
        _ => "\u{2014}".into(),
    }
}

/// Whole-percent usage value: `2%` (hardware-panel style, no decimals).
pub fn percent(v: f64) -> String {
    if v.is_finite() {
        format!("{:.0}%", v)
    } else {
        "\u{2014}".into()
    }
}

/// v8 requests-table formatters: K-notation token counts, TTFT and cache
/// hit%. Missing values render as `\u{2013}` (en dash) at callers via
/// `dash_or`; the concrete formatters guard non-finite/negative input the
/// same way.

/// Token count in K notation: `117.9K` for 117898, plain `980` below 1K.
pub fn k_tokens(v: i64) -> String {
    if v >= 1000 {
        format!("{:.1}K", v as f64 / 1000.0)
    } else {
        format!("{v}")
    }
}

/// Time-to-first-token: `0.34s` (two decimals, tight unit).
pub fn ttft(v: f64) -> String {
    if v.is_finite() && v >= 0.0 {
        format!("{:.2}s", v)
    } else {
        "\u{2013}".into()
    }
}

/// Cache hit ratio (0..=1) -> whole percent: `89%`.
pub fn hit_pct(v: f64) -> String {
    if v.is_finite() && v >= 0.0 {
        format!("{:.0}%", v * 100.0)
    } else {
        "\u{2013}".into()
    }
}

/// Apply `f` to `Some(v)`, otherwise the en-dash placeholder `\u{2013}`
/// (v8 missing-value convention for fixed-width table cells).
pub fn dash_or<T, F: Fn(T) -> String>(v: Option<T>, f: F) -> String {
    v.map(f).unwrap_or_else(|| "\u{2013}".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tok_s_formatting() {
        assert_eq!(tok_s(None), "\u{2014}");
        assert_eq!(tok_s(Some(301.6)), "301.6");
        assert_eq!(tok_s(Some(2001.0)), "2,001");
        assert_eq!(tok_s(Some(38578.4)), "38,578");
        assert_eq!(tok_s(Some(0.0)), "0.0");
        assert_eq!(tok_s(Some(-5.0)), "\u{2014}");
    }

    #[test]
    fn count_grouping() {
        assert_eq!(count(38578), "38,578");
        assert_eq!(count(999), "999");
        assert_eq!(count(1000), "1,000");
        assert_eq!(count(0), "0");
        assert_eq!(count(-1234), "-1,234");
    }

    #[test]
    fn size_formatting() {
        assert_eq!(size(15.9 * 1024.0), "15.9 KiB");
        assert_eq!(size(17_094_934_528.0), "15.9 GiB");
        assert_eq!(size(512.0 * 1024.0 * 1024.0), "512 MiB");
        assert_eq!(size(0.0), "0 B");
        assert_eq!(size(-1.0), "\u{2014}");
    }

    #[test]
    fn duration_formatting() {
        assert_eq!(duration(4.1), "4.1 s");
        assert_eq!(duration(150.0), "2.5 m");
        assert_eq!(duration(34_000.0), "9.4 h");
        assert_eq!(duration(340_000.0), "3.9 d");
        assert_eq!(duration(276_480.0), "3.2 d");
        assert_eq!(duration(-1.0), "\u{2014}");
    }

    #[test]
    fn compact_count_formatting() {
        assert_eq!(compact_count(0.0), "0");
        assert_eq!(compact_count(999.0), "999");
        assert_eq!(compact_count(39_000.0), "39K");
        assert_eq!(compact_count(262_144.0), "262K");
        assert_eq!(compact_count(1_500_000.0), "1.5M");
        assert_eq!(compact_count(2_200_000_000.0), "2.2B");
        assert_eq!(compact_count(-5.0), "\u{2014}");
    }

    #[test]
    fn pct_formatting() {
        assert_eq!(pct(0.973), "97.3%");
        assert_eq!(pct(1.0), "100.0%");
        assert_eq!(pct(f64::NAN), "\u{2014}");
    }

    #[test]
    fn clock_formatting() {
        assert_eq!(clock(39_634.0), "11:00:34");
        assert_eq!(clock(0.0), "\u{2014}");
    }

    /// v7: tight units — no space between value and unit.
    #[test]
    fn units_are_tight() {
        assert_eq!(temp(Some(44.0)), "44\u{b0}C");
        assert_eq!(power(Some(26.0), Some(360.0)), "26 / 360W");
        let gib = 1024.0 * 1024.0 * 1024.0;
        assert_eq!(mem(Some(14.8 * gib), Some(15.9 * gib)), "14.8 / 15.9GiB");
        assert_eq!(percent(2.4), "2%");
    }

    #[test]
    fn temp_space_degree_formatting() {
        assert_eq!(temp(Some(46.0)), "46\u{b0}C");
        assert_eq!(temp(Some(43.7)), "44\u{b0}C");
        assert_eq!(temp(None), "\u{2014}");
        assert_eq!(temp(Some(f64::NAN)), "\u{2014}");
    }

    #[test]
    fn power_watt_formatting() {
        assert_eq!(power(Some(35.0), Some(360.0)), "35 / 360W");
        assert_eq!(power(Some(120.4), None), "120W");
        assert_eq!(power(None, Some(360.0)), "\u{2014}");
        assert_eq!(power(Some(0.0), Some(0.0)), "0W");
    }

    #[test]
    fn mem_pair_shared_unit() {
        let gib = 1024.0 * 1024.0 * 1024.0;
        assert_eq!(mem(Some(14.8 * gib), Some(15.9 * gib)), "14.8 / 15.9GiB");
        assert_eq!(mem(Some(34.4 * gib), Some(62.7 * gib)), "34.4 / 62.7GiB");
        // Unit chosen from the total; both sides scaled into it.
        assert_eq!(
            mem(
                Some(512.0 * 1024.0 * 1024.0),
                Some(1024.0 * 1024.0 * 1024.0)
            ),
            "0.5 / 1.0GiB"
        );
        assert_eq!(mem(None, Some(16.0 * gib)), "\u{2014}");
        assert_eq!(mem(Some(1.0), Some(0.0)), "\u{2014}");
    }

    /// v8: requests-table formatters — K notation, TTFT, hit%, dash missing.
    #[test]
    fn k_notation_and_ttft_hit() {
        assert_eq!(k_tokens(117898), "117.9K");
        assert_eq!(k_tokens(980), "980");
        assert_eq!(k_tokens(1000), "1.0K");
        assert_eq!(k_tokens(0), "0");
        assert_eq!(ttft(0.34), "0.34s");
        assert_eq!(ttft(1.5), "1.50s");
        assert_eq!(hit_pct(0.889), "89%");
        assert_eq!(hit_pct(1.0), "100%");
        assert_eq!(hit_pct(f64::NAN), "\u{2013}");
        assert_eq!(ttft(-1.0), "\u{2013}");
        // Missing-value helper: None -> en-dash placeholder, Some -> f(v).
        assert_eq!(dash_or(None::<i64>, k_tokens), "\u{2013}");
        assert_eq!(dash_or(Some(117898), k_tokens), "117.9K");
        assert_eq!(dash_or(None::<f64>, ttft), "\u{2013}");
    }

    #[test]
    fn percent_whole_number() {
        assert_eq!(percent(2.0), "2%");
        assert_eq!(percent(100.0), "100%");
        assert_eq!(percent(42.6), "43%");
        assert_eq!(percent(f64::NAN), "\u{2014}");
    }
}
