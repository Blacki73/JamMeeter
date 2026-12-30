
use crate::theme::{t, alpha};
use iced::keyboard::{self, key};
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path};
use iced::widget::container;
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::theme::{MeterPeak, MeterStyle};
use crate::utils::db::{db_to_pos, pos_to_db, FADER_MAX_DB};

/// Kanäle eines Snapshots (so viele, wie ein Format höchstens hat).
pub const CH: usize = lm_protocol::MAX_CHANNELS;

/// Standardbreite eines Stereo-Meters (`Shapes::meter_width`): zwei Balken
/// à 4 px, 2 px Abstand.
#[cfg(test)]
const METER_WIDTH: f32 = 10.0;
/// Mehrkanal: Balkenbreite und Abstand, solange `max_width` reicht.
const MULTI_BAR: f32 = 2.0;
const MULTI_GAP: f32 = 1.0;
const CLIP_HEIGHT: f32 = 4.0;
const GAP: f32 = 2.0;
const BAR_MIN_DB: f32 = -60.0;



/// Farben der Zonen (low, mid, high, clip): RMS (`peak` = false) oder der
/// Bereich zwischen RMS und Spitze (BUG-005), je nach Theme die Zonenfarbe
/// mit `meter_peak_opacity` oder eigene Farben (`meter_peak_*`).
fn palette(peak: bool) -> [Color; 4] {
    palette_for(t(), crate::theme::s(), peak)
}

fn palette_for(t: &crate::theme::Tokens, sh: &crate::theme::Shapes, peak: bool) -> [Color; 4] {
    let rms = [t.meter_low, t.meter_mid, t.meter_high, t.meter_clip];
    if !peak {
        return rms;
    }
    match sh.meter_peak {
        MeterPeak::Colors => [t.meter_peak_low, t.meter_peak_mid, t.meter_peak_high, t.meter_peak_clip],
        MeterPeak::Opacity => rms.map(|c| alpha(c, sh.meter_peak_opacity)),
    }
}

/// Zone eines Pegels: 0 low, 1 mid, 2 high, 3 clip.
fn zone_index(db: f32) -> usize {
    if db > 0.0 {
        3
    } else if db >= -6.0 {
        2
    } else if db >= -18.0 {
        1
    } else {
        0
    }
}

/// Pegelzonen (von dB, bis dB, Farbe) – gleiche Grenzen wie `zone_index`.
fn zones(peak: bool) -> [(f32, f32, Color); 4] {
    let c = palette(peak);
    [(-60.0, -18.0, c[0]), (-18.0, -6.0, c[1]), (-6.0, 0.0, c[2]), (0.0, FADER_MAX_DB, c[3])]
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
    // Stereo-Breite aus dem Theme (`Shapes::meter_width`, Standard 10 px).
    let stereo = crate::theme::s().meter_width;
    if channels <= 2 {
        stereo
    } else {
        (channels as f32 * (MULTI_BAR + MULTI_GAP) - MULTI_GAP).min(max_width.max(stereo)).max(stereo)
    }
}

