//! Bausteine der plastischen Stile (`KnobStyle::Dome`, `CapStyle::Grip`):
//! Aufhellen/Abdunkeln einer Theme-Farbe und lineare Verläufe für die
//! Canvas. Nur Farben aus dem Theme, gemischt mit Weiß/Schwarz.

use iced::widget::canvas::{gradient, Fill, Gradient};
use iced::{Color, Point};

use crate::theme::tokens::mix;

const WHITE: Color = Color::WHITE;
const BLACK: Color = Color::BLACK;

/// `f` > 0 hellt zu Weiß auf, `f` < 0 dunkelt zu Schwarz ab (|f| ≤ 1).
pub fn shade(c: Color, f: f32) -> Color {
    if f >= 0.0 {
        mix(c, WHITE, f.min(1.0))
    } else {
        mix(c, BLACK, (-f).min(1.0))
    }
}

/// Linearer Verlauf von `from` nach `to` mit gleichmäßig verteilten Farben.
pub fn linear(from: Point, to: Point, colors: &[Color]) -> Fill {
    let n = colors.len().max(2) - 1;
    let mut g = gradient::Linear::new(from, to);
    for (i, c) in colors.iter().enumerate() {
        g = g.add_stop(i as f32 / n as f32, *c);
    }
    Fill::from(Gradient::from(g))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shade_goes_to_white_and_black() {
        let c = Color::from_rgb(0.5, 0.5, 0.5);
        assert_eq!(shade(c, 0.0), c);
        assert_eq!(shade(c, 1.0), WHITE);
        assert_eq!(shade(c, -1.0), BLACK);
        assert!(shade(c, 0.3).r > c.r && shade(c, -0.3).r < c.r);
    }
}
