//! Fensterposition merken und wiederherstellen.
//!
//! Gemerkt wird die linke obere Ecke (logische Pixel, wie iced sie meldet)
//! samt Skalierung. Beim Öffnen prüft `place`, ob das Fenster an dieser Stelle
//! noch sichtbar wäre. Ist der Bildschirm weg oder kleiner geworden, rückt es
//! an die vergleichbare Stelle eines vorhandenen Bildschirms: gleicher
//! relativer Abstand zu den Rändern, ganz im Bild.
//!
//! Nur unter X11 (auch XWayland): Wayland lässt Programme ihre Fenster
//! weder platzieren noch ihre Position erfahren; dort entscheidet der
//! Compositor (`supported`).

use serde::{Deserialize, Serialize};

/// Gemerkte Position (`window.json`, `position`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SavedPosition {
    /// Linke obere Ecke in logischen Pixeln.
    pub x: f32,
    pub y: f32,
    /// Skalierung beim Merken (logisch → Bildschirmpixel).
    pub scale: f32,
    /// Bildschirm, auf dem die Fenstermitte lag (Bildschirmpixel `x, y, w, h`);
    /// Maßstab für die vergleichbare Stelle, wenn er fehlt oder kleiner ist.
    #[serde(default)]
    pub screen: Option<[f32; 4]>,
}

impl SavedPosition {
    /// Bildschirm zur Position eintragen (beim Speichern).
    pub fn with_screen(mut self, size: iced::Size, monitors: &[Monitor]) -> Self {
        let s = self.scale_or_one();
        let (cx, cy) = ((self.x + size.width / 2.0) * s, (self.y + size.height / 2.0) * s);
        self.screen = monitors
            .iter()
            .min_by(|a, b| a.rect.distance_sq(cx, cy).total_cmp(&b.rect.distance_sq(cx, cy)))
            .map(|m| [m.rect.x, m.rect.y, m.rect.w, m.rect.h]);
        self
    }

    fn scale_or_one(&self) -> f32 {
        if self.scale.is_finite() && self.scale > 0.0 { self.scale } else { 1.0 }
    }
}

/// Rechteck in Bildschirmpixeln.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    fn right(&self) -> f32 {
        self.x + self.w
    }
    fn bottom(&self) -> f32 {
        self.y + self.h
    }
    fn overlap(&self, other: &Rect) -> (f32, f32) {
        let w = (self.right().min(other.right()) - self.x.max(other.x)).max(0.0);
        let h = (self.bottom().min(other.bottom()) - self.y.max(other.y)).max(0.0);
        (w, h)
    }
    fn distance_sq(&self, px: f32, py: f32) -> f32 {
        let dx = (self.x - px).max(0.0).max(px - self.right());
        let dy = (self.y - py).max(0.0).max(py - self.bottom());
        dx * dx + dy * dy
    }
}

/// Bildschirm laut RandR; `primary` = Hauptbildschirm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Monitor {
    pub rect: Rect,
    pub primary: bool,
}

/// So viel der Titelleiste muss auf einem Bildschirm liegen, damit das
/// Fenster als sichtbar gilt (anfassen und verschieben lässt es sich dann).
const GRAB_HEIGHT: f32 = 32.0;
const GRAB_WIDTH: f32 = 96.0;

/// Kann das Programm hier Fenster platzieren? (X11 oder XWayland; `main`
/// entfernt `WAYLAND_DISPLAY`, wenn es XWayland erzwingt.)
pub fn supported() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_some()
}

/// Bildschirme über RandR; leer, wenn das nicht geht.
pub fn monitors() -> Vec<Monitor> {
    fn query() -> Result<Vec<Monitor>, Box<dyn std::error::Error>> {
        use x11rb::connection::Connection;
        use x11rb::protocol::randr::ConnectionExt as _;
        let (conn, screen) = x11rb::connect(None)?;
        let root = conn.setup().roots[screen].root;
        let reply = conn.randr_get_monitors(root, true)?.reply()?;
        Ok(reply
            .monitors
            .iter()
            .filter(|m| m.width > 0 && m.height > 0)
            .map(|m| Monitor {
                rect: Rect { x: m.x.into(), y: m.y.into(), w: m.width.into(), h: m.height.into() },
                primary: m.primary,
            })
            .collect())
    }
    query().unwrap_or_else(|e| {
        tracing::debug!("RandR monitors: {e}");
        Vec::new()
    })
}

/// Wohin das Fenster (Größe `size`, logisch) beim Öffnen soll; `None` = der
/// Fenstermanager entscheidet (nichts gemerkt oder keine Bildschirme bekannt).
/// Ergebnis in logischen Pixeln.
pub fn place(saved: Option<SavedPosition>, size: iced::Size, monitors: &[Monitor]) -> Option<iced::Point> {
    let saved = saved?;
    if monitors.is_empty() || !saved.x.is_finite() || !saved.y.is_finite() {
        return None;
    }
    let scale = saved.scale_or_one();
    let win = Rect { x: saved.x * scale, y: saved.y * scale, w: size.width * scale, h: size.height * scale };
    let old = saved.screen.map(|[x, y, w, h]| Rect { x, y, w, h }).filter(|r| r.w > 0.0 && r.h > 0.0);
    let (x, y) = place_rect(win, old, monitors);
    Some(iced::Point::new(x / scale, y / scale))
}

