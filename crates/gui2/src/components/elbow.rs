//! „Ellbogen“-Rahmen (`FrameStyle::Elbow`, docs/PlanThemes.md 5d): Farbbalken
//! oben, links und unten mit gerundeten Außenecken und Innenkehlen, wie ein
//! eckiges „[“. Er liegt im vorhandenen Innenabstand und ändert keine Größe.
//! Der Canvas meldet keine Mausinteraktion, auch nicht als obere Ebene.

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self as core_renderer, Quad, Renderer as _};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{overlay, Clipboard, Shell};
use iced::widget::canvas::{self, Canvas, Geometry, Path};
use iced::widget::{container, Stack};
use iced::{border, mouse, Border, Color, Element, Event, Length, Padding, Point, Rectangle, Renderer, Size, Theme, Vector};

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
/// Gruppenrahmen (BUG-045): oberer Balken mit Gruppenname, links und unten
/// schmaler; `GROUP_INNER` Luft zwischen Balken und Kanälen.
pub const GROUP_TOP: f32 = 24.0;
pub const GROUP_LEFT: f32 = 8.0;
pub const GROUP_BOTTOM: f32 = 8.0;
pub const GROUP_INNER: f32 = 8.0;

/// Breite, die ein Gruppenrahmen links zu den Kanälen dazugibt.
pub fn group_extra_width(left: bool) -> f32 {
    if left { GROUP_LEFT + GROUP_INNER } else { 0.0 }
}

/// Höhe, die Gruppenrahmen gegenüber der Überschrift ohne Rahmen (18 px +
/// 8 px Abstand) zusätzlich brauchen.
pub const GROUP_EXTRA_HEIGHT: f32 = GROUP_TOP + GROUP_INNER + GROUP_INNER + GROUP_BOTTOM - 26.0;

/// Kanalgruppe im Rahmen: `header` im oberen Balken (Text in
/// `text_on_color`), darunter `strips`; ohne linken Balken (`left = false`)
/// nur oben und unten, links ohne Rundung, damit eine Gruppe ohne Abstand
/// nahtlos an die vorige anschließt.
pub fn group<'a, M: 'a>(header: impl Into<Element<'a, M>>, strips: impl Into<Element<'a, M>>, color: Color, left: bool) -> Element<'a, M> {
    let content = iced::widget::column![
        container(header).height(GROUP_TOP).padding(Padding { left: 8.0, right: 8.0, ..Padding::ZERO }).align_y(iced::Alignment::Center),
        container(strips).height(Length::Fill).padding(Padding {
            top: GROUP_INNER,
            bottom: GROUP_BOTTOM + GROUP_INNER,
            left: group_extra_width(left),
            right: 0.0,
        }),
    ]
    .height(Length::Fill);
    let bands = Bands { left: if left { GROUP_LEFT } else { 0.0 }, top: GROUP_TOP, bottom: GROUP_BOTTOM };
    Element::new(StripFrame { content: content.into(), color, bg: t().rack_bg, bands })
}

/// Ist der Ellbogen-Rahmen im aktiven Theme an?
pub fn on() -> bool {
    s().frame == FrameStyle::Elbow
}

/// Kanal oder Bus: `content` mit Innenabstand, der Rahmen darunter (der
/// Name steht im oberen Balken). `bg` ist der deckende Grund des Kanals (die
/// Innenkehlen werden damit ausgespart).
///
/// Kein `Stack` mit Canvas: Jede weitere Stack-Ebene ist in iced eine eigene
/// Zeichenebene, und mit einer pro Kanal kam die Darstellung bei großem
/// Fenster nicht mehr im Pegeltakt nach. Der Rahmen sind zwei Rechtecke mit
/// gerundeten Ecken in derselben Ebene wie der Inhalt.
pub fn strip<'a, M: 'a>(content: impl Into<Element<'a, M>>, padding: f32, color: Color, bg: Color) -> Element<'a, M> {
    Element::new(StripFrame { content: container(content).padding(padding).into(), color, bg, bands: STRIP })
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
    type State = super::cached::Cached;

    fn draw(&self, state: &Self::State, renderer: &Renderer, _theme: &Theme, bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<Geometry> {
        let key = (self.color.into_rgba8(), format!("{:?}", self.bands));
        vec![state.draw(renderer, bounds.size(), key, |frame| {
            frame.fill(&path(bounds.width, bounds.height, self.bands), self.color);
        })]
    }
}

/// Umriss des Rahmens in einem `w`×`h`-Feld.
fn path(w: f32, h: f32, b: Bands) -> Path {
    // Außenradius: oben so groß, wie der Balken es erlaubt; Innenkehle klein.
    let (r_top, r_bot, r_in) = radii(h, b);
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

/// Außenradien oben/unten und Kehlradius für ein `w`×`h`-Feld (wie `path`).
fn radii(h: f32, b: Bands) -> (f32, f32, f32) {
    let r_top = (b.top * 0.75).clamp(b.left, 18.0).min(h / 2.0);
    let r_bot = (b.bottom * 1.5).clamp(b.left, 12.0).min(h / 2.0);
    (r_top, r_bot, 4.0)
}

/// Kanal-Rahmen als Hülle um den Inhalt (siehe `strip`).
struct StripFrame<'a, M> {
    content: Element<'a, M>,
    color: Color,
    bg: Color,
    bands: Bands,
}

impl<M> Widget<M, Theme, Renderer> for StripFrame<'_, M> {
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        self.content.as_widget_mut().operate(tree, layout, renderer, operation);
    }

    #[allow(clippy::too_many_arguments)]
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(tree, event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &core_renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let r = layout.bounds();
        let b = self.bands;
        // Ohne linken Balken: gerade Kante, schließt an eine Gruppe davor an.
        let (r_top, r_bot, r_in) = if b.left > 0.0 { radii(r.height, b) } else { (0.0, 0.0, 0.0) };
        // Außen in Rahmenfarbe (links oben/unten rund) …
        renderer.fill_quad(
            Quad {
                bounds: r,
                border: Border { radius: border::Radius::default().top_left(r_top).bottom_left(r_bot), ..Border::default() },
                ..Quad::default()
            },
            self.color,
        );
        // … innen der Grund des Kanals mit den Kehlen.
        let inner = Rectangle {
            x: r.x + b.left,
            y: r.y + b.top,
            width: (r.width - b.left).max(0.0),
            height: (r.height - b.top - b.bottom).max(0.0),
        };
        renderer.fill_quad(
            Quad {
                bounds: inner,
                border: Border { radius: border::Radius::default().top_left(r_in).bottom_left(r_in), ..Border::default() },
                ..Quad::default()
            },
            self.bg,
        );
        self.content.as_widget().draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(tree, layout, renderer, viewport, translation)
    }
}
