//! „Ellbogen“-Rahmen (`FrameStyle::Elbow`, docs/PlanThemes.md 5d): Farbbalken
//! oben, links und unten mit gerundeten Außenecken und Innenkehlen, wie ein
//! eckiges „[“. Er liegt im vorhandenen Innenabstand und ändert keine Größe.
//! Der Canvas meldet keine Mausinteraktion, auch nicht als obere Ebene.

use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path};
use iced::widget::{container, Stack};
use iced::{mouse, Color, Element, Length, Padding, Point, Rectangle, Renderer, Theme};

use crate::theme::{s, t, FrameStyle};

/// Breite der Balken (px).
#[derive(Debug, Clone, Copy)]
pub struct Bands {
    pub left: f32,
    pub top: f32,
    pub bottom: f32,
}

/// Kanal und Bus: oben so hoch wie die Namenszeile (Innenabstand 8 +
/// Zeile 16 + 2), links und unten im Innenabstand.
pub const STRIP: Bands = Bands { left: 6.0, top: 26.0, bottom: 6.0 };
/// Dialoge: dünn, alle im Innenabstand (≥ 12 px).
pub const DIALOG: Bands = Bands { left: 6.0, top: 6.0, bottom: 6.0 };

/// Ist der Ellbogen-Rahmen im aktiven Theme an?
pub fn on() -> bool {
    s().frame == FrameStyle::Elbow
}

/// Kanal oder Bus: `content` mit Innenabstand, der Rahmen darunter (der
/// Name steht im oberen Balken).
pub fn strip<'a, M: 'a>(content: impl Into<Element<'a, M>>, padding: f32, color: Color) -> Element<'a, M> {
    Stack::new()
        .push(container(content).padding(padding))
        .push_under(canvas(color, STRIP))
        .into()
}

/// Dialog: im Ellbogen-Theme der Rahmen über dem Inhalt (im Innenabstand),
/// sonst `content` unverändert.
pub fn dialog<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    let content = content.into();
    if !on() {
        return content;
    }
    Stack::new().push(content).push(canvas(t().frame_dialog, DIALOG)).into()
}

/// Innenabstand des äußeren Kanal-Containers: im Ellbogen-Theme sitzt er in
/// `strip`.
pub fn outer_padding(padding: f32) -> Padding {
    if on() { Padding::ZERO } else { Padding::from(padding) }
}

fn canvas<'a, M: 'a>(color: Color, bands: Bands) -> Element<'a, M> {
    Canvas::new(ElbowCanvas { color, bands }).width(Length::Fill).height(Length::Fill).into()
}

struct ElbowCanvas {
    color: Color,
    bands: Bands,
}

impl<M> canvas::Program<M> for ElbowCanvas {
    type State = ();

    fn draw(&self, _state: &(), renderer: &Renderer, _theme: &Theme, bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill(&path(bounds.width, bounds.height, self.bands), self.color);
        vec![frame.into_geometry()]
    }
}

/// Umriss des Rahmens in einem `w`×`h`-Feld.
fn path(w: f32, h: f32, b: Bands) -> Path {
    // Außenradius: oben so groß, wie der Balken es erlaubt; Innenkehle klein.
    let r_top = (b.top * 0.75).clamp(b.left, 18.0).min(h / 2.0);
    let r_bot = (b.bottom * 1.5).clamp(b.left, 12.0).min(h / 2.0);
    let r_in = 4.0;
    Path::new(|p| {
        p.move_to(Point::new(0.0, r_top));
        p.arc_to(Point::new(0.0, 0.0), Point::new(r_top, 0.0), r_top);
        p.line_to(Point::new(w, 0.0));
        p.line_to(Point::new(w, b.top));
        p.line_to(Point::new(b.left + r_in, b.top));
        p.arc_to(Point::new(b.left, b.top), Point::new(b.left, b.top + r_in), r_in);
        p.line_to(Point::new(b.left, h - b.bottom - r_in));
        p.arc_to(Point::new(b.left, h - b.bottom), Point::new(b.left + r_in, h - b.bottom), r_in);
        p.line_to(Point::new(w, h - b.bottom));
        p.line_to(Point::new(w, h));
        p.line_to(Point::new(r_bot, h));
        p.arc_to(Point::new(0.0, h), Point::new(0.0, h - r_bot), r_bot);
        p.close();
    })
}
