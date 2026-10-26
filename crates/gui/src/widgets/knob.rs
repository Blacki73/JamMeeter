use iced::mouse;
use iced::widget::canvas::{self, Action, Event};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Theme};

use super::vdrag::DragState;
use crate::theme::AppTheme;

pub type KnobCallback = Box<dyn Fn(f32) + Send + 'static>;

#[derive(Clone)]
pub struct Knob {
    label: String,
    min: f32,
    max: f32,
    value: f32,
    bypass: bool,
    on_change: Option<std::sync::Arc<KnobCallback>>,
}

impl Knob {
    pub fn new(label: impl Into<String>, min: f32, max: f32, value: f32) -> Self {
        let value = value.clamp(min, max);

        Self {
            label: label.into(),
            min,
            max,
            value,
            bypass: false,
            on_change: None,
        }
    }

    pub fn on_change<F>(mut self, f: F) -> Self
    where
        F: Fn(f32) + Send + 'static,
    {
        self.on_change = Some(std::sync::Arc::new(Box::new(f)));
        self
    }

    pub fn toggle_bypass(&mut self) {
        self.bypass = !self.bypass;
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn view(self) -> Element<'static, crate::Message, Theme, Renderer> {
        canvas::Canvas::new(self)
            .width(Length::Fixed(34.0))
            .height(Length::Fixed(70.0))
            .into()
    }
}

impl canvas::Program<crate::Message, Theme, Renderer> for Knob {
    type State = DragState;

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());

        let app_theme = match theme {
            Theme::Custom(_) => AppTheme::new(),
            _ => AppTheme::new(),
        };

        let center = Point::new(bounds.width / 2.0, 25.0);

        frame.fill(&canvas::Path::circle(center, 14.0), app_theme.bg3);

        frame.stroke(
            &canvas::Path::circle(center, 14.0),
            canvas::Stroke::default()
                .with_width(2.0)
                .with_color(app_theme.border1),
        );

        let t = if self.max > self.min {
            ((self.value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let angle = (-135.0 + 270.0 * t).to_radians();
        let end = Point::new(center.x + 12.0 * angle.cos(), center.y + 12.0 * angle.sin());

        let start_angle = (-135.0_f32).to_radians();
        let start = Point::new(
            center.x + 12.0 * start_angle.cos(),
            center.y + 12.0 * start_angle.sin(),
        );

        let path = canvas::Path::line(start, end);

        frame.stroke(
            &path,
            canvas::Stroke::default()
                .with_width(2.0)
                .with_color(if self.bypass {
                    app_theme.text3
                } else {
                    app_theme.accent
                }),
        );

        let label_color = if cursor.is_over(bounds) && !self.bypass {
            app_theme.accent
        } else {
            app_theme.text2
        };

        frame.fill_text(canvas::Text {
            content: self.label.clone(),
            position: Point::new(bounds.width / 2.0, 55.0),
            color: label_color,
            size: iced::Pixels(10.0),
            align_x: iced::alignment::Horizontal::Center.into(),
            align_y: iced::alignment::Vertical::Center.into(),
            ..canvas::Text::default()
        });

        vec![frame.into_geometry()]
    }

    fn update(
        &self,
        state: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<Action<crate::Message>> {
        let position = cursor.position_in(bounds)?;

        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.dragging = true;
                state.pos = (1.0 - position.y / bounds.height.max(1.0)).clamp(0.0, 1.0);

                Some(Action::request_redraw())
            }

            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging => {
                state.pos = (1.0 - position.y / bounds.height.max(1.0)).clamp(0.0, 1.0);

                let value = self.min + state.pos * (self.max - self.min);

                if let Some(callback) = &self.on_change {
                    callback(value);
                }

                Some(Action::request_redraw())
            }

            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.dragging = false;
                Some(Action::request_redraw())
            }

            _ => None,
        }
    }
}