/// Lage der Balken: (Breite eines Balkens, Abstand von Balken zu Balken).
fn bar_geometry(channels: usize, width: f32) -> (f32, f32) {
    if channels <= 2 {
        // Zwei Balken mit 2 px Abstand (10 px breit: 4 + 2 + 4).
        let bar = ((width - 2.0) / 2.0).max(1.0);
        return (bar, bar + 2.0);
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
    // Hardware-Eingänge zeigen auch im Balken-Stil LEDs (wie seit jeher).
    let style = match crate::theme::s().meter {
        MeterStyle::Bar if segmented => MeterStyle::Led,
        style => style,
    };
    let canvas = Canvas::new(MeterCanvas { snapshot, style })
    .width(width)
    .height(Length::Fill);

    container(canvas)
        .width(width)
        .height(Length::Fill)
        .into()
}

struct MeterCanvas {
    snapshot: MeterSnapshot,
    style: MeterStyle,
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
            self.style,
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
    palette(false)[zone_index(db)]
}

/// Farbe des Bereichs zwischen RMS und Spitze bei diesem Pegel.
fn peak_color(db: f32) -> Color {
    palette(true)[zone_index(db)]
}

/// Unbeleuchtete LED: die Zonenfarbe stark abgedunkelt (auf hellem Grund
/// aufgehellt), damit die Segmente in jedem Theme als LED-Kette sichtbar sind.
fn unlit_segment(db: f32) -> Color {
    alpha(zone_color(db), crate::theme::s().meter_unlit_opacity)
}

/// Leuchtet ein Segment bei diesem Pegel? Stille (Skalenende) nie.
fn segment_lit(level: f32, segment_db: f32) -> bool {
    level > BAR_MIN_DB && level >= segment_db
}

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
    style: MeterStyle,
) {
    let width = size.width;
    let height = size.height;

    // Hintergrund einschließlich Clip-Indikator. Im Rahmen-Stil eine gerundete
    // dunkle Wanne mit zartem Rand; die Balken liegen 2 px weiter innen.
    let framed = style == MeterStyle::LedFramed;
    if framed {
        let tub = Path::rounded_rectangle(Point::ORIGIN, Size::new(width, height), 3.0.into());
        frame.fill(&tub, t().meter_bg);
        let rim = Path::rounded_rectangle(Point::new(0.5, 0.5), Size::new(width - 1.0, height - 1.0), 3.0.into());
        frame.stroke(&rim, canvas::Stroke::default().with_color(alpha(t().ink, 0.14)).with_width(1.0));
    } else if style != MeterStyle::Blocks {
        // Blockkette: ohne Wanne, die Blöcke stehen auf dem Kanalgrund.
        let background = Path::rectangle(
            Point::ORIGIN,
            Size::new(width, height),
        );
        frame.fill(&background, t().meter_bg);
    }
    let inset = if framed { FRAME_INSET } else { 0.0 };

    // Unterhalb dieser Linie wird gezeichnet; der Clip-Streifen liegt darüber.
    // Pegel bis 0 dBFS liegen auf der Skala weit unterhalb davon.
    let bar_top = CLIP_HEIGHT + GAP;

    if height <= bar_top {
        draw_clip(frame, width, snapshot.clip, inset);
        return;
    }

    // Pegelmarkierungen bei -6, -18 und -40 dB; 0 dBFS deutlicher, weil
    // darüber der Überpegel beginnt.
    // Die Blockkette zeigt keine: Sie liefen quer durch die Blöcke, die
    // Skala daneben genügt.
    let ticks: &[(f32, Color)] = if style == MeterStyle::Blocks {
        &[]
    } else {
        &[(0.0, alpha(t().ink, 0.22)), (-6.0, alpha(t().ink, 0.06)), (-18.0, alpha(t().ink, 0.06)), (-40.0, alpha(t().ink, 0.06))]
    };
    for &(db, color) in ticks {
        let y = y_for(db, height).round();

        let tick = Path::rectangle(
            Point::new(inset, y),
            Size::new(width - 2.0 * inset, 1.0),
        );

        frame.fill(&tick, color);
    }

    // Stereo: zwei Balken mit 2 px Abstand; Mehrkanal: schmale Balken über
    // die ganze Breite.
    let channels = snapshot.channels.clamp(2, CH);
    let (bar, step) = bar_geometry(channels, width - 2.0 * inset);
    for channel in 0..channels {
        let x = inset + channel as f32 * step;
        let rms_level = clamp_db(snapshot.rms[channel]);
        let peak = clamp_db(snapshot.peak[channel]);
        let hold = snapshot.hold[channel];
        // `meter_mode = "peak"` (BUG-041): der Spitzenpegel ist der helle Teil,
        // RMS kommt danach als Linie.
        let peak_mode = crate::theme::s().meter_mode == crate::theme::MeterMode::Peak;
        let rms = if peak_mode { peak } else { rms_level };

        match style {
            MeterStyle::Led => draw_leds(frame, x, bar, height, bar_top, rms, peak, Leds::PLAIN),
            MeterStyle::LedRound => draw_leds(frame, x, bar, height, bar_top, rms, peak, Leds::round(bar)),
            MeterStyle::Blocks => draw_leds(frame, x, bar, height, bar_top, rms, peak, Leds::BLOCKS),
            MeterStyle::LedFramed => {
                draw_leds(frame, x, bar, height - inset, bar_top + inset, rms, peak, Leds::FRAMED)
            }
            MeterStyle::Gradient => {
                fill_gradient(frame, x, bar, peak, height, true, 1.0);
                fill_gradient(frame, x, bar, rms, height, false, 0.95);
            }
            MeterStyle::Line => {
                // Zarte Spur, darauf eine 2 px Linie am RMS-Pegel und eine
                // gedimmte am Peak.
                let track = Path::rectangle(Point::new(x, bar_top), Size::new(bar, height - bar_top));
                frame.fill(&track, alpha(t().ink, 0.04));
                if peak > BAR_MIN_DB {
                    let y = y_for(peak, height).round() - 1.0;
                    frame.fill(&Path::rectangle(Point::new(x, y), Size::new(bar, 2.0)), peak_color(peak));
                }
                if rms > BAR_MIN_DB {
                    let y = y_for(rms, height).round() - 1.0;
                    frame.fill(&Path::rectangle(Point::new(x, y), Size::new(bar, 2.0)), zone_color(rms));
                }
            }
            MeterStyle::Bar => {
                // BUG-005: Peak-Bereich gedimmt hinter dem RMS-Balken, damit der
                // Ausschlag bis zur Peak-Markierung reicht (im Original blieb
                // zwischen RMS und Peak eine schwarze Lücke).
                fill_zones(frame, x, bar, peak, height, true, 1.0);

                // Gefüllte RMS-Anzeige mit drei Pegelzonen.
                fill_zones(frame, x, bar, rms, height, false, 0.9);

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
        }

        if peak_mode && rms_level > BAR_MIN_DB {
            let y = y_for(rms_level, height).round() - 1.0;
            frame.fill(&Path::rectangle(Point::new(x, y), Size::new(bar, 2.0)), t().meter_rms_line);
        }

        // Peak-Hold bleibt unabhängig von der RMS-Anzeige sichtbar.
        if hold.is_finite() && hold > -59.0 {
            let y = y_for(hold, height).round();

            let marker = Path::rectangle(
                Point::new(x, y),
                Size::new(bar, 1.0),
            );

            frame.fill(&marker, t().meter_hold);
        }
    }

    draw_clip(frame, width, snapshot.clip, inset);
}

/// Abstand der Balken zum Rand im Rahmen-Stil.
const FRAME_INSET: f32 = 2.0;

/// Maße einer LED-Kette: Segmenthöhe, Raster, Eckenradius; `caps`: unterstes
/// und oberstes Segment außen voll gerundet (Kette als Pille).
#[derive(Clone, Copy)]
struct Leds {
    height: f32,
    pitch: f32,
    radius: f32,
    caps: bool,
}

impl Leds {
    /// `MeterStyle::Led`: 3 px Segmente im 4-px-Raster (wie seit jeher).
    const PLAIN: Leds = Leds { height: 3.0, pitch: 4.0, radius: 0.0, caps: false };
    /// `MeterStyle::LedRound`: runde LEDs, Durchmesser = Balkenbreite, dazu
    /// eine Fuge von gut einem Viertel davon (mindestens 1 px).
    fn round(bar: f32) -> Leds {
        let d = bar.max(1.0);
        let gap = (d * 0.3).max(1.0);
        Leds { height: d, pitch: (d + gap).round(), radius: d / 2.0, caps: false }
    }
    /// `MeterStyle::LedFramed`: größere Segmente.
    const FRAMED: Leds = Leds { height: 4.0, pitch: 5.0, radius: 0.5, caps: false };
    /// `MeterStyle::Blocks`: große Blöcke mit 2 px Fuge, Enden rund.
    const BLOCKS: Leds = Leds { height: 7.0, pitch: 9.0, radius: 0.0, caps: true };
}

/// LED-Kette eines Kanals von `bottom` aufwärts bis `top`.
#[allow(clippy::too_many_arguments)]
fn draw_leds(frame: &mut Frame, x: f32, bar: f32, bottom: f32, top: f32, rms: f32, peak: f32, leds: Leds) {
    // Die Skala bezieht sich immer auf die volle Höhe des Meters.
    let height = frame.size().height;
    let first = bottom - leds.pitch;
    // Oberstes Segment (für die runde Endkappe).
    let last = first - ((first - top) / leds.pitch).floor() * leds.pitch;
    let mut y = first;

    // Segmente bis zur Skalenoberkante (+12 dB), unter dem Clip-Streifen.
    while y >= top {
        // Pegel an der Segmentunterkante, gleicher Maßstab wie y_for.
        let segment_db = pos_to_db(1.0 - (y + leds.height) / height);

        // Bei Stille (Pegel am Skalenende) bleibt alles dunkel, auch
        // die untersten Segmente, die rechnerisch unter -60 dB liegen.
        let color = if segment_lit(rms, segment_db) {
            zone_color(segment_db)
        } else if segment_lit(peak, segment_db) {
            // BUG-005: Bereich zwischen RMS und Peak gedimmt füllen.
            peak_color(segment_db)
        } else {
            unlit_segment(segment_db)
        };

        let cap = bar / 2.0;
        let segment = if leds.caps && (y == first || y == last) {
            let radius = if y == first {
                iced::border::Radius::default().bottom_left(cap).bottom_right(cap)
            } else {
                iced::border::Radius::default().top_left(cap).top_right(cap)
            };
            Path::rounded_rectangle(Point::new(x, y), Size::new(bar, leds.height), radius)
        } else if leds.radius > 0.0 {
            Path::rounded_rectangle(Point::new(x, y), Size::new(bar, leds.height), leds.radius.into())
        } else {
            Path::rectangle(Point::new(x, y), Size::new(bar, leds.height))
        };

        frame.fill(&segment, color);
        y -= leds.pitch;
    }
}

#[cfg(test)]
mod round_led_tests {
    use super::Leds;

    #[test]
    fn round_leds_are_circles_as_wide_as_the_bar() {
        // Stereo mit meter_width 12: 5 px Balken → 5-px-Kreise im 7-px-Raster.
        let l = Leds::round(5.0);
        assert_eq!((l.height, l.radius), (5.0, 2.5));
        assert!(l.pitch > l.height, "gap between the LEDs");
        // Schmale Mehrkanalbalken: kleine Kreise, Fuge mindestens 1 px.
        let l = Leds::round(2.0);
        assert_eq!((l.height, l.radius, l.pitch), (2.0, 1.0, 3.0));
    }
}

/// Farbe im Verlauf-Stil: weich von `meter_low` (bis -24 dB) über `meter_mid`
/// (-12 dB) nach `meter_high` (-3 dB), über 0 dBFS `meter_clip`.
/// `peak`: in den Farben des Bereichs zwischen RMS und Spitze.
fn gradient_color(db: f32, peak: bool) -> Color {
    let c = palette(peak);
    let stops = [(-24.0, c[0]), (-12.0, c[1]), (-3.0, c[2])];
    if db > 0.0 {
        return c[3];
    }
    if db <= stops[0].0 {
        return stops[0].1;
    }
    for w in stops.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        if db <= b {
            return crate::theme::mix(ca, cb, (db - a) / (b - a));
        }
    }
    c[2]
}

