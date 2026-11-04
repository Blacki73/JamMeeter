
use iced::keyboard::{self, key};
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::container;
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

const METER_WIDTH: f32 = 10.0;
const CLIP_HEIGHT: f32 = 4.0;
const GAP: f32 = 2.0;
const BAR_MIN_DB: f32 = -60.0;

const TROUGH: Color = Color::from_rgb(0.039, 0.043, 0.051);
const GREEN: Color = Color::from_rgb(0.169, 0.851, 0.416);
const AMBER: Color = Color::from_rgb(0.961, 0.722, 0.0);
const RED: Color = Color::from_rgb(1.0, 0.271, 0.227);
const HOLD: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.85);
const CLIP: Color = Color::from_rgb(1.0, 0.18, 0.263);

const EMPTY: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.03);
const TICK: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.06);
const NO_CLIP: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.05);

/// Momentaufnahme der Messwerte eines Stereo-Meters.
///
/// Die Werte werden von der zentralen Meter-Verwaltung geliefert.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterSnapshot {
    pub rms: [f32; 2],
    pub peak: [f32; 2],
    pub hold: [f32; 2],
    pub clip: bool,
}

impl Default for MeterSnapshot {
    fn default() -> Self {
        Self {
            rms: [BAR_MIN_DB; 2],
            peak: [BAR_MIN_DB; 2],
            hold: [BAR_MIN_DB; 2],
            clip: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterMessage {
    ClearClip,
    ClearAllClips,
}

pub fn view(
    snapshot: MeterSnapshot,
    segmented: bool,
) -> Element<'static, MeterMessage> {
    let canvas = Canvas::new(MeterCanvas {
        snapshot,
        segmented,
    })
    .width(METER_WIDTH)
    .height(Length::Fill);

    container(canvas)
        .width(METER_WIDTH)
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
    if db >= -6.0 {
        RED
    } else if db >= -18.0 {
        AMBER
    } else {
        GREEN
    }
}

fn clamp_db(db: f32) -> f32 {
    if db.is_finite() {
        db.clamp(BAR_MIN_DB, 0.0)
    } else {
        BAR_MIN_DB
    }
}

fn y_for(db: f32, bar_top: f32, bar_height: f32) -> f32 {
    let normalized = (clamp_db(db) - BAR_MIN_DB) / -BAR_MIN_DB;

    bar_top + (1.0 - normalized) * bar_height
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
    frame.fill(&background, TROUGH);

    let bar_top = CLIP_HEIGHT + GAP;
    let bar_height = (height - bar_top).max(0.0);

    if bar_height <= 0.0 {
        draw_clip(frame, width, snapshot.clip);
        return;
    }

    // Pegelmarkierungen bei -6, -18 und -40 dB.
    for db in [-6.0, -18.0, -40.0] {
        let y = y_for(db, bar_top, bar_height).round();

        let tick = Path::rectangle(
            Point::new(0.0, y),
            Size::new(width, 1.0),
        );

        frame.fill(&tick, TICK);
    }

    // Zwei Stereo-Kanäle mit je 4 px Breite und 2 px Abstand.
    for channel in 0..2 {
        let x = channel as f32 * 6.0;
        let rms = clamp_db(snapshot.rms[channel]);
        let peak = clamp_db(snapshot.peak[channel]);
        let hold = snapshot.hold[channel];

        if segmented {
            let mut y = height - 4.0;

            while y >= bar_top {
                let segment_db =
                    -60.0 + (1.0 - (y + 3.0 - bar_top) / bar_height) * 60.0;

                let color = if rms >= segment_db {
                    zone_color(segment_db)
                } else {
                    EMPTY
                };

                let segment = Path::rectangle(
                    Point::new(x, y),
                    Size::new(4.0, 3.0),
                );

                frame.fill(&segment, color);
                y -= 4.0;
            }
        } else {
            // Gefüllte RMS-Anzeige mit drei Pegelzonen.
            let zones: [(f32, f32, Color); 3] = [
                (-60.0, -18.0, GREEN),
                (-18.0, -6.0, AMBER),
                (-6.0, 0.0, RED),
            ];

            for (low, high, color) in zones {
                let top = high.min(rms);

                if top > low {
                    let y_top = y_for(top, bar_top, bar_height);
                    let y_bottom = y_for(low, bar_top, bar_height);

                    let zone = Path::rectangle(
                        Point::new(x, y_top),
                        Size::new(4.0, (y_bottom - y_top).max(0.0)),
                    );

                    frame.fill(
                        &zone,
                        Color {
                            a: 0.9,
                            ..color
                        },
                    );
                }
            }

            // Peak-Markierung.
            if peak > BAR_MIN_DB {
                let y = y_for(peak, bar_top, bar_height).round() - 1.0;

                let marker = Path::rectangle(
                    Point::new(x, y),
                    Size::new(4.0, 2.0),
                );

                frame.fill(&marker, zone_color(peak));
            }
        }

        // Peak-Hold bleibt unabhängig von der RMS-Anzeige sichtbar.
        if hold.is_finite() && hold > -59.0 {
            let y = y_for(hold, bar_top, bar_height).round();

            let marker = Path::rectangle(
                Point::new(x, y),
                Size::new(4.0, 1.0),
            );

            frame.fill(&marker, HOLD);
        }
    }

    draw_clip(frame, width, snapshot.clip);
}

fn draw_clip(frame: &mut Frame, width: f32, clipped: bool) {
    let indicator = Path::rectangle(
        Point::ORIGIN,
        Size::new(width, CLIP_HEIGHT),
    );

    frame.fill(
        &indicator,
        if clipped { CLIP } else { NO_CLIP },
    );
}