/// Kern von `place` in Bildschirmpixeln: unverändert, wenn die Titelleiste
/// auf einem Bildschirm greifbar ist, sonst an vergleichbarer Stelle des
/// nächstgelegenen Bildschirms. `old`: der Bildschirm von damals, falls bekannt.
fn place_rect(win: Rect, old: Option<Rect>, monitors: &[Monitor]) -> (f32, f32) {
    // Teilweise außerhalb gelassen ist Absicht, solange die Bildschirme
    // dieselben sind. Hat sich der Bildschirm von damals geändert, muss das
    // Fenster ganz ins Bild.
    let screen_unchanged = old.is_none_or(|o| monitors.iter().any(|m| m.rect == o));
    let grab = Rect { h: GRAB_HEIGHT.min(win.h), ..win };
    let grab_needed = GRAB_WIDTH.min(win.w);
    let grabbable = monitors.iter().any(|m| {
        let (w, h) = grab.overlap(&m.rect);
        w >= grab_needed && h >= grab.h
    });
    let inside = monitors.iter().any(|m| win.overlap(&m.rect) == (win.w, win.h));
    if inside || (grabbable && screen_unchanged) {
        return (win.x, win.y);
    }

    // Ziel: der Bildschirm, auf dem das meiste des Fensters liegt (z. B.
    // nach einer kleineren Auflösung); liegt nichts mehr auf einem, der
    // nächstgelegene zur Fenstermitte.
    let (cx, cy) = (win.x + win.w / 2.0, win.y + win.h / 2.0);
    let target = monitors
        .iter()
        .map(|m| {
            let (w, h) = win.overlap(&m.rect);
            (m, w * h)
        })
        .filter(|(_, area)| *area > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(m, _)| m)
        .unwrap_or_else(|| {
            monitors
                .iter()
                .min_by(|a, b| {
                    a.rect.distance_sq(cx, cy).total_cmp(&b.rect.distance_sq(cx, cy)).then(b.primary.cmp(&a.primary))
                })
                .expect("monitors is not empty")
        });
    let t = target.rect;

    // Vergleichbare Stelle: gleiche relative Lage auf dem Ziel wie damals
    // auf dem alten Bildschirm (rechts unten bleibt rechts unten).
    let old = old.unwrap_or_else(|| assumed_old_screen(cx, cy, &t));
    let fx = fraction(win.x - old.x, old.w - win.w);
    let fy = fraction(win.y - old.y, old.h - win.h);
    let x = t.x + fx * (t.w - win.w).max(0.0);
    let y = t.y + fy * (t.h - win.h).max(0.0);
    // Größer als der Bildschirm: linke obere Ecke ins Bild.
    let x = x.min(t.right() - win.w).max(t.x);
    let y = y.min(t.bottom() - win.h).max(t.y);
    (x, y)
}

/// Anteil 0 … 1 des freien Raums (0, wenn das Fenster nicht hineinpasst).
fn fraction(offset: f32, free: f32) -> f32 {
    if free > 0.0 { (offset / free).clamp(0.0, 1.0) } else { 0.0 }
}

