//! Thema-Farben: Amber-Akzent #FFB020 aus den Design-Tokens.

use iced::{Color, Theme};

pub const ACCENT: Color = Color {
    r: 1.0,
    g: 0.690,
    b: 0.125,
    a: 1.0,
};

pub fn mixer_theme() -> Theme {
    let mut palette = Theme::Dark.palette();
    palette.primary = ACCENT;
    Theme::custom("LinuxMeeter", palette)
}
