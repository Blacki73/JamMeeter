//! Unsichtbarer Resize-Rahmen (BUG-008).
//!
//! Das Fenster läuft ohne Systemdekoration (`decorations: false`, eigene
//! Titelleiste), daher gibt es keinen Rand, an dem der Compositor das Fenster
//! ziehen ließe. Dieser Rahmen legt schmale Zonen an Kanten und Ecken über den
//! Inhalt; ein Druck dort startet `window::drag_resize` in die passende Richtung.
//! In der Mitte liegt nur `Space` ohne Mausinteraktion, sodass `stack` alle
//! anderen Klicks an den Inhalt darunter weiterreicht.

use iced::mouse::Interaction;
use iced::widget::{column, mouse_area, row, stack, Space};
use iced::window::Direction;
use iced::{Element, Length};

/// Dicke der Kanten-Zonen in logischen Pixeln. Inhalte, die am Fensterrand
/// bedienbar sein müssen (z. B. die Scrollleiste des Racks), halten diesen
/// Abstand ein, sonst fängt die Zone den Klick ab.
pub const EDGE: f32 = 5.0;
/// Länge der Eck-Zonen entlang der oberen/unteren Kante.
const CORNER: f32 = 14.0;

/// Legt den Resize-Rahmen über `content`. `on_resize` erzeugt aus der
/// Richtung die Nachricht, die die App in `window::drag_resize` umsetzt.
pub fn view<'a, Message: Clone + 'a>(
    content: Element<'a, Message>,
    on_resize: impl Fn(Direction) -> Message,
) -> Element<'a, Message> {
    let zone = |direction: Direction, width: Length, height: Length| -> Element<'a, Message> {
        mouse_area(Space::new().width(width).height(height))
            .on_press(on_resize(direction))
            .interaction(interaction(direction))
            .into()
    };

    let top = row![
        zone(Direction::NorthWest, Length::Fixed(CORNER), Length::Fixed(EDGE)),
        zone(Direction::North, Length::Fill, Length::Fixed(EDGE)),
        zone(Direction::NorthEast, Length::Fixed(CORNER), Length::Fixed(EDGE)),
    ];

    let middle = row![
        zone(Direction::West, Length::Fixed(EDGE), Length::Fill),
        Space::new().width(Length::Fill).height(Length::Fill),
        zone(Direction::East, Length::Fixed(EDGE), Length::Fill),
    ]
    .height(Length::Fill);

    let bottom = row![
        zone(Direction::SouthWest, Length::Fixed(CORNER), Length::Fixed(EDGE)),
        zone(Direction::South, Length::Fill, Length::Fixed(EDGE)),
        zone(Direction::SouthEast, Length::Fixed(CORNER), Length::Fixed(EDGE)),
    ];

    let frame = column![top, middle, bottom]
        .width(Length::Fill)
        .height(Length::Fill);

    stack![content, frame]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Mauszeiger passend zur Zugrichtung.
fn interaction(direction: Direction) -> Interaction {
    match direction {
        Direction::North | Direction::South => Interaction::ResizingVertically,
        Direction::East | Direction::West => Interaction::ResizingHorizontally,
        // „Diagonal down“ = von oben links nach unten rechts.
        Direction::NorthWest | Direction::SouthEast => Interaction::ResizingDiagonallyDown,
        Direction::NorthEast | Direction::SouthWest => Interaction::ResizingDiagonallyUp,
    }
}
