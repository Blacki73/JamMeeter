/// Simple theme mapping of the original CSS variables used by the Svelte UI.
/// The values are hard‑coded because the project ships with bundled fonts and
/// colors that were extracted from `tokens.css`.

use iced::{Color, Theme};

pub struct AppTheme {
    pub bg0: Color,
    pub bg1: Color,
    pub bg2: Color,
    pub bg3: Color,
    pub bg4: Color,
    pub border0: Color,
    pub border1: Color,
    pub accent: Color,
    // Meter specific colors
    pub meter_green: Color,
    pub meter_amber: Color,
    pub meter_red: Color,
    pub text1: Color,
    pub text2: Color,
    pub text3: Color,
}

impl AppTheme {
    /// Create a theme from the hard‑coded CSS values.
    pub fn new() -> Self {
        // Colors are taken directly from `tokens.css`.
        Self {
            bg0: Color::from_rgb8(0x0A, 0x0B, 0x0D),
            bg1: Color::from_rgb8(0x12, 0x13, 0x17),
            bg2: Color::from_rgb8(0x17, 0x18, 0x1D),
            bg3: Color::from_rgb8(0x1E, 0x20, 0x26),
            bg4: Color::from_rgb8(0x26, 0x29, 0x32),
            border0: Color::from_rgb8(0x26, 0x28, 0x2F),
            border1: Color::from_rgb8(0x34, 0x37, 0x3F),
            accent: Color::from_rgb8(0xFF, 0xB0, 0x20),
            meter_green: Color::from_rgb8(0x2B, 0xD9, 0x6A),
            meter_amber: Color::from_rgb8(0xF5, 0xB8, 0x00),
            meter_red: Color::from_rgb8(0xFF, 0x45, 0x3A),
            text1: Color::from_rgb8(0xE8, 0xEA, 0xED),
            text2: Color::from_rgb8(0x9B, 0xA1, 0xAB),
            text3: Color::from_rgb8(0x5C, 0x61, 0x6B),
        }
    }

    /// Helper to convert the theme into an iced `Theme`.
    pub fn iced_theme(&self) -> Theme {
        // We use the default light theme but override colors via a custom
        // style. The actual styling is done in the widgets where the theme
        // instance is passed.
        Theme::Light
    }
}
