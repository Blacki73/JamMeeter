
use crate::theme::{t, alpha};
use iced::keyboard::{self, key};
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path};
use iced::widget::container;
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::utils::db::{db_to_pos, pos_to_db, FADER_MAX_DB};

/// Kanäle eines Snapshots (so viele, wie ein Format höchstens hat).
pub const CH: usize = lm_protocol::MAX_CHANNELS;

/// Breite eines Stereo-Meters: zwei Balken à 4 px, 2 px Abstand.
const METER_WIDTH: f32 = 10.0;
/// Mehrkanal: Balkenbreite und Abstand, solange `max_width` reicht.
const MULTI_BAR: f32 = 2.0;
const MULTI_GAP: f32 = 1.0;
const CLIP_HEIGHT: f32 = 4.0;
const GAP: f32 = 2.0;
const BAR_MIN_DB: f32 = -60.0;



/// Deckkraft des Bereichs zwischen RMS und Peak (BUG-005).
const PEAK_FILL_ALPHA: f32 = 0.35;


/// Pegelzonen (von dB, bis dB, Farbe) – gleiche Grenzen wie `zone_color`.
fn zones() -> [(f32, f32, Color); 4] {
    [
        (-60.0, -18.0, t().meter_low),
        (-18.0, -6.0, t().meter_mid),
        (-6.0, 0.0, t().meter_high),
        (0.0, FADER_MAX_DB, t().meter_clip),
    ]
}

/// Momentaufnahme der Messwerte eines Meters: ein Balken pro Kanal des
/// Formats (Mono und Stereo: zwei Balken wie bisher).
///
/// Die Werte werden von der zentralen Meter-Verwaltung geliefert.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterSnapshot {
    pub rms: [f32; CH],
    pub peak: [f32; CH],
    pub hold: [f32; CH],
    /// Anzahl der Balken (2 … `CH`).
    pub channels: usize,
    pub clip: bool,
}

impl Default for MeterSnapshot {
    fn default() -> Self {
        Self {
            rms: [BAR_MIN_DB; CH],
            peak: [BAR_MIN_DB; CH],
            hold: [BAR_MIN_DB; CH],
            channels: 2,
            clip: false,
        }
    }
}

/// Breite des Meters für `channels` Balken, höchstens `max_width`
/// (Stereo bleibt 10 px; die Kanalbreite ändert sich nie).
pub fn meter_width(channels: usize, max_width: f32) -> f32 {
    if channels <= 2 {
        METER_WIDTH
    } else {
        (channels as f32 * (MULTI_BAR + MULTI_GAP) - MULTI_GAP).min(max_width).max(METER_WIDTH)
    }
}

/// Lage der Balken: (Breite eines Balkens, Abstand von Balken zu Balken).
fn bar_geometry(channels: usize, width: f32) -> (f32, f32) {
    if channels <= 2 {
        return (4.0, 6.0);
    }
    let n = channels as f32;
    // Abstand 1 px, solange jeder Balken noch mindestens 1 px breit bleibt.
    let gap = if (width - (n - 1.0) * MULTI_GAP) / n >= 1.0 { MULTI_GAP } else { 0.5 };
    let bar = ((width - (n - 1.0) * gap) / n).max(0.5);
    (bar, bar + gap)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterMessage {
    ClearClip,
    ClearAllClips,
}

/// `max_width`: so breit darf das Meter bei vielen Kanälen werden.
pub fn view(
    snapshot: MeterSnapshot,
    segmented: bool,
    max_width: f32,
) -> Element<'static, MeterMessage> {
    let width = meter_width(snapshot.channels, max_width);
    let canvas = Canvas::new(MeterCanvas {
        snapshot,
        segmented: segmented || crate::theme::s().meter_segmented,
    })
    .width(width)
    .height(Length::Fill);

    container(canvas)
        .width(width)
        .height(Length::Fill)
        .into()
}

struct MeterCanvas {
    snapshot: MeterSnapshot,
    segmented: bool,
}

#[derive(Default)]
struct MeterInteraction {
    /// Alt-Taste gedrückt: Klick löst ClearAllClips aus.
    alt: bool,
}

impl canvas::Program<MeterMessage> for MeterCanvas {
    type State = MeterInteraction;

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());

        draw_meter(
            &mut frame,
            bounds.size(),
            self.snapshot,
            self.segmented,
        );

        vec![frame.into_geometry()]
    }

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<MeterMessage>> {
        match event {
            canvas::Event::Keyboard(keyboard::Event::KeyPressed {
                key: key::Key::Named(key::Named::Alt),
                ..
            }) => {
                state.alt = true;
                None
            }

            canvas::Event::Keyboard(keyboard::Event::KeyReleased {
                key: key::Key::Named(key::Named::Alt),
                ..
            }) => {
                state.alt = false;
                None
            }

            canvas::Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left,
            )) if cursor.is_over(bounds) => {
                let message = if state.alt {
                    MeterMessage::ClearAllClips
                } else {
                    MeterMessage::ClearClip
                };

                Some(
                    canvas::Action::publish(message).and_capture(),
                )
            }

            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