/// Alter Bildschirm unbekannt (ältere `window.json`): gleich groß wie das
/// Ziel angenommen, an der Stelle, an der die Fenstermitte lag (in
/// Zielbreiten bzw. -höhen versetzt).
fn assumed_old_screen(cx: f32, cy: f32, t: &Rect) -> Rect {
    Rect {
        x: t.x + ((cx - t.x) / t.w).floor() * t.w,
        y: t.y + ((cy - t.y) / t.h).floor() * t.h,
        ..*t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(x: f32, y: f32, w: f32, h: f32, primary: bool) -> Monitor {
        Monitor { rect: Rect { x, y, w, h }, primary }
    }

    const SIZE: iced::Size = iced::Size::new(1000.0, 670.0);

    fn at(x: f32, y: f32) -> Option<SavedPosition> {
        Some(SavedPosition { x, y, scale: 1.0, screen: None })
    }

    #[test]
    fn a_visible_position_is_kept() {
        let ms = [mon(0.0, 0.0, 1920.0, 1080.0, true), mon(1920.0, 0.0, 2560.0, 1440.0, false)];
        assert_eq!(place(at(200.0, 150.0), SIZE, &ms), Some(iced::Point::new(200.0, 150.0)));
        // Auf dem zweiten Bildschirm.
        assert_eq!(place(at(2500.0, 300.0), SIZE, &ms), Some(iced::Point::new(2500.0, 300.0)));
        // Halb über den rechten Rand hinaus: absichtlich so gelassen, die
        // Titelleiste ist noch greifbar.
        assert_eq!(place(at(1500.0, 100.0), SIZE, &[ms[0]]), Some(iced::Point::new(1500.0, 100.0)));
    }

    #[test]
    fn nothing_saved_or_no_monitors_lets_the_window_manager_decide() {
        assert_eq!(place(None, SIZE, &[mon(0.0, 0.0, 1920.0, 1080.0, true)]), None);
        assert_eq!(place(at(10.0, 10.0), SIZE, &[]), None);
    }

    #[test]
    fn a_window_on_a_vanished_screen_comes_to_the_same_spot_on_a_remaining_one() {
        // Zuletzt auf dem rechten 1920er-Bildschirm, 100 px vom linken und
        // 50 px vom oberen Rand; der ist jetzt weg.
        let ms = [mon(0.0, 0.0, 1920.0, 1080.0, true)];
        let p = place(at(1920.0 + 100.0, 50.0), SIZE, &ms).unwrap();
        assert_eq!(p, iced::Point::new(100.0, 50.0));
        // Ganz rechts unten auf dem verschwundenen → ganz rechts unten hier.
        let p = place(at(1920.0 + 920.0, 410.0), SIZE, &ms).unwrap();
        assert_eq!(p, iced::Point::new(920.0, 410.0));
        // Links neben dem Hauptbildschirm (negativ), Mitte → Mitte.
        let p = place(at(-1920.0 + 460.0, 205.0), SIZE, &ms).unwrap();
        assert_eq!(p, iced::Point::new(460.0, 205.0));
    }

    #[test]
    fn a_smaller_resolution_keeps_the_relative_spot() {
        // Gemerkt bei 2560×1440 ganz unten rechts, jetzt 1920×1080.
        let old = [mon(0.0, 0.0, 2560.0, 1440.0, true)];
        let saved = at(1560.0, 770.0).map(|p| p.with_screen(SIZE, &old));
        assert_eq!(saved.unwrap().screen, Some([0.0, 0.0, 2560.0, 1440.0]));
        let ms = [mon(0.0, 0.0, 1920.0, 1080.0, true)];
        assert_eq!(place(saved, SIZE, &ms), Some(iced::Point::new(920.0, 410.0)));
        // Ohne gemerkten Bildschirm: wenigstens ganz im Bild.
        let p = place(at(1900.0, 1200.0), SIZE, &ms).unwrap();
        assert!(p.x >= 0.0 && p.y >= 0.0 && p.x + SIZE.width <= 1920.0 && p.y + SIZE.height <= 1080.0, "{p:?}");
    }

    #[test]
    fn a_vanished_screen_of_another_size_maps_by_its_real_geometry() {
        // Rechts ein 2560er-Bildschirm (oben bündig), Fenster in seiner Mitte.
        let old = [mon(0.0, 0.0, 1920.0, 1080.0, true), mon(1920.0, 0.0, 2560.0, 1440.0, false)];
        let saved = at(1920.0 + 780.0, 385.0).map(|p| p.with_screen(SIZE, &old));
        let ms = [old[0]];
        assert_eq!(place(saved, SIZE, &ms), Some(iced::Point::new(460.0, 205.0)));
    }

    #[test]
    fn far_away_goes_to_the_nearest_screen_and_respects_the_scale() {
        let ms = [mon(0.0, 0.0, 1920.0, 1080.0, true), mon(1920.0, 0.0, 1920.0, 1080.0, false)];
        // Weit rechts außerhalb: der rechte Bildschirm ist näher.
        let p = place(at(9000.0, 100.0), SIZE, &ms).unwrap();
        assert!(p.x >= 1920.0 && p.x + SIZE.width <= 3840.0, "{p:?}");
        // Skalierung 2: logisch 50 → 100 px; sichtbar, bleibt.
        let saved = Some(SavedPosition { x: 50.0, y: 50.0, scale: 2.0, screen: None });
        assert_eq!(place(saved, SIZE, &ms), Some(iced::Point::new(50.0, 50.0)));
        // Skalierung 2: logisch 1500 = 3000 px, Fenster 2000 px breit, ragt
        // rechts hinaus, die Titelleiste liegt aber auf dem rechten.
        let saved = Some(SavedPosition { x: 1500.0, y: 10.0, scale: 2.0, screen: None });
        assert_eq!(place(saved, SIZE, &ms), Some(iced::Point::new(1500.0, 10.0)));
    }

    #[test]
    fn a_window_larger_than_the_screen_keeps_its_top_left_corner_visible() {
        let ms = [mon(0.0, 0.0, 800.0, 600.0, true)];
        let p = place(at(5000.0, 5000.0), SIZE, &ms).unwrap();
        assert_eq!(p, iced::Point::new(0.0, 0.0));
    }
}
