
use crate::theme::t;
use std::fmt;

use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, mouse_area, pick_list, row, stack, text_input, tooltip};
use iced::{Background, Border, Color, Element, Length, Padding, Theme};
use lm_protocol::ChannelLayout;

use crate::components::device_select::{self, DeviceOption};
use crate::state::mixer::Format;
use crate::theme::text;
use lm_i18n::tr;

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
    /// Formatknopf: neues Kanalformat; `None` = Auto (wie das Gerät).
    FormatChanged(Option<ChannelLayout>),
}

/// Breite des Formatknopfs rechts neben der Geräteauswahl (ohne Pfeil, damit
/// die Geräteauswahl Platz behält; „A 5.1S“ passt gerade).
const FORMAT_WIDTH: f32 = 36.0;

/// Eintrag der Formatliste: Auto oder ein festes Format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatOption(pub Option<ChannelLayout>);

impl fmt::Display for FormatOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            None => f.write_str("Auto"),
            Some(l) => f.write_str(short_label(l)),
        }
    }
}

/// Kurzname eines Formats für den schmalen Knopf („5.1 (Side)“ → „5.1S“).
pub fn short_label(layout: ChannelLayout) -> &'static str {
    match layout {
        ChannelLayout::S5_1Side => "5.1S",
        l => l.label(),
    }
}

/// Text auf dem Formatknopf: „5.1“, bei Auto „A 5.1“.
pub fn format_text(format: &Format) -> String {
    if format.auto {
        format!("A {}", short_label(format.layout))
    } else {
        short_label(format.layout).to_owned()
    }
}

/// Schriftgröße auf dem Formatknopf: „A Mono“/„A Stereo“ sind für 10 px zu
/// breit (FORMAT_WIDTH), sie stehen in 8 px; alles andere in 10 px.
pub fn format_text_size(format: &Format) -> f32 {
    if format.auto && format.layout.channels() <= 2 { 8.0 } else { 10.0 }
}

/// Festes Format, das nicht zum Gerät passt (Ports bleiben teils unverbunden).
pub fn format_mismatch(format: &Format) -> bool {
    !format.auto && format.device.is_some_and(|d| d != format.layout)
}

/// Tooltip des Formatknopfs.
pub fn format_hint(format: &Format) -> String {
    let mut tip = if format.auto {
        tr!("Channel format: {format} (Auto, as the device)", format = format.layout.label())
    } else {
        tr!("Channel format: {format}", format = format.layout.label())
    };
    if format_mismatch(format) {
        if let Some(device) = format.device {
            tip.push('\n');
            tip.push_str(&tr!(
                "The device has {device}: channels without a counterpart\nstay unconnected. Auto adapts.",
                device = device.label()
            ));
        }
    }
    tip.push('\n');
    tip.push_str(tr!("Click: choose format"));
    tip
}

/// Id des Namensfelds; es gibt immer höchstens eines (fokussieren/markieren).
pub const RENAME_INPUT_ID: &str = "strip-rename";

/// Wie der Name im Kopf angezeigt wird.
#[derive(Debug, Clone, Copy)]
pub enum NameEdit<'a> {
    /// Anzeige; Doppelklick beginnt das Umbenennen (alle Kanäle und Busse).
    Renamable,
    /// Textfeld mit dem aktuellen Eingabetext.
    Editing(&'a str),
}


/// Rendert den gemeinsamen Header für Input-Strips und Bus-Strips.
///
/// `bus_badge` ist bei Input-Strips `None` und bei Bus-Strips
/// beispielsweise die Bus-ID. `remove`: `None` = kein Entfernen-Knopf,
/// `Some(armed)` = Knopf zeigen; `armed` heißt, der nächste Klick entfernt.
/// `format`: Formatknopf rechts neben der Geräteauswahl.
#[allow(clippy::too_many_arguments)]
pub fn view<'a>(
    label: &'a str,
    bus_badge: Option<&'a str>,
    device_value: Option<&'a str>,
    device_display: String,
    device_options: Vec<DeviceOption>,
    device_disabled: bool,
    remove: Option<bool>,
    name_edit: NameEdit<'a>,
    format: Option<&Format>,
    device_row: bool,
) -> Element<'a, StripHeaderMessage> {
    let mut name_row = row![];
    // Ellbogen-Theme: Die Namenszeile liegt im farbigen oberen Balken.
    let on_bar = crate::components::elbow::on();
    let bar_text = |normal: iced::Color| if on_bar { t().text_on_color } else { normal };

    if let Some(bus_id) = bus_badge {
        // Gleiche Größe wie der Kanalname (12), Farbe bleibt blau; rechts etwas
        // Luft, damit Kürzel und Name nicht ineinanderlaufen („A1 Speakers“).
        name_row = name_row.push(
            container(text(bus_id).size(12).color(bar_text(t().control)))
                .padding(Padding { right: 4.0, ..Padding::ZERO }),
        );
    }

    let name: Element<'a, StripHeaderMessage> = match name_edit {
        NameEdit::Editing(value) => text_input("Name", value).font(crate::theme::font_or_default())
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
                    .color(bar_text(t().text_1)),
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
        let (label, color) = if armed { (tr!("remove?"), t().alert) } else { ("×", t().text_dim) };
        let color = bar_text(color);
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

    let device: Element<'a, StripHeaderMessage> = match format {
        Some(format) => row![container(device).width(Length::Fill), format_select(format)]
            .spacing(4)
            .align_y(iced::Alignment::Center)
            .into(),
        None => device,
    };

    // Ultrakompakt (BUG-033): nur der Name.
    let mut rows = column![name_row].spacing(5).width(Length::Fill);
    if device_row {
        rows = rows.push(device);
    }
    container(rows)
    .width(Length::Fill)
    .padding(Padding::ZERO)
    .style(|_theme: &Theme| container::Style::default())
    .into()
}

