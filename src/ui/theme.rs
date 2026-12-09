//! Color palettes; `t` cycles through them.

use ratatui::style::Color;

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub fg: Color,
    pub bg: Color,
    pub dim: Color,
    /// r5 chrome: darker band background for the title bar / tab bar /
    /// footer (mockup `--bar`).
    pub bar: Color,
    /// r5 chrome: quietest text tier — hero tag, tab-bar right hints,
    /// footer separators (mockup `--dimmer`).
    pub dimmer: Color,
    pub accent: Color,
    pub accent2: Color,
    pub good: Color,
    pub warn: Color,
    pub bad: Color,
    pub panel: Color,
    pub spark: Color,
    /// v2.1 experts-map "ember edge": looked up from RAM in the last second.
    pub ember: Color,
    /// v4 hardware value colours: temperature (blue-ish), power (cyan-ish),
    /// memory (violet-ish); percent values use `accent` (green).
    pub temp: Color,
    pub power: Color,
    pub mem: Color,
}

pub const THEME_COUNT: usize = 3;

pub const THEMES: [Theme; THEME_COUNT] = [
    // strata-green-on-dark (default): strata monitor / btop feel.
    Theme {
        name: "strata",
        fg: Color::Rgb(0xd8, 0xde, 0xe9),
        bg: Color::Rgb(0x1a, 0x1b, 0x26),
        dim: Color::Rgb(0x5c, 0x63, 0x74),
        bar: Color::Rgb(0x16, 0x17, 0x1f),
        dimmer: Color::Rgb(0x41, 0x46, 0x5a),
        accent: Color::Rgb(0x7e, 0xc6, 0x99),
        accent2: Color::Rgb(0x89, 0xb4, 0xfa),
        good: Color::Rgb(0xa6, 0xe3, 0xa1),
        warn: Color::Rgb(0xf9, 0xe2, 0x6b),
        bad: Color::Rgb(0xf3, 0x8b, 0xa8),
        panel: Color::Rgb(0x58, 0x5f, 0x73),
        spark: Color::Rgb(0x7e, 0xc6, 0x99),
        ember: Color::Rgb(0xf3, 0x8c, 0x5a),
        temp: Color::Rgb(0x89, 0xb4, 0xfa),
        power: Color::Rgb(0x7d, 0xd3, 0xc4),
        mem: Color::Rgb(0xcb, 0xa6, 0xf7),
    },
    // btop multicolor alt: cyan/violet accents on near-black.
    Theme {
        name: "btop",
        fg: Color::Rgb(0xda, 0xd7, 0xda),
        bg: Color::Rgb(0x12, 0x13, 0x18),
        dim: Color::Rgb(0x61, 0x64, 0x71),
        bar: Color::Rgb(0x0d, 0x0e, 0x13),
        dimmer: Color::Rgb(0x46, 0x4a, 0x58),
        accent: Color::Rgb(0x89, 0xd4, 0xeb),
        accent2: Color::Rgb(0xc3, 0xa4, 0xf0),
        good: Color::Rgb(0x8b, 0xd9, 0xaa),
        warn: Color::Rgb(0xf2, 0xcd, 0x5c),
        bad: Color::Rgb(0xec, 0x86, 0x86),
        panel: Color::Rgb(0x4c, 0x56, 0x6b),
        spark: Color::Rgb(0x89, 0xd4, 0xeb),
        ember: Color::Rgb(0xef, 0x8a, 0x62),
        temp: Color::Rgb(0x8a, 0xb4, 0xf7),
        power: Color::Rgb(0x6f, 0xd6, 0xc9),
        mem: Color::Rgb(0xc9, 0xa7, 0xf5),
    },
    // amber mono: single-hue terminal nostalgia.
    Theme {
        name: "amber",
        fg: Color::Rgb(0xe8, 0xc9, 0x8a),
        bg: Color::Rgb(0x18, 0x14, 0x0c),
        dim: Color::Rgb(0x7a, 0x67, 0x45),
        bar: Color::Rgb(0x12, 0x0f, 0x08),
        dimmer: Color::Rgb(0x5a, 0x4b, 0x32),
        accent: Color::Rgb(0xf0, 0xb4, 0x5e),
        accent2: Color::Rgb(0xe8, 0xc9, 0x8a),
        good: Color::Rgb(0xd9, 0xc0, 0x7a),
        warn: Color::Rgb(0xf5, 0xd7, 0x6e),
        bad: Color::Rgb(0xe0, 0x7b, 0x5a),
        panel: Color::Rgb(0x6b, 0x5a, 0x3c),
        spark: Color::Rgb(0xf0, 0xb4, 0x5e),
        ember: Color::Rgb(0xe8, 0x83, 0x4a),
        temp: Color::Rgb(0xf5, 0xd7, 0x6e),
        power: Color::Rgb(0xe6, 0xcc, 0x98),
        mem: Color::Rgb(0xd9, 0xb8, 0xe8),
    },
];

pub fn theme(idx: usize) -> &'static Theme {
    &THEMES[idx % THEME_COUNT]
}
