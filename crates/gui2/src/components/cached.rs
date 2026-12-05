//! Zwischenspeicher für Canvas-Zeichnungen, die sich selten ändern (Skala,
//! Rahmen, Fader, Regler).
//!
//! iced zeichnet nach jeder Nachricht das ganze Fenster neu, also auch im
//! 33-ms-Takt der Pegel. Ohne Zwischenspeicher rechnet jede Canvas dann ihre
//! Pfade jedes Mal neu; bei großem Fenster kam die Darstellung nicht mehr nach
//! und die Pegel wurden träge. Ein `Cached` zeichnet nur neu, wenn sich der
//! Schlüssel (alles, was die Zeichnung bestimmt), das Theme oder die Größe
//! ändert.

use std::cell::Cell;
use std::hash::{DefaultHasher, Hash, Hasher};

use iced::widget::canvas::{Cache, Frame, Geometry};
use iced::{Renderer, Size};

pub struct Cached {
    cache: Cache,
    key: Cell<Option<u64>>,
}

impl Default for Cached {
    fn default() -> Self {
        Self { cache: Cache::new(), key: Cell::new(None) }
    }
}

impl Cached {
    /// Die Zeichnung für `key`; `draw` läuft nur, wenn sich `key`, das Theme
    /// oder `size` seit dem letzten Mal geändert haben.
    pub fn draw(&self, renderer: &Renderer, size: Size, key: impl Hash, draw: impl Fn(&mut Frame)) -> Geometry {
        let mut h = DefaultHasher::new();
        crate::theme::generation().hash(&mut h);
        key.hash(&mut h);
        let k = h.finish();
        if self.key.replace(Some(k)) != Some(k) {
            self.cache.clear();
        }
        self.cache.draw(renderer, size, draw)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_theme_change_moves_the_generation() {
        let before = crate::theme::generation();
        crate::theme::set(&crate::theme::DARK_AMBER, &crate::theme::SHAPES_DEFAULT);
        assert!(crate::theme::generation() > before);
    }
}
