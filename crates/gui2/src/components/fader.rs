
use crate::theme::t;
use std::time::{Duration, Instant};

use iced::mouse;
use iced::widget::canvas::{
    self, Canvas, Frame, Geometry, Path, Stroke,
};
use iced::widget::container;
use iced::{
    Element, Length, Point, Rectangle, Renderer, Size, Theme,
};

use crate::utils::db::{db_to_pos, pos_to_db, FADER_MAX_DB, FADER_MIN_DB};

/// Breite des Bus-Faders (Eingangskanäle: `input_strip::FADER_WIDTH`).
pub const FADER_WIDTH: f32 = 34.0;
const HANDLE_HEIGHT: f32 = 14.0;
const TRACK_WIDTH: f32 = 4.0;
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(350);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FaderMessage {
    /// Drag wurde begonnen. Der Wert ist die Position des ersten Klicks.
    Start(f32),

    /// Gain wurde verändert.
    Changed(f32),

    /// Drag wurde beendet.
    End,
}

/// Fader mit eigener Breite; der Griff füllt die Breite aus. Input-Strips nutzen
/// einen schmaleren Fader, damit rechts daneben die Routing-/M/S-Spalte Platz
/// hat (BUG-004).
pub fn view_with_width(value: f32, width: f32) -> Element<'static, FaderMessage> {
    let canvas = Canvas::new(FaderCanvas { value })
        .width(width)
        .height(Length::Fill);

    container(canvas)
        .width(width)
        .height(Length::Fill)
        .into()
}

struct FaderCanvas {
    value: f32,
}

#[derive(Default)]
struct InteractionState {
    dragging: bool,
    last_click: Option<Instant>,
    cache: super::cached::Cached,
}