/// Formatknopf: Dropdown ohne eigenen Text (iced bricht den gewählten
/// Eintrag sonst um, wie bei der Geräteauswahl); der Kurzname liegt darüber.
fn format_select<'a>(format: &Format) -> Element<'a, StripHeaderMessage> {
    let mut options: Vec<FormatOption> = Vec::new();
    if format.can_auto {
        options.push(FormatOption(None));
    }
    // Hardware: nur Formate, die das Gerät trägt (`Format::choices`).
    options.extend(format.choices().into_iter().map(|l| FormatOption(Some(l))));
    let dropdown = pick_list(options, None::<FormatOption>, |o: FormatOption| StripHeaderMessage::FormatChanged(o.0)).font(crate::theme::font_or_default())
        .placeholder("")
        .text_size(10)
        .padding([3, 4])
        .handle(pick_list::Handle::None)
        .width(Length::Fill);
    let color = if format_mismatch(format) {
        t().alert
    } else if format.layout.channels() > 2 {
        crate::theme::t().accent
    } else {
        t().text_1
    };
    let label = container(text(format_text(format)).size(format_text_size(format)).wrapping(Wrapping::None).color(color))
        .width(Length::Fill)
        .height(Length::Fill)
        .clip(true)
        .center(Length::Fill);
    let field = stack![dropdown, label].width(Length::Fixed(FORMAT_WIDTH));
    tooltip(
        field,
        container(text(format_hint(format)).size(10).color(t().text_1))
            .padding(6)
            .style(|_t: &Theme| container::Style {
                background: Some(Background::Color(t().surface)),
                border: Border { color: t().border, width: crate::theme::s().border, radius: crate::theme::s().radius_mid.into() },
                ..container::Style::default()
            }),
        tooltip::Position::Top,
    )
    .into()
}

fn remove_button_style(armed: bool, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered);
    button::Style {
        background: match (armed, hovered) {
            (true, _) => Some(Background::Color(t().surface_hover)),
            (false, true) => Some(Background::Color(t().surface)),
            (false, false) => None,
        },
        border: Border {
            color: if armed { t().alert } else { Color::TRANSPARENT },
            width: crate::theme::s().border,
            radius: crate::theme::s().radius_mid.into(),
        },
        ..button::Style::default()
    }
}

fn rename_input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let focused = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: Background::Color(t().surface_hover),
        border: Border {
            color: if focused { crate::theme::t().accent } else { t().surface },
            width: crate::theme::s().border,
            radius: crate::theme::s().radius_mid.into(),
        },
        icon: t().text_dim,
        placeholder: t().text_dim,
        value: t().text_1,
        selection: Color { a: 0.35, ..crate::theme::t().accent },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt(layout: ChannelLayout, auto: bool) -> Format {
        Format { layout, auto, can_auto: true, device: None, supported: 0 }
    }

    #[test]
    fn mono_and_stereo_are_named_and_fit_the_button() {
        assert_eq!(format_text(&fmt(ChannelLayout::Mono, false)), "Mono");
        assert_eq!(format_text(&fmt(ChannelLayout::Stereo, true)), "A Stereo");
        assert_eq!(format_text_size(&fmt(ChannelLayout::Stereo, false)), 10.0);
        assert_eq!(format_text_size(&fmt(ChannelLayout::Stereo, true)), 8.0);
        assert_eq!(format_text_size(&fmt(ChannelLayout::Mono, true)), 8.0);
        assert_eq!(format_text_size(&fmt(ChannelLayout::S5_1Side, true)), 10.0);
    }
}
