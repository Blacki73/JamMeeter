
use iced::mouse;
use iced::widget::canvas::{
    self, Cache, Canvas, Frame, Geometry, Path, Stroke,
};
use iced::widget::{column, container, text};
use iced::{
    Color, Element, Length, Point, Rectangle, Renderer,
    Size, Theme,
};

const TILT_DB: f32 = 10.0;
const PRESENCE_DB: f32 = 10.0;
const MUD_DB: f32 = 5.0;

const LOW_TILT: usize = 8;
const MUD: usize = 9;
const PRESENCE: usize = 10;
const HIGH_TILT: usize = 11;

const PAD_HEIGHT: f32 = 56.0;
const DOT_SIZE: f32 = 9.0;

#[derive(Debug, Clone)]
pub enum ColorPadMessage {
    Changed { x: f32, y: f32 },
}

#[derive(Debug, Clone, Copy)]
pub struct ColorPadState {
    pub x: f32,
    pub y: f32,
}

impl ColorPadState {
    pub fn from_eq_bands(bands: &[EqBand]) -> Self {
        let low = bands
            .get(LOW_TILT)
            .map(|band| band.gain_db)
            .unwrap_or(0.0);

        let high = bands
            .get(HIGH_TILT)
            .map(|band| band.gain_db)
            .unwrap_or(0.0);

        let presence = bands
            .get(PRESENCE)
            .map(|band| band.gain_db)
            .unwrap_or(0.0);

        Self {
            x: ((high - low) / (2.0 * TILT_DB)).clamp(-1.0, 1.0),
            y: (presence / PRESENCE_DB).clamp(-1.0, 1.0),
        }
    }

    pub fn neutral(self) -> bool {
        self.x.abs() < 0.02 && self.y.abs() < 0.02
    }
}

/// Minimaler Adapter für die EQ-Daten.
/// Falls dein Mixer-Modell bereits einen EQ-Band-Typ besitzt,
/// diesen Typ hier durch den bestehenden Typ ersetzen.
#[derive(Debug, Clone, Copy)]
pub struct EqBand {
    pub gain_db: f32,
}

/// Erstellt das Color-Pad für einen Strip.
pub fn view(
    state: ColorPadState,
) -> Element<'static, ColorPadMessage> {
    let pad = Canvas::new(PadCanvas {
        state,
        cache: Cache::new(),
    })
    .width(Length::Fill)
    .height(PAD_HEIGHT);

    column![
        pad,
        container(
            text("COLOR")
                .size(10)
                .color(Color::from_rgb(0.69, 0.71, 0.75)),
        )
        .center_x(Length::Fill),
    ]
    .spacing(3)
    .width(Length::Fill)
    .into()
}

struct PadCanvas {
    state: ColorPadState,
    cache: Cache,
}