fn zone_color(db: f32) -> Color {
    if db > 0.0 {
        t().meter_clip
    } else if db >= -6.0 {
        t().meter_high
    } else if db >= -18.0 {
        t().meter_mid
    } else {
        t().meter_low
    }
}

/// Unbeleuchtete LED: die Zonenfarbe stark abgedunkelt (auf hellem Grund
/// aufgehellt), damit die Segmente in jedem Theme als LED-Kette sichtbar sind.
fn unlit_segment(db: f32) -> Color {
    alpha(zone_color(db), UNLIT_ALPHA)
}

/// Leuchtet ein Segment bei diesem Pegel? Stille (Skalenende) nie.
fn segment_lit(level: f32, segment_db: f32) -> bool {
    level > BAR_MIN_DB && level >= segment_db
}

/// Deckkraft unbeleuchteter LED-Segmente.
const UNLIT_ALPHA: f32 = 0.16;

fn clamp_db(db: f32) -> f32 {
    if db.is_finite() {
        db.clamp(BAR_MIN_DB, FADER_MAX_DB)
    } else {
        BAR_MIN_DB
    }
}

/// y-Position eines Pegels. Nutzt denselben Maßstab wie die Fader-Skala
/// (`scale.rs`: `(1 - db_to_pos(db)) * height` über die volle Höhe), damit das
/// Meter an der danebenstehenden Skala abgelesen werden kann (BUG-005):
/// 0 dBFS liegt auf der 0-Marke. Pegel darüber (Überpegel) reichen bis zur
/// +12-Marke; ganz oben endet der Balken unter dem Clip-Streifen.
fn y_for(db: f32, height: f32) -> f32 {
    ((1.0 - db_to_pos(clamp_db(db))) * height).max(CLIP_HEIGHT + GAP)
}

fn draw_meter(
    frame: &mut Frame,
    size: Size,
    snapshot: MeterSnapshot,
    segmented: bool,
) {
    let width = size.width;
    let height = size.height;

    // Hintergrund einschließlich Clip-Indikator.
    let background = Path::rectangle(
        Point::ORIGIN,
        Size::new(width, height),
    );
    frame.fill(&background, t().panel_deep);

    // Unterhalb dieser Linie wird gezeichnet; der Clip-Streifen liegt darüber.
    // Pegel bis 0 dBFS liegen auf der Skala weit unterhalb davon.
    let bar_top = CLIP_HEIGHT + GAP;

    if height <= bar_top {
        draw_clip(frame, width, snapshot.clip);
        return;
    }

    // Pegelmarkierungen bei -6, -18 und -40 dB; 0 dBFS deutlicher, weil
    // darüber der Überpegel beginnt.
    for (db, color) in [(0.0, alpha(t().ink, 0.22)), (-6.0, alpha(t().ink, 0.06)), (-18.0, alpha(t().ink, 0.06)), (-40.0, alpha(t().ink, 0.06))] {
        let y = y_for(db, height).round();

        let tick = Path::rectangle(
            Point::new(0.0, y),
            Size::new(width, 1.0),
        );

        frame.fill(&tick, color);
    }

    // Stereo: zwei Balken à 4 px mit 2 px Abstand; Mehrkanal: schmale
    // Balken über die ganze Breite.
    let channels = snapshot.channels.clamp(2, CH);
    let (bar, step) = bar_geometry(channels, width);
    for channel in 0..channels {
        let x = channel as f32 * step;
        let rms = clamp_db(snapshot.rms[channel]);
        let peak = clamp_db(snapshot.peak[channel]);
        let hold = snapshot.hold[channel];

        if segmented {
            let mut y = height - 4.0;

            // Segmente bis zur Skalenoberkante (+12 dB), unter dem Clip-Streifen.
            let segments_top = bar_top;

            while y >= segments_top {
                // Pegel an der Segmentunterkante, gleicher Maßstab wie y_for.
                let segment_db = pos_to_db(1.0 - (y + 3.0) / height);

                // Bei Stille (Pegel am Skalenende) bleibt alles dunkel, auch
                // die untersten Segmente, die rechnerisch unter -60 dB liegen.
                let color = if segment_lit(rms, segment_db) {
                    zone_color(segment_db)
                } else if segment_lit(peak, segment_db) {
                    // BUG-005: Bereich zwischen RMS und Peak gedimmt füllen.
                    Color {
                        a: PEAK_FILL_ALPHA,
                        ..zone_color(segment_db)
                    }
                } else {
                    unlit_segment(segment_db)
                };

                let segment = Path::rectangle(
                    Point::new(x, y),
                    Size::new(bar, 3.0),
                );

                frame.fill(&segment, color);
                y -= 4.0;
            }
        } else {
            // BUG-005: Peak-Bereich gedimmt hinter dem RMS-Balken, damit der
            // Ausschlag bis zur Peak-Markierung reicht (im Original blieb
            // zwischen RMS und Peak eine schwarze Lücke).
            fill_zones(frame, x, bar, peak, height, PEAK_FILL_ALPHA);

            // Gefüllte RMS-Anzeige mit drei Pegelzonen.
            fill_zones(frame, x, bar, rms, height, 0.9);

            // Peak-Markierung.
            if peak > BAR_MIN_DB {
                let y = y_for(peak, height).round() - 1.0;

                let marker = Path::rectangle(
                    Point::new(x, y),
                    Size::new(bar, 2.0),
                );

                frame.fill(&marker, zone_color(peak));
            }
        }

        // Peak-Hold bleibt unabhängig von der RMS-Anzeige sichtbar.
        if hold.is_finite() && hold > -59.0 {
            let y = y_for(hold, height).round();

            let marker = Path::rectangle(
                Point::new(x, y),
                Size::new(bar, 1.0),
            );

            frame.fill(&marker, alpha(t().ink, 0.85));
        }
    }

    draw_clip(frame, width, snapshot.clip);
}

