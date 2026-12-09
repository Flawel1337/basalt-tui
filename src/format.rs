//! Display formatters: tok/s, sizes, durations, percentages, clock times.

/// Tokens/sec with thousands separators; adaptive decimals. `None` -> em dash.
pub fn tok_s(v: Option<f64>) -> String {
    match v {
        Some(x) if x.is_finite() && x >= 0.0 => {
            if x >= 1000.0 {
                let s = (x.round() as i64).to_string();
                let mut out = String::new();
                for (idx, c) in s.chars().enumerate() {
                    if idx > 0 && (s.len() - idx) % 3 == 0 {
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
            if idx > 0 && (s.len() - idx) % 3 == 0 {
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
}