/// Balken bis `level` im Farbverlauf, in 2-px-Streifen.
#[allow(clippy::too_many_arguments)]
fn fill_gradient(frame: &mut Frame, x: f32, bar: f32, level: f32, height: f32, peak: bool, opacity: f32) {
    if level <= BAR_MIN_DB {
        return;
    }
    let top = y_for(level, height);
    let mut y = y_for(BAR_MIN_DB, height);
    while y > top {
        let y0 = (y - 2.0).max(top);
        let db = pos_to_db(1.0 - (y0 + y) / 2.0 / height);
        frame.fill(&Path::rectangle(Point::new(x, y0), Size::new(bar, y - y0)), fade(gradient_color(db, peak), opacity));
        y = y0;
    }
}

/// Füllt den Balken eines Kanals von -60 dB bis `level` in den Zonenfarben.
fn fill_zones(
    frame: &mut Frame,
    x: f32,
    bar: f32,
    level: f32,
    height: f32,
    peak: bool,
    opacity: f32,
) {
    for (low, high, color) in zones(peak) {
        let top = high.min(level);

        if top > low {
            let y_top = y_for(top, height);
            let y_bottom = y_for(low, height);

            let zone = Path::rectangle(
                Point::new(x, y_top),
                Size::new(bar, (y_bottom - y_top).max(0.0)),
            );

            frame.fill(&zone, fade(color, opacity));
        }
    }
}

