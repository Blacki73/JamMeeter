
use crate::theme::{alpha, t};
use iced::mouse;
use iced::widget::canvas::{
    self, Cache, Canvas, Frame, Geometry, Path, Stroke,
};
use iced::widget::{column, container};
use iced::{
    Element, Length, Point, Rectangle, Renderer,
    Size, Theme,
};
use crate::theme::label;
use lm_i18n::tr;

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
    pub fn neutral(self) -> bool {
        self.x.abs() < 0.02 && self.y.abs() < 0.02
    }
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
            label(tr!("COLOR"))
                .size(10)
                .color(t().text_2),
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
        // Ziehen geht auch außerhalb des Pads weiter (Werte werden begrenzt);
        // alles andere nur über dem Pad.
        if state.dragging {
            match event {
                canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                    let position = cursor.position_from(bounds.position())?;
                    let (x, y) = normalized_position(position, bounds.size());
                    return Some(canvas::Action::publish(ColorPadMessage::Changed { x, y }.into()).and_capture());
                }
                canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    state.dragging = false;
                    return Some(canvas::Action::capture());
                }
                _ => {}
            }
        }
        let position = cursor.position_in(bounds)?;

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
    let background = t().pad_bg;
    let border = t().border;
    let axis = alpha(t().ink, 0.07);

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
        t().text_3
    } else {
        t().control
    };

    frame.fill(
        &dot,
        t().fader_cap,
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
                .with_color(alpha(t().control, 0.35))
                .with_width(1.0),
        );
    }
}
