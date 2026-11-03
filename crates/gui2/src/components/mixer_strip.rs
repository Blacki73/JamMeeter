use iced::widget::{button, column, container, row, slider, text};
use iced::{Alignment, Element, Length};

use crate::models::strip::StripState;

#[derive(Debug, Clone)]
pub enum MixerStripMessage {
    GainChanged(f32),
    ToggleMute,
    ToggleSolo,
}

pub fn view<'a>(
    strip: &'a StripState,
) -> Element<'a, MixerStripMessage> {
    let header = text(strip.label.clone()).size(12);

    let scale = column![
        text("+12").size(9),
        text("+6").size(9),
        text("0").size(9),
        text("-12").size(9),
        text("-30").size(9),
        text("-60").size(9),
    ]
    .spacing(12);

    let fader = slider(
        -72.0..=12.0,
        strip.gain_db,
        MixerStripMessage::GainChanged,
    )
    .step(0.1)
    .height(200.0);

    let readout = text(format!("{:+.1} dB", strip.gain_db))
        .size(11);

    let mute = button(
        text(if strip.mute { "MUTE ON" } else { "MUTE" })
    )
    .on_press(MixerStripMessage::ToggleMute);

    let solo = button(
        text(if strip.solo { "SOLO ON" } else { "SOLO" })
    )
    .on_press(MixerStripMessage::ToggleSolo);

    let controls = row![mute, solo]
        .spacing(4)
        .align_y(Alignment::Center);

    container(
        column![
            header,
            row![scale, fader]
                .spacing(8)
                .height(Length::Fill)
                .align_y(Alignment::Center),
            readout,
            controls,
        ]
        .spacing(10)
        .align_x(Alignment::Center)
        .height(Length::Fill)
    )
    .width(100)
    .height(Length::Fill)
    .padding(8)
    .into()
}