/// Farbe mit zusätzlich verringerter Deckkraft (eigene Deckkraft bleibt).
fn fade(c: Color, opacity: f32) -> Color {
    Color { a: c.a * opacity, ..c }
}

fn draw_clip(frame: &mut Frame, width: f32, clipped: bool, inset: f32) {
    let indicator = Path::rectangle(
        Point::new(inset, inset),
        Size::new(width - 2.0 * inset, CLIP_HEIGHT),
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
    fn stereo_bars_share_any_meter_width() {
        assert_eq!(bar_geometry(2, 16.0), (7.0, 9.0));
        assert_eq!(bar_geometry(2, 6.0), (2.0, 4.0));
    }

    #[test]
    fn gradient_runs_from_low_to_high_and_clips_above_zero() {
        let k = t();
        assert_eq!(gradient_color(-50.0, false), k.meter_low);
        assert_eq!(gradient_color(-12.0, false), k.meter_mid);
        assert_eq!(gradient_color(-3.0, false), k.meter_high);
        assert_eq!(gradient_color(0.5, false), k.meter_clip);
        let between = gradient_color(-18.0, false);
        assert!(between != k.meter_low && between != k.meter_mid);
    }

    /// Bereich zwischen RMS und Spitze: Zonenfarbe mit der Deckkraft des
    /// Themes oder dessen eigene Farben; RMS bleibt in beiden Fällen gleich.
    #[test]
    fn peak_area_uses_opacity_or_own_colors() {
        use crate::theme::{Shapes, SHAPES_DEFAULT};
        let k = crate::theme::DARK_AMBER;
        let opacity = Shapes { meter_peak_opacity: 0.6, ..SHAPES_DEFAULT };
        let p = palette_for(&k, &opacity, true);
        assert_eq!(p[0], Color { a: 0.6, ..k.meter_low });
        assert_eq!(p[3], Color { a: 0.6, ..k.meter_clip });
        let colors = Shapes { meter_peak: MeterPeak::Colors, ..SHAPES_DEFAULT };
        assert_eq!(palette_for(&k, &colors, true), [k.meter_peak_low, k.meter_peak_mid, k.meter_peak_high, k.meter_peak_clip]);
        for sh in [&opacity, &colors] {
            assert_eq!(palette_for(&k, sh, false), [k.meter_low, k.meter_mid, k.meter_high, k.meter_clip]);
        }
        assert_eq!([zone_index(-30.0), zone_index(-10.0), zone_index(-1.0), zone_index(0.5)], [0, 1, 2, 3]);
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
