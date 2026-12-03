
use iced::widget::{button, column, container, mouse_area, row, text, text_input};
use iced::{Background, Border, Color, Element, Length, Padding, Theme};
use crate::components::device_select::{self, DeviceOption};

#[derive(Debug, Clone)]
pub enum StripHeaderMessage {
    DeviceChanged(String),
    /// „×“ im Kopf: erster Klick fragt nach, zweiter entfernt den Kanal.
    RemoveClicked,
    /// Doppelklick auf den Namen: Umbenennen beginnen.
    RenameStart,
    /// Eingabe im Namensfeld.
    RenameInput(String),
    /// Enter im Namensfeld: übernehmen.
    RenameSubmit,
}

/// Id des Namensfelds; es gibt immer höchstens eines (fokussieren/markieren).
pub const RENAME_INPUT_ID: &str = "strip-rename";

/// Wie der Name im Kopf angezeigt wird.
#[derive(Debug, Clone, Copy)]
pub enum NameEdit<'a> {
    /// Nur Anzeige (Busse, Hardware-Kanäle).
    Fixed,
    /// Anzeige; Doppelklick beginnt das Umbenennen (virtuelle Kanäle).
    Renamable,
    /// Textfeld mit dem aktuellen Eingabetext.
    Editing(&'a str),
}

/// Farben wie in den übrigen Komponenten (tokens.css).
mod palette {
    use iced::Color;
    pub const BG_3: Color = Color::from_rgb(36.0 / 255.0, 39.0 / 255.0, 44.0 / 255.0);
    pub const BG_4: Color = Color::from_rgb(48.0 / 255.0, 52.0 / 255.0, 58.0 / 255.0);
    pub const TEXT_3: Color = Color::from_rgb(0x6B as f32 / 255.0, 0x70 as f32 / 255.0, 0x78 as f32 / 255.0);
    pub const MUTE: Color = Color::from_rgb(240.0 / 255.0, 112.0 / 255.0, 112.0 / 255.0);
}

/// Rendert den gemeinsamen Header für Input-Strips und Bus-Strips.
///
/// `bus_badge` ist bei Input-Strips `None` und bei Bus-Strips
/// beispielsweise die Bus-ID. `remove`: `None` = kein Entfernen-Knopf,
/// `Some(armed)` = Knopf zeigen; `armed` heißt, der nächste Klick entfernt.
pub fn view<'a>(
    label: &'a str,
    bus_badge: Option<&'a str>,
    device_value: Option<&'a str>,
    device_display: String,
    device_options: Vec<DeviceOption>,
    device_disabled: bool,
    remove: Option<bool>,
    name_edit: NameEdit<'a>,
) -> Element<'a, StripHeaderMessage> {
    let mut name_row = row![];

    if let Some(bus_id) = bus_badge {
        // Gleiche Größe wie der Kanalname (12), Farbe bleibt blau; rechts etwas
        // Luft, damit Kürzel und Name nicht ineinanderlaufen („A1 Speakers“).
        name_row = name_row.push(
            container(text(bus_id).size(12).color(iced::Color::from_rgb(0.44, 0.72, 1.0)))
                .padding(Padding { right: 4.0, ..Padding::ZERO }),
        );
    }

    let name: Element<'a, StripHeaderMessage> = match name_edit {
        NameEdit::Editing(value) => text_input("Name", value)
            .id(RENAME_INPUT_ID)
            .size(12)
            .padding(Padding::from([0, 2]))
            .on_input(StripHeaderMessage::RenameInput)
            .on_submit(StripHeaderMessage::RenameSubmit)
            .style(rename_input_style)
            .width(Length::Fill)
            .into(),
        _ => {
            let shown = container(
                text(label)
                    .size(12)
                    // Kein Umbruch: der Kopf bleibt einzeilig, auch wenn „entfernen?“
                    // Platz braucht; der Name wird dann abgeschnitten (clip).
                    .wrapping(iced::widget::text::Wrapping::None)
                    .color(iced::Color::from_rgb(
                        0.90, 0.91, 0.93,
                    )),
            )
            .width(Length::Fill)
            .clip(true);
            if matches!(name_edit, NameEdit::Renamable) {
                mouse_area(shown)
                    .on_double_click(StripHeaderMessage::RenameStart)
                    .interaction(iced::mouse::Interaction::Text)
                    .into()
            } else {
                shown.into()
            }
        }
    };
    name_row = name_row.push(name);

    if let Some(armed) = remove {
        let (label, color) = if armed { ("entfernen?", palette::MUTE) } else { ("×", palette::TEXT_3) };
        name_row = name_row.push(
            button(text(label).size(if armed { 9 } else { 12 }).color(color))
                .padding(Padding::from([0, 3]))
                .style(move |_t: &Theme, status| remove_button_style(armed, status))
                .on_press(StripHeaderMessage::RemoveClicked),
        );
    }

    let device = device_select::view(
        device_value,
        device_display,
        device_options,
        device_disabled,
        StripHeaderMessage::DeviceChanged,
    );

    container(
        column![
            name_row,
            device,
        ]
        .spacing(5)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(Padding::ZERO)
    .style(|_theme: &Theme| container::Style::default())
    .into()
}

fn remove_button_style(armed: bool, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered);
    button::Style {
        background: match (armed, hovered) {
            (true, _) => Some(Background::Color(palette::BG_4)),
            (false, true) => Some(Background::Color(palette::BG_3)),
            (false, false) => None,
        },
        border: Border {
            color: if armed { palette::MUTE } else { Color::TRANSPARENT },
            width: 1.0,
            radius: 3.0.into(),
        },
        ..button::Style::default()
    }
}

fn rename_input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let focused = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: Background::Color(palette::BG_4),
        border: Border {
            color: if focused { crate::theme::ACCENT } else { palette::BG_3 },
            width: 1.0,
            radius: 3.0.into(),
        },
        icon: palette::TEXT_3,
        placeholder: palette::TEXT_3,
        value: Color::from_rgb(0.90, 0.91, 0.93),
        selection: Color { a: 0.35, ..crate::theme::ACCENT },
    }
}

