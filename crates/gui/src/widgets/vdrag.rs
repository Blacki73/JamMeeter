use iced::{Point, Rectangle};

#[derive(Debug, Clone, Default)]
pub struct DragState {
    pub pos: f32,
    pub dragging: bool,
}

impl DragState {
    pub fn new(initial: f32) -> Self {
        Self {
            pos: initial.clamp(0.0, 1.0),
            dragging: false,
        }
    }

    pub fn start(&mut self, cursor: Point, bounds: Rectangle) -> bool {
        if cursor.x >= 0.0
            && cursor.y >= 0.0
            && cursor.x <= bounds.width
            && cursor.y <= bounds.height
        {
            self.dragging = true;
            self.update(cursor, bounds);
            true
        } else {
            false
        }
    }

    pub fn update(&mut self, cursor: Point, bounds: Rectangle) {
        if self.dragging {
            let height = bounds.height.max(1.0);
            self.pos = ((height - cursor.y) / height).clamp(0.0, 1.0);
        }
    }

    pub fn map(&self, min: f32, max: f32) -> f32 {
        min + self.pos * (max - min)
    }
}
