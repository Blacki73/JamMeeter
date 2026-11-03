
use iced::alignment;
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Program};
use iced::widget::container;
use iced::{
    Color, Element, Font, Length, Point, Rectangle, Renderer, Size, Theme,
};

use crate::utils::db::db_to_pos;

const TICKS: [f32; 9] = [12.0, 6.0, 0.0, -6.0, -12.0, -20.0, -30.0, -40.0, -60.0];

const SCALE_WIDTH: f32 = 23.0;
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
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let height = bounds.height;

        let text_color = Color::from_rgb8(145, 148, 155);
        let zero_color = Color::from_rgb8(185, 188, 195);
        let tick_color = Color::from_rgb8(75, 78, 85);
        let zero_tick_color = Color::from_rgb8(145, 148, 155);

        for db in TICKS {
            let y = (1.0 - db_to_pos(db)) * height;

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
                horizontal_alignment: alignment::Horizontal::Right,
                vertical_alignment: alignment::Vertical::Center,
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
                Rectangle {
                    x: SCALE_WIDTH - tick_width,
                    y: (y - 0.5).max(0.0),
                    width: tick_width,
                    height: 1.0,
                },
                tick_color,
            );
        }

        vec![frame.into_geometry()]
    }
}
