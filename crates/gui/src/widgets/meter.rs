use iced::widget::canvas::{self, Program};
use iced::{Element, Length, Point, Rectangle, Renderer, Theme};

use crate::theme::AppTheme;

#[derive(Debug, Clone)]
pub struct Meter {
    /// Current RMS values (0.0 .. 1.0) for left/right.
    pub rms: [f32; 2],
}

impl Meter {
    pub fn new(rms: [f32; 2]) -> Self {
        Self { rms }
    }

    pub fn view(self) -> Element<'static, crate::Message, Theme, Renderer> {
        canvas::Canvas::new(self)
            .width(Length::Fixed(12.0))
            .height(Length::Fixed(100.0))
            .into()
    }
}

impl Program<crate::Message, Theme, Renderer> for Meter {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let app_theme = AppTheme::new();

        for (i, &value) in self.rms.iter().enumerate() {
            let height = bounds.height * value.clamp(0.0, 1.0);
            let x = i as f32 * 6.0;

            let rect = Rectangle {
                x,
                y: bounds.height - height,
                width: 4.0,
                height,
            };

            frame.fill_rectangle(
                Point::new(rect.x, rect.y),
                iced::Size::new(rect.width, rect.height),
                app_theme.meter_green,
            );
        }

        vec![frame.into_geometry()]
    }
}
