//! A simple circular knob widget.
//!
/// The original Svelte component supports linear and logarithmic travel,
/// a bypass toggle, and shows the value on hover.  For the Rust port we
/// implement the core behaviour:
///   * Circular slider with configurable range.
///   * Dragging via `vdrag::DragState`.
///   * Optional label that toggles bypass when clicked.
///
/// The widget is intentionally lightweight – it does not try to emulate
/// every visual nuance of the original but keeps the layout and colour
/// scheme consistent with the Svelte version.

use iced::{canvas, Element, Length, Point, Rectangle, Size};
use iced::widget::canvas::{self, Cursor, Event as CanvasEvent};
use crate::theme::AppTheme;
use super::vdrag::DragState;

/// Callback when the knob value changes.
pub type KnobCallback = Box<dyn Fn(f32) + Send + 'static>;

pub struct Knob {
    label: String,
    min: f32,
    max: f32,
    value: f32,
    bypass: bool,
    on_change: Option<KnobCallback>,
    drag_state: DragState,
}

impl Knob {
    pub fn new(label: impl Into<String>, min: f32, max: f32, value: f32) -> Self {
        let pos = (value - min).clamp(0.0, max - min) / (max - min);
        Self { label: label.into(), min, max, value, bypass: false, on_change: None, drag_state: DragState::new(pos) }
    }

    pub fn on_change<F>(mut self, f: F) -> Self
    where
        F: Fn(f32) + Send + 'static,
    {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Toggle bypass state.
    pub fn toggle_bypass(&mut self) {
        self.bypass ^= true;
    }
}

impl<'a> iced::Widget<crate::Message, crate::Theme, iced::Renderer> for Knob {
    type State = Self;

    fn new() -> Self { unimplemented!() }

    fn layout(&self, _renderer: &iced::Renderer, limits: &iced::layout::Limits) -> iced::layout::Node {
        // Fixed size 34x70 (like the Svelte version)
        let size = Size::new(34.0, 70.0);
        iced::layout::Node::new(limits.max(size))
    }

    fn draw(&self, _renderer: &mut iced::Renderer, theme: &crate::Theme, layout: iced::Layout<'_>, cursor: Cursor) -> iced::advanced::core::widget::DrawBackground {
        // Rendering handled by canvas.
        let bounds = layout.bounds();
        let mut frame = canvas::Frame::new(bounds);

        let theme = if let crate::Theme::Custom(app_theme) = theme { app_theme } else { &AppTheme::new() };

        // Draw background circle
        frame.fill_circle(Point::new(17.0, 35.0), 14.0, theme.bg3);
        frame.stroke_circle(Point::new(17.0, 35.0), 14.0, 2.0, theme.border1);

        // Draw knob arc representing current value
        let angle_start = -135.0_f32;
        let sweep = 270.0_f32;
        let t = (self.value - self.min) / (self.max - self.min);
        let angle_end = angle_start + sweep * t;

        let start_rad = (angle_start.to_radians());
        let end_rad = (angle_end.to_radians());
        let radius = 12.0;
        let center = Point::new(17.0, 35.0);
        let start_point = Point { x: center.x + radius * start_rad.cos(), y: center.y + radius * start_rad.sin() };
        let end_point = Point { x: center.x + radius * end_rad.cos(), y: center.y + radius * end_rad.sin() };

        frame.stroke_line(start_point, end_point, 2.0, if self.bypass { theme.text3 } else { theme.accent });

        // Label text – simplified rendering using iced::Text
        let label_style = iced::text::Style {
            color: Some(if cursor.is_over(layout.bounds()) && !self.bypass { theme.accent } else { theme.text2 }),
            ..Default::default()
        };
        frame.fill_text(iced::Text::new(&self.label).size(10).color(label_style.color.unwrap()));

        // Return the canvas widget
        let canvas = canvas::Canvas::new(self.clone()).width(Length::Units(bounds.width)).height(Length::Units(bounds.height));
        iced::advanced::core::widget::DrawBackground::from(canvas)
    }

    fn on_event(&mut self, _event: &iced::Event, layout: iced::Layout<'_>, cursor: Cursor, messages: &mut Vec<crate::Message>) -> iced::Status {
        let bounds = layout.bounds();
        if self.drag_state.handle_event(_event.into(), &canvas::Bounds { size: Size::new(bounds.width, bounds.height), ..Default::default() }) {
            // Map position to value
            let new_value = self.drag_state.map(self.min, self.max);
            self.value = new_value;
            if let Some(cb) = &self.on_change { cb(new_value); }
            return iced::Status::Captured;
        }
        iced::Status::Ignored
    }
}