impl<Message> canvas::Program<Message> for PadCanvas
where
    Message: From<ColorPadMessage>,
{
    type State = InteractionState;

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let geometry = self.cache.draw(renderer, bounds.size(), |frame| {
            draw_pad(frame, bounds.size(), self.state, state.dragging);
        });

        vec![geometry]
    }

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let Some(position) = cursor.position_in(bounds) else {
            return None;
        };

        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left,
            )) => {
                state.dragging = true;

                let (x, y) = normalized_position(position, bounds.size());

                Some(
                    canvas::Action::publish(
                        ColorPadMessage::Changed { x, y }.into(),
                    )
                    .and_capture(),
                )
            }

            canvas::Event::Mouse(mouse::Event::CursorMoved { .. })
                if state.dragging =>
            {
                let (x, y) = normalized_position(position, bounds.size());

                Some(
                    canvas::Action::publish(
                        ColorPadMessage::Changed { x, y }.into(),
                    )
                    .and_capture(),
                )
            }

            canvas::Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Left,
            )) => {
                state.dragging = false;

                Some(canvas::Action::capture())
            }

            canvas::Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Right,
            )) => {
                Some(
                    canvas::Action::publish(
                        ColorPadMessage::Changed { x: 0.0, y: 0.0 }
                            .into(),
                    )
                    .and_capture(),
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
        // Nur über dem Pad einen eigenen Zeiger melden – iced fragt jedes
        // Canvas ab, sonst gälte er im ganzen Fenster.
        if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

#[derive(Default)]
struct InteractionState {
    dragging: bool,
}

fn normalized_position(position: Point, size: Size) -> (f32, f32) {
    let x = (position.x / size.width * 2.0 - 1.0).clamp(-1.0, 1.0);
    let y = (1.0 - position.y / size.height * 2.0).clamp(-1.0, 1.0);

    (x, y)
}

fn draw_pad(
    frame: &mut Frame,
    size: Size,
    state: ColorPadState,
    dragging: bool,
) {
    let background = Color::from_rgb(0.08, 0.09, 0.11);
    let border = Color::from_rgb(0.23, 0.25, 0.28);
    let axis = Color::from_rgba(1.0, 1.0, 1.0, 0.07);

    frame.fill_rectangle(
        Point::ORIGIN,
        size,
        background,
    );

    let outline = Path::rectangle(
        Point::ORIGIN,
        size,
    );

    frame.stroke(
        &outline,
        Stroke::default()
            .with_color(border)
            .with_width(1.0),
    );

    // Mittelachsen
    let horizontal = Path::line(
        Point::new(0.0, size.height / 2.0),
        Point::new(size.width, size.height / 2.0),
    );

    let vertical = Path::line(
        Point::new(size.width / 2.0, 0.0),
        Point::new(size.width / 2.0, size.height),
    );

    frame.stroke(
        &horizontal,
        Stroke::default().with_color(axis).with_width(1.0),
    );

    frame.stroke(
        &vertical,
        Stroke::default().with_color(axis).with_width(1.0),
    );

    // Position des Punkts
    let center = Point::new(
        ((state.x + 1.0) / 2.0) * size.width,
        ((1.0 - state.y) / 2.0) * size.height,
    );

    let dot = Path::circle(center, DOT_SIZE / 2.0);

    let neutral = state.neutral();

    let dot_border = if neutral {
        Color::from_rgb(0.49, 0.52, 0.56)
    } else {
        Color::from_rgb(0.44, 0.72, 1.0)
    };

    frame.fill(
        &dot,
        Color::from_rgb(0.14, 0.16, 0.19),
    );

    frame.stroke(
        &dot,
        Stroke::default()
            .with_color(dot_border)
            .with_width(2.0),
    );

    if dragging {
        let glow = Path::circle(center, DOT_SIZE / 2.0 + 3.0);

        frame.stroke(
            &glow,
            Stroke::default()
                .with_color(Color::from_rgba(0.44, 0.72, 1.0, 0.35))
                .with_width(1.0),
        );
    }
}

/// Aktualisiert die vier Voice-EQ-Bänder.
///
/// Die restlichen Bänder bleiben unverändert. Die Rückgabe kann
/// direkt an den EQ-Service des Mixers übergeben werden.
pub fn apply_to_bands(
    bands: &mut [EqBand],
    x: f32,
    y: f32,
) {
    let x = x.clamp(-1.0, 1.0);
    let y = y.clamp(-1.0, 1.0);

    if let Some(band) = bands.get_mut(LOW_TILT) {
        band.gain_db = round_tenth(-x * TILT_DB);
    }

    if let Some(band) = bands.get_mut(HIGH_TILT) {
        band.gain_db = round_tenth(x * TILT_DB);
    }

    if let Some(band) = bands.get_mut(PRESENCE) {
        band.gain_db = round_tenth(y * PRESENCE_DB);
    }

    if let Some(band) = bands.get_mut(MUD) {
        band.gain_db = round_tenth(-y * MUD_DB);
    }
}

fn round_tenth(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}
