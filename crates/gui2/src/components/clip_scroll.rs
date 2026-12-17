//! Ausschnitt mit stufenlosem Versatz: legt den Inhalt um `offset` px nach
//! oben verschoben in die eigene Fläche und schneidet ihn an deren Rand ab.
//! Verdeckte Teile bekommen keine Maus: Außerhalb der Fläche sieht der Inhalt
//! den Zeiger nicht (sonst nähme ein weggescrollter Knopf den Klick auf den
//! Pfeil darüber an). Knopfspalte der Eingangskanäle.

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self as core_renderer, Renderer as _};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{overlay, Clipboard, Shell};
use iced::{mouse, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};

pub struct ClipScroll<'a, M> {
    content: Element<'a, M>,
    offset: f32,
}

pub fn clip_scroll<'a, M>(content: impl Into<Element<'a, M>>, offset: f32) -> ClipScroll<'a, M> {
    ClipScroll { content: content.into(), offset: offset.max(0.0) }
}

/// Der Zeiger, wie der Inhalt ihn sieht: nur innerhalb der Fläche.
fn inside(cursor: mouse::Cursor, bounds: Rectangle) -> mouse::Cursor {
    if cursor.is_over(bounds) {
        cursor
    } else {
        mouse::Cursor::Unavailable
    }
}

impl<M> Widget<M, Theme, Renderer> for ClipScroll<'_, M> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let size = limits.max();
        // Der Inhalt in voller Höhe (er ist höher als die Fläche).
        let inner = layout::Limits::new(Size::new(size.width, 0.0), Size::new(size.width, f32::INFINITY));
        let child = self.content.as_widget_mut().layout(&mut tree.children[0], renderer, &inner).move_to(Point::new(0.0, -self.offset));
        layout::Node::with_children(size, vec![child])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        if let Some(child) = layout.children().next() {
            self.content.as_widget_mut().operate(&mut tree.children[0], child, renderer, operation);
        }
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
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else { return };
        if let Some(child) = layout.children().next() {
            self.content.as_widget_mut().update(&mut tree.children[0], event, child, inside(cursor, clip), renderer, clipboard, shell, &clip);
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        let bounds = layout.bounds();
        let (Some(clip), Some(child)) = (bounds.intersection(viewport), layout.children().next()) else {
            return mouse::Interaction::None;
        };
        self.content.as_widget().mouse_interaction(&tree.children[0], child, inside(cursor, clip), &clip, renderer)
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
        let bounds = layout.bounds();
        let (Some(clip), Some(child)) = (bounds.intersection(viewport), layout.children().next()) else { return };
        renderer.with_layer(clip, |r| {
            self.content.as_widget().draw(&tree.children[0], r, theme, style, child, inside(cursor, clip), &clip);
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let child = layout.children().next()?;
        self.content.as_widget_mut().overlay(&mut tree.children[0], child, renderer, viewport, translation)
    }
}

impl<'a, M: 'a> From<ClipScroll<'a, M>> for Element<'a, M> {
    fn from(w: ClipScroll<'a, M>) -> Self {
        Element::new(w)
    }
}
