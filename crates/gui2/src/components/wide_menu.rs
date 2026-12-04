//! Breiteres Flyout für ein `pick_list`.
//!
//! iced 0.14 setzt die Breite des aufgeklappten Menüs fest auf die Breite des
//! Feldes (`pick_list.rs`: `Menu::width(bounds.width)`), ohne Einstellung. In
//! den schmalen Kanalzügen waren lange Gerätenamen dadurch abgeschnitten.
//!
//! `WideMenu` reicht alles an das innere Widget durch. Nur beim Öffnen des
//! Menüs bekommt das `pick_list` ein gedachtes, breiteres Feld an derselben
//! Stelle; das Menü wird so breit. Ragt es über den rechten Fensterrand,
//! wird es nach links geschoben (A-Busse liegen ganz rechts).

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::{mouse, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};

/// Schätzung der Zeichenbreite (Standardschrift) relativ zur Schriftgröße.
const CHAR_WIDTH: f32 = 0.6;
/// Größte Menübreite in Pixeln.
pub const MAX_WIDTH: f32 = 460.0;

/// Menübreite für Einträge mit höchstens `max_chars` Zeichen bei
/// Schriftgröße `text_size` und waagrechtem Innenabstand `padding_x` (je Seite).
pub fn width_for(max_chars: usize, text_size: f32, padding_x: f32) -> f32 {
    (max_chars as f32 * text_size * CHAR_WIDTH + padding_x * 2.0 + 8.0).min(MAX_WIDTH)
}

pub struct WideMenu<'a, Message> {
    content: Element<'a, Message>,
    menu_width: f32,
    /// Gedachtes Feld für das Overlay; lebt hier, weil das `Layout` des
    /// Overlays so lange gelten muss wie `&mut self`.
    fake: layout::Node,
}

/// Lässt das Menü von `content` (ein `pick_list`) mindestens `menu_width`
/// breit aufklappen.
pub fn wide_menu<'a, Message>(content: impl Into<Element<'a, Message>>, menu_width: f32) -> WideMenu<'a, Message> {
    WideMenu {
        content: content.into(),
        menu_width,
        fake: layout::Node::new(Size::ZERO),
    }
}

impl<'a, Message: 'a> Widget<Message, Theme, Renderer> for WideMenu<'a, Message> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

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

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content
            .as_widget_mut()
            .update(tree, event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let bounds = layout.bounds();
        let width = bounds.width.max(self.menu_width);
        let Self { content, fake, .. } = self;
        *fake = layout::Node::new(Size::new(width, bounds.height));
        let wide = Layout::with_offset(layout.position() - Point::ORIGIN, fake);
        let inner = content.as_widget_mut().overlay(tree, wide, renderer, viewport, translation)?;
        Some(overlay::Element::new(Box::new(Shifted { inner })))
    }
}

impl<'a, Message: 'a> From<WideMenu<'a, Message>> for Element<'a, Message> {
    fn from(widget: WideMenu<'a, Message>) -> Self {
        Element::new(widget)
    }
}

/// Overlay, das am rechten Fensterrand nach links ausweicht statt
/// abgeschnitten zu werden.
struct Shifted<'b, Message> {
    inner: overlay::Element<'b, Message, Theme, Renderer>,
}

impl<Message> overlay::Overlay<Message, Theme, Renderer> for Shifted<'_, Message> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        // Das Menü begrenzt seine Breite auf den Platz bis zum rechten Rand.
        // Mit verbreiterten Grenzen behält es seine Breite und wird danach
        // selbst in das Fenster geschoben.
        let roomy = Size::new(bounds.width + MAX_WIDTH, bounds.height);
        let node = self.inner.as_overlay_mut().layout(renderer, roomy);
        let b = node.bounds();
        let overflow = (b.x + b.width - bounds.width).max(0.0).min(b.x.max(0.0));
        node.translate(Vector::new(-overflow, 0.0))
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.inner.as_overlay().draw(renderer, theme, style, layout, cursor);
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.inner.as_overlay_mut().operate(layout, renderer, operation);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        self.inner.as_overlay_mut().update(event, layout, cursor, renderer, clipboard, shell);
    }

    fn mouse_interaction(&self, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer) -> mouse::Interaction {
        self.inner.as_overlay().mouse_interaction(layout, cursor, renderer)
    }

    fn overlay<'c>(
        &'c mut self,
        layout: Layout<'c>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'c, Message, Theme, Renderer>> {
        self.inner.as_overlay_mut().overlay(layout, renderer)
    }

    fn index(&self) -> f32 {
        self.inner.as_overlay().index()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn width_grows_with_the_longest_name_up_to_the_cap() {
        let short = width_for(10, 11.0, 6.0);
        let long = width_for(40, 11.0, 6.0);
        assert!(long > short);
        assert!(long >= 40.0 * 11.0 * 0.5, "40 Zeichen sollen Platz haben: {long}");
        assert_eq!(width_for(500, 11.0, 6.0), MAX_WIDTH);
    }
}