/// Füllt den Balken eines Kanals von -60 dB bis `level` in den Zonenfarben.
fn fill_zones(
    frame: &mut Frame,
    x: f32,
    bar: f32,
    level: f32,
    height: f32,
    alpha: f32,
) {
    for (low, high, color) in zones() {
        let top = high.min(level);

        if top > low {
            let y_top = y_for(top, height);
            let y_bottom = y_for(low, height);

            let zone = Path::rectangle(
                Point::new(x, y_top),
                Size::new(bar, (y_bottom - y_top).max(0.0)),
            );

            frame.fill(&zone, Color { a: alpha, ..color });
        }
    }
}

fn draw_clip(frame: &mut Frame, width: f32, clipped: bool) {
    let indicator = Path::rectangle(
        Point::ORIGIN,
        Size::new(width, CLIP_HEIGHT),
    );

    frame.fill(
        &indicator,
        if clipped { t().meter_clip } else { alpha(t().ink, 0.05) },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Meter und Fader-Skala (scale.rs) müssen denselben Maßstab haben,
    /// sonst liest man das Meter an der falschen Marke ab (BUG-005).
    #[test]
    fn meter_marks_line_up_with_the_fader_scale() {
        let height = 600.0;
        for db in [0.0_f32, -6.0, -12.0, -20.0, -30.0, -40.0, -60.0] {
            let scale_y = (1.0 - db_to_pos(db)) * height;
            assert!((y_for(db, height) - scale_y).abs() < 1e-3, "{db} dB");
        }
    }

    /// Überpegel wird angezeigt: +6 dBFS liegt auf der +6-Marke der Skala,
    /// alles reicht höchstens bis unter den Clip-Streifen.
    #[test]
    fn meter_shows_overs_up_to_the_top_of_the_scale() {
        let height = 600.0;
        let scale_y = (1.0 - db_to_pos(6.0)) * height;
        assert!((y_for(6.0, height) - scale_y).abs() < 1e-3);
        assert!(y_for(6.0, height) < y_for(0.0, height));
        assert!(y_for(0.0, height) > CLIP_HEIGHT + GAP, "0 dBFS must sit below the clip strip");
        assert_eq!(y_for(40.0, height), y_for(FADER_MAX_DB, height));
        assert!(y_for(FADER_MAX_DB, height) >= CLIP_HEIGHT + GAP);
        assert_eq!(zone_color(3.0), t().meter_clip);
        assert_eq!(zone_color(0.0), t().meter_high);
    }

    /// Stereo bleibt wie bisher; Mehrkanal passt in die erlaubte Breite.
    #[test]
    fn bars_fit_the_meter_width() {
        assert_eq!(meter_width(1, 26.0), METER_WIDTH);
        assert_eq!(meter_width(2, 26.0), METER_WIDTH);
        assert_eq!(bar_geometry(2, METER_WIDTH), (4.0, 6.0));
        assert_eq!(meter_width(6, 26.0), 17.0);
        assert_eq!(meter_width(9, 26.0), 26.0);
        for (n, max) in [(3, 17.0), (5, 17.0), (6, 17.0), (8, 17.0), (9, 17.0), (9, 26.0)] {
            let w = meter_width(n, max);
            assert!(w <= max, "{n} in {max}");
            let (bar, step) = bar_geometry(n, w);
            assert!(bar >= 0.9, "{n}: {bar}");
            assert!((n - 1) as f32 * step + bar <= w + 1e-3, "{n}: {step} {bar} > {w}");
        }
    }

    #[test]
    fn silence_lights_no_segment() {
        let height = 300.0;
        // Unterstes Segment (wie in draw_meter): liegt rechnerisch unter -60 dB.
        let bottom = pos_to_db(1.0 - (height - 4.0 + 3.0) / height);
        assert!(!segment_lit(clamp_db(f32::NEG_INFINITY), bottom));
        assert!(!segment_lit(BAR_MIN_DB, bottom));
        assert!(segment_lit(-59.0, bottom));
        assert!(segment_lit(-20.0, -30.0) && !segment_lit(-40.0, -30.0));
    }

    #[test]
    fn segment_level_inverts_the_meter_mapping() {
        let height = 600.0;
        for db in [-3.0_f32, -18.0, -45.0] {
            let y = y_for(db, height);
            assert!((pos_to_db(1.0 - y / height) - db).abs() < 0.01, "{db} dB");
        }
    }
}
