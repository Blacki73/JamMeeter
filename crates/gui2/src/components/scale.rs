
use crate::theme::t;
use iced::alignment;
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Program};
use iced::widget::container;
use iced::{
    Element, Font, Length, Point, Rectangle, Renderer, Size, Theme,
};

use crate::utils::db::db_to_pos;

const TICKS: [f32; 9] = [12.0, 6.0, 0.0, -6.0, -12.0, -20.0, -30.0, -40.0, -60.0];

const SCALE_WIDTH: f32 = 23.0;

/// Breite, die ohne Skala (`Shapes::fader_scale = false`) an den Fader geht:
/// die Skala plus ein Abstand der Zeile (`spacing`).
pub fn freed_width(spacing: f32) -> f32 {
    SCALE_WIDTH + spacing
}
const TEXT_SIZE: f32 = 9.0;
const SHORT_TICK_WIDTH: f32 = 4.0;
const ZERO_TICK_WIDTH: f32 = 7.0;

pub struct Scale;

impl Scale {
    pub fn view<Message: 'static>() -> Element<'static, Message> {
        container(
            Canvas::new(Self)
                .width(Length::Fixed(SCALE_WIDTH))
                .height(Length::Fill),
        )
        .width(Length::Fixed(SCALE_WIDTH))
        .height(Length::Fill)
        .into()
    }
}

impl<Message> Program<Message> for Scale {
    type State = super::cached::Cached;

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        vec![state.draw(renderer, bounds.size(), (), |frame| draw_scale(frame, bounds.height))]
    }
}

/// Beschriftung und Striche über die Höhe `height`.
fn draw_scale(frame: &mut Frame, height: f32) {

        let text_color = t().knob_label;
        let zero_color = t().scale_zero;
        let tick_color = t().scale_tick;
        let zero_tick_color = t().knob_label;

        for db in TICKS {
            let (top, span) = super::fader::travel(height);
            let y = top + (1.0 - db_to_pos(db)) * span;

            let label = if db == 0.0 {
                "0".to_string()
            } else {
                format!("{}", db.abs() as i32)
            };

            frame.fill_text(canvas::Text {
                content: label,
                position: Point::new(
                    SCALE_WIDTH - 7.0,
                    y,
                ),
                color: if db == 0.0 {
                    zero_color
                } else {
                    text_color
                },
                size: TEXT_SIZE.into(),
                font: Font::MONOSPACE,
                align_x: iced::Alignment::End.into(),
                align_y: alignment::Vertical::Center,
                ..canvas::Text::default()
            });

            let tick_width = if db == 0.0 {
                ZERO_TICK_WIDTH
            } else {
                SHORT_TICK_WIDTH
            };

            let tick_color = if db == 0.0 {
                zero_tick_color
            } else {
                tick_color
            };

            frame.fill_rectangle(
                Point::new(SCALE_WIDTH - tick_width, (y - 0.5).max(0.0)),
                Size::new(tick_width, 1.0),
                tick_color,
            );
        }
}
