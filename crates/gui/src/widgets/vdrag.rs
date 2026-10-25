//! Simple drag helper for vertical sliders / knobs.
//!
/// The original Svelte app uses a custom `vdrag` action that reports the
/// current position and allows setting it programmatically.  For the Rust port we
/// provide a minimal abstraction that can be used with `iced::widget::canvas`
/// or `iced::widget::Button`.  It is intentionally lightweight – the goal
/// is to give the UI components a stable API without pulling in heavy
/// dependencies.

use iced::{mouse, widget::canvas::{self, Cursor, Event as CanvasEvent}, Point};

/// State that keeps track of a vertical drag.  The component using this helper
/// must store it in a `State` and forward events to `handle_event`.
#[derive(Debug, Clone, Default)]
pub struct DragState {
    /// Current value expressed as a percentage (0.0 – 1.0).
    pub pos: f32,
    /// Whether the pointer is currently pressed.
    pub dragging: bool,
}

impl DragState {
    /// Create a new drag state with the given initial value.
    pub fn new(initial: f32) -> Self {
        Self { pos: initial.clamp(0.0, 1.0), ..Default::default() }
    }

    /// Handle canvas events for this drag state.
    pub fn handle_event(&mut self, event: &CanvasEvent, bounds: &canvas::Bounds) -> bool {
        match event {
            CanvasEvent::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if bounds.intersects(Point { x: 0.0, y: 0.0 }) {
                    self.dragging = true;
                    true
                } else {
                    false
                }
            }
            CanvasEvent::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                self.dragging = false;
                true
            }
            CanvasEvent::Mouse(mouse::Event::CursorMoved { position }) if self.dragging => {
                // Convert Y to a 0..1 value – higher Y means lower value.
                let height = bounds.size.height.max(1.0);
                let new_pos = (height - position.y).clamp(0.0, height) / height;
                self.pos = new_pos;
                true
            }
            _ => false,
        }
    }

    /// Convert the current percentage to a value in the given range.
    pub fn map<T: Into<f32>>(self, min: T, max: T) -> f32 {
        let min_f = min.into();
        let max_f = max.into();
        self.pos * (max_f - min_f) + min_f
    }
}