impl canvas::Program<FaderMessage> for FaderCanvas {
    type State = InteractionState;

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        vec![state.cache.draw(renderer, bounds.size(), self.value.to_bits(), |frame| {
            draw_fader(frame, bounds.size(), self.value)
        })]
    }

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<FaderMessage>> {
        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left,
            )) => {
                let Some(position) = cursor.position_in(bounds) else {
                    return None;
                };

                let now = Instant::now();

                // Doppelklick: auf Unity Gain zurücksetzen.
                if state
                    .last_click
                    .is_some_and(|last| now.duration_since(last) <= DOUBLE_CLICK_TIME)
                {
                    state.last_click = None;
                    state.dragging = false;

                    return Some(
                        canvas::Action::publish(FaderMessage::Changed(0.0))
                            .and_capture(),
                    );
                }

                state.last_click = Some(now);
                state.dragging = true;

                let value = position_to_gain(position, bounds.size());

                Some(
                    canvas::Action::publish(FaderMessage::Start(value))
                        .and_capture(),
                )
            }

            canvas::Event::Mouse(mouse::Event::CursorMoved { .. })
                if state.dragging =>
            {
                let Some(position) = cursor.position_in(bounds) else {
                    return Some(canvas::Action::capture());
                };

                let value = position_to_gain(position, bounds.size());

                Some(
                    canvas::Action::publish(FaderMessage::Changed(value))
                        .and_capture(),
                )
            }

            canvas::Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Left,
            )) if state.dragging => {
                state.dragging = false;

                Some(
                    canvas::Action::publish(FaderMessage::End)
                        .and_capture(),
                )
            }

            // Nur der Fader unter dem Mauszeiger: ohne Bounds-Prüfung bekäme
            // jeder Fader-Canvas den Rechtsklick und alle sprängen auf 0 dB
            // (BUG-007).
            canvas::Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Right,
            )) if cursor.is_over(bounds) => {
                state.dragging = false;
                state.last_click = None;

                Some(
                    canvas::Action::publish(FaderMessage::Changed(0.0))
                        .and_capture(),
                )
            }

            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                cursor.position_in(bounds)?;

                let steps = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => {
                        if *y > 0.0 {
                            1.0
                        } else if *y < 0.0 {
                            -1.0
                        } else {
                            0.0
                        }
                    }
                };

                if steps == 0.0 {
                    return None;
                }

                let current = if self.value.is_finite() {
                    self.value
                } else {
                    FADER_MIN_DB
                };

                let next = (current + steps * 0.5)
                    .clamp(FADER_MIN_DB, FADER_MAX_DB);

                Some(
                    canvas::Action::publish(FaderMessage::Changed(next))
                        .and_capture(),
                )
            }

            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.dragging {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

fn position_to_gain(position: Point, size: Size) -> f32 {
    if size.height <= 0.0 {
        return f32::NEG_INFINITY;
    }

    let normalized = 1.0 - position.y / size.height;
    pos_to_db(normalized.clamp(0.0, 1.0))
}

/// `CapStyle::Round`: breite Bahn, unter dem Knopf in `fader_slot` gefüllt,
/// darüber nur umrandet; runder Knopf mit Ring in `fader_slot` und dem dB-Wert
/// auf einem dunklen Schild. Die Wertzuordnung (Mitte des Knopfs = `db_to_pos`)
/// ist die der anderen Formen.
fn draw_round(frame: &mut Frame, size: Size, value: f32) {
    let t = t();
    // Schmal wie bisher neben der Skala; ohne Skala (breiter Fader) wächst die
    // Bahn bis 22 px und der Knopf bis 40 px mit.
    let track_w = (size.width * 0.55).min(14.0).max((size.width * 0.4).min(22.0)).round();
    let x = (size.width - track_w) / 2.0;
    let d = (size.width - 2.0).min(30.0).max((size.width * 0.7).min(40.0));
    let r = d / 2.0;
    let cy = ((1.0 - db_to_pos(value)) * size.height).clamp(r, (size.height - r).max(r));

    // Umriss der ganzen Bahn, Füllung vom Knopf bis unten.
    let outline = Path::rounded_rectangle(
        Point::new(x + 0.75, 0.75),
        Size::new(track_w - 1.5, size.height - 1.5),
        iced::border::Radius::from(track_w / 2.0),
    );
    frame.stroke(&outline, Stroke::default().with_color(t.fader_slot).with_width(1.5));
    let filled = Path::rounded_rectangle(
        Point::new(x, cy),
        Size::new(track_w, (size.height - cy).max(track_w)),
        iced::border::Radius::from(track_w / 2.0),
    );
    frame.fill(&filled, t.fader_slot);

    let center = Point::new(size.width / 2.0, cy);
    let knob = Path::circle(center, r - 1.0);
    frame.fill(&knob, t.fader_cap);
    frame.stroke(&knob, Stroke::default().with_color(t.fader_slot).with_width(2.0));

    let text_size = (d * 0.32).max(7.0);
    let plate_w = d * 0.86;
    let plate_h = text_size + 4.0;
    let plate = Path::rounded_rectangle(
        Point::new(center.x - plate_w / 2.0, center.y - plate_h / 2.0),
        Size::new(plate_w, plate_h),
        iced::border::Radius::from(plate_h / 2.0),
    );
    frame.fill(&plate, crate::theme::alpha(t.panel_deep, 0.55));

    let label = if value.abs() < 0.05 { "0dB".to_string() } else { format!("{value:.1}") };
    frame.fill_text(canvas::Text {
        content: label,
        position: center,
        color: t.text_1,
        size: text_size.into(),
        font: crate::theme::font_or_default(),
        align_x: iced::Alignment::Center.into(),
        align_y: iced::alignment::Vertical::Center,
        ..canvas::Text::default()
    });
}

/// `CapStyle::Track`: breite Bahn in `fader_slot`, oben und unten rund; von
/// unten bis zum Wert in `control` gefüllt. Die obere Rundung der Füllung ist
/// der Knopf, ihr Mittelpunkt steht auf dem Wert (wie bei den anderen Formen).
fn draw_track(frame: &mut Frame, size: Size, value: f32) {
    let t = t();
    // Eingangskanal (24 px): 14 px Bahn, Bus (34 px): 20 px, ohne Skala bis 22.
    let track_w = (size.width * 0.6).round().clamp(8.0, 22.0);
    let x = ((size.width - track_w) / 2.0).round();
    let r = track_w / 2.0;
    let radius = iced::border::Radius::from(r);
    let track = Path::rounded_rectangle(Point::new(x, 0.0), Size::new(track_w, size.height), radius);
    frame.fill(&track, t.fader_slot);
    let cy = ((1.0 - db_to_pos(value)) * size.height).clamp(r, (size.height - r).max(r));
    let top = cy - r;
    let filled = Path::rounded_rectangle(Point::new(x, top), Size::new(track_w, (size.height - top).max(track_w)), radius);
    frame.fill(&filled, t.control);
}

fn draw_fader(frame: &mut Frame, size: Size, value: f32) {
    let t = t();
    match crate::theme::s().fader_cap {
        crate::theme::CapStyle::Round => return draw_round(frame, size, value),
        crate::theme::CapStyle::Track => return draw_track(frame, size, value),
        _ => {}
    }
    let bg_0 = t.fader_slot;
    let bg_3 = t.fader_cap;
    let bg_4 = t.surface_hover;
    let border = t.fader_border;
    let highlight = t.text_1;

    // Track
    let track_x = (size.width - TRACK_WIDTH) / 2.0;

    let track = Path::rounded_rectangle(
        Point::new(track_x, 0.0),
        Size::new(TRACK_WIDTH, size.height),
        iced::border::Radius::from(TRACK_WIDTH / 2.0),
    );

    frame.fill(&track, bg_0);

    // Unity-Gain-Markierung
    let unity_y = (1.0 - db_to_pos(0.0)) * size.height;

    let unity = Path::line(
        Point::new(track_x - 3.0, unity_y),
        Point::new(track_x + TRACK_WIDTH + 3.0, unity_y),
    );

    frame.stroke(
        &unity,
        Stroke::default()
            .with_color(bg_4)
            .with_width(1.0),
    );

    // Handle
    let normalized = db_to_pos(value);

    let handle_top = ((1.0 - normalized) * size.height
        - HANDLE_HEIGHT / 2.0)
        .clamp(0.0, (size.height - HANDLE_HEIGHT).max(0.0));

    if crate::theme::s().fader_cap == crate::theme::CapStyle::Pill {
        // Pille in der Bedienfarbe, Griffmarkierung in der Schrift auf Farbe.
        let pill = Path::rounded_rectangle(
            Point::new(1.0, handle_top),
            Size::new(size.width - 2.0, HANDLE_HEIGHT),
            (HANDLE_HEIGHT / 2.0).into(),
        );
        frame.fill(&pill, t.control);
        let line_y = handle_top + HANDLE_HEIGHT / 2.0;
        frame.stroke(
            &Path::line(Point::new(HANDLE_HEIGHT / 2.0, line_y), Point::new(size.width - HANDLE_HEIGHT / 2.0, line_y)),
            Stroke::default().with_color(t.text_on_color).with_width(2.0),
        );
        return;
    }

    let handle = Path::rectangle(
        Point::new(0.0, handle_top),
        Size::new(size.width, HANDLE_HEIGHT),
    );

    frame.fill(&handle, bg_3);

    frame.stroke(
        &handle,
        Stroke::default()
            .with_color(border)
            .with_width(1.0),
    );

    // Griffmarkierung
    let line_y = handle_top + HANDLE_HEIGHT / 2.0;

    let line = Path::line(
        Point::new(4.0, line_y),
        Point::new(size.width - 4.0, line_y),
    );

    frame.stroke(
        &line,
        Stroke::default()
            .with_color(highlight)
            .with_width(2.0),
    );
}
