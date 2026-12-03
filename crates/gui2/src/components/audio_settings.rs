//! Audio-Settings-Dialog (BUG-006): Overlay wie EQ-/DYN-Panel, geöffnet über
//! das Zahnrad in der Top-Bar. Zeigt die wirksame Sample-Rate/Puffergröße von
//! PipeWire, den Status der Audio-Dienste und erlaubt Session-Overrides
//! (`clock.force-rate`, `clock.force-quantum`). Die Daten liefert
//! `services::audio_settings`; die Prozessaufrufe startet `App` als Task.

use std::fmt;

use iced::widget::{button, checkbox, column, container, pick_list, row, text, Space};
use iced::{Alignment, Border, Element, Length, Padding, Theme};

/// Live-Umgebung der Einstellungsseite, gelesen aus dem PipeWire-Metadatum `settings`.
#[derive(Debug, Clone, Default)]
pub struct AudioEnv {
    /// Wirksame Rate: Override, sonst `clock.rate`.
    pub sample_rate: Option<u32>,
    /// Wirksame Puffergröße: Override, sonst `clock.quantum`.
    pub quantum: Option<u32>,
    pub allowed_rates: Vec<u32>,
    pub default_rate: Option<u32>,
    /// 0 = kein Override.
    pub force_rate: u32,
    /// 0 = kein Override.
    pub force_quantum: u32,
    pub apply_on_startup: bool,
    /// true, sobald das Metadatum gelesen werden konnte.
    pub settings_available: bool,
}

#[derive(Debug, Clone)]
pub struct AudioServicesStatus {
    pub pipewire: String,
    pub wireplumber: String,
}

/// Eintrag in den Auswahllisten; 0 bedeutet „PipeWire folgen“.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub value: u32,
    unit: Unit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    Hz,
    Frames,
}

impl Choice {
    fn rate(value: u32) -> Self {
        Self { value, unit: Unit::Hz }
    }

    fn quantum(value: u32) -> Self {
        Self { value, unit: Unit::Frames }
    }
}

impl fmt::Display for Choice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.value, self.unit) {
            (0, _) => write!(f, "Follow PipeWire"),
            (v, Unit::Hz) => write!(f, "{v} Hz"),
            (v, Unit::Frames) => write!(f, "{v} frames"),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Close,
    SetRate(Choice),
    SetQuantum(Choice),
    SetApplyOnStartup(bool),
    Apply,
    FollowPipeWire,
    Refresh,
}

/// Zustand des Dialogs (Entwurf der Overrides + Rückmeldungen).
#[derive(Debug, Default)]
pub struct AudioSettings {
    pub env: Option<AudioEnv>,
    pub services: Option<AudioServicesStatus>,

    pub rate: u32,
    pub quantum: u32,
    pub apply_on_startup: bool,

    /// Nutzer hat den Entwurf geändert: nicht mehr aus der Umgebung überschreiben.
    pub editing: bool,
    pub busy: bool,

    pub error: Option<String>,
    pub status: Option<String>,
}

impl AudioSettings {
    /// Neu gelesene Umgebung übernehmen; der Entwurf folgt ihr, solange
    /// der Nutzer nichts geändert hat.
    pub fn sync_from_state(&mut self, env: AudioEnv) {
        if !self.editing && !self.busy {
            self.rate = env.force_rate;
            self.quantum = env.force_quantum;
            self.apply_on_startup = env.apply_on_startup;
        }
        self.env = Some(env);
    }

    pub fn view(&self, device_count: usize) -> Element<'_, Message> {
        let env = self.env.clone().unwrap_or_default();

        let duration = match (env.sample_rate, env.quantum) {
            (Some(rate), Some(quantum)) if rate > 0 => {
                format!("{:.2} ms", 1000.0 * quantum as f64 / rate as f64)
            }
            _ => "—".to_string(),
        };

        let header = row![
            text("AUDIO SETTINGS").size(12),
            Space::new().width(Length::Fill),
            button(text("REFRESH").size(10))
                .padding(Padding::from([4, 10]))
                .style(panel_button(false))
                .on_press(Message::Refresh),
            button(text("X").size(11))
                .padding(Padding::from([4, 8]))
                .style(panel_button(false))
                .on_press(Message::Close),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let readouts = column![
            text(format!(
                "Processing rate: {}",
                env.sample_rate
                    .map(|v| format!("{} kHz", v as f64 / 1000.0))
                    .unwrap_or_else(|| "—".into())
            ))
            .size(12),
            text(format!(
                "Buffer size: {}",
                env.quantum
                    .map(|v| format!("{v} frames"))
                    .unwrap_or_else(|| "—".into())
            ))
            .size(12),
            text(format!("Buffer duration: {duration}")).size(12),
            text(format!("{device_count} physical devices detected")).size(12),
        ]
        .spacing(4);

        let services = column![
            section("AUDIO SERVICES"),
            text(format!(
                "PipeWire: {}",
                self.services.as_ref().map(|s| s.pipewire.as_str()).unwrap_or("checking…")
            ))
            .size(12),
            text(format!(
                "WirePlumber: {}",
                self.services.as_ref().map(|s| s.wireplumber.as_str()).unwrap_or("checking…")
            ))
            .size(12),
        ]
        .spacing(4);

        let rates: Vec<Choice> = {
            let mut rates = env.allowed_rates.clone();
            rates.extend([0, env.default_rate.unwrap_or(0), env.force_rate, self.rate]);
            rates.sort_unstable();
            rates.dedup();
            rates.into_iter().map(Choice::rate).collect()
        };

        let quanta: Vec<Choice> = {
            let mut values = vec![0, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192];
            values.extend([env.force_quantum, self.quantum]);
            values.sort_unstable();
            values.dedup();
            values.into_iter().map(Choice::quantum).collect()
        };

        let can_apply = !self.busy && env.settings_available;

        let advanced = column![
            section("PIPEWIRE SESSION OVERRIDES"),
            row![
                text("Sample rate").size(12).width(Length::Fixed(110.0)),
                pick_list(rates, Some(Choice::rate(self.rate)), Message::SetRate)
                    .text_size(12)
                    .width(Length::Fill),
            ]
            .align_y(Alignment::Center),
            row![
                text("Buffer size").size(12).width(Length::Fixed(110.0)),
                pick_list(quanta, Some(Choice::quantum(self.quantum)), Message::SetQuantum)
                    .text_size(12)
                    .width(Length::Fill),
            ]
            .align_y(Alignment::Center),
            checkbox(self.apply_on_startup)
                .label("Apply these overrides when LinuxMeeter starts")
                .text_size(12)
                .on_toggle(Message::SetApplyOnStartup),
            row![
                Space::new().width(Length::Fill),
                button(text("FOLLOW PIPEWIRE").size(10))
                    .padding(Padding::from([4, 10]))
                    .style(panel_button(false))
                    .on_press_maybe(can_apply.then_some(Message::FollowPipeWire)),
                button(text(if self.busy { "APPLYING…" } else { "APPLY" }).size(10))
                    .padding(Padding::from([4, 10]))
                    .style(panel_button(true))
                    .on_press_maybe(can_apply.then_some(Message::Apply)),
            ]
            .spacing(6),
        ]
        .spacing(8);

        let mut content = column![header, readouts, services, advanced]
            .spacing(14)
            .padding(12)
            .width(Length::Fixed(420.0));

        if let Some(error) = &self.error {
            content = content.push(text(error.clone()).size(11).color(palette::ERROR));
        }
        if let Some(status) = &self.status {
            content = content.push(text(status.clone()).size(11).color(palette::TEXT_2));
        }

        container(content).style(panel_style).into()
    }
}

fn section(label: &str) -> Element<'_, Message> {
    text(label).size(10).color(palette::TEXT_3).into()
}

/// Panel-Farben wie im EQ-/DYN-Panel (tokens.css).
mod palette {
    use iced::Color;

    pub const BG_2: Color = Color { r: 0x17 as f32 / 255.0, g: 0x18 as f32 / 255.0, b: 0x1D as f32 / 255.0, a: 1.0 };
    pub const BG_3: Color = Color { r: 0x1E as f32 / 255.0, g: 0x20 as f32 / 255.0, b: 0x26 as f32 / 255.0, a: 1.0 };
    pub const BG_4: Color = Color { r: 0x26 as f32 / 255.0, g: 0x29 as f32 / 255.0, b: 0x32 as f32 / 255.0, a: 1.0 };
    pub const BORDER_1: Color = Color { r: 0x34 as f32 / 255.0, g: 0x37 as f32 / 255.0, b: 0x3F as f32 / 255.0, a: 1.0 };
    pub const TEXT_1: Color = Color { r: 0xE8 as f32 / 255.0, g: 0xEA as f32 / 255.0, b: 0xED as f32 / 255.0, a: 1.0 };
    pub const TEXT_2: Color = Color { r: 0x9B as f32 / 255.0, g: 0xA1 as f32 / 255.0, b: 0xAB as f32 / 255.0, a: 1.0 };
    pub const TEXT_3: Color = Color { r: 0x5C as f32 / 255.0, g: 0x61 as f32 / 255.0, b: 0x6B as f32 / 255.0, a: 1.0 };
    pub const ACCENT: Color = Color { r: 0xFF as f32 / 255.0, g: 0xB0 as f32 / 255.0, b: 0x20 as f32 / 255.0, a: 1.0 };
    pub const ERROR: Color = Color { r: 0xFF as f32 / 255.0, g: 0x5C as f32 / 255.0, b: 0x5C as f32 / 255.0, a: 1.0 };
}

fn panel_style(_t: &Theme) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(palette::BG_2)),
        border: Border { color: palette::BORDER_1, width: 1.0, radius: 6.0.into() },
        text_color: Some(palette::TEXT_1),
        ..container::Style::default()
    }
}

fn panel_button(accent: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let hovered = matches!(status, button::Status::Hovered);
        let disabled = matches!(status, button::Status::Disabled);
        button::Style {
            background: Some(iced::Background::Color(if hovered { palette::BG_4 } else { palette::BG_3 })),
            text_color: if disabled {
                palette::TEXT_3
            } else if accent {
                palette::ACCENT
            } else {
                palette::TEXT_2
            },
            border: Border {
                color: if accent && !disabled { palette::ACCENT } else { palette::BORDER_1 },
                width: 1.0,
                radius: 2.0.into(),
            },
            ..button::Style::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_labels() {
        assert_eq!(Choice::rate(0).to_string(), "Follow PipeWire");
        assert_eq!(Choice::rate(48000).to_string(), "48000 Hz");
        assert_eq!(Choice::quantum(256).to_string(), "256 frames");
    }

    #[test]
    fn sync_keeps_user_draft_while_editing() {
        let mut s = AudioSettings::default();
        s.sync_from_state(AudioEnv { force_rate: 44100, ..AudioEnv::default() });
        assert_eq!(s.rate, 44100);

        s.editing = true;
        s.rate = 96000;
        s.sync_from_state(AudioEnv { force_rate: 48000, ..AudioEnv::default() });
        assert_eq!(s.rate, 96000, "Entwurf darf beim Neuladen nicht überschrieben werden");
        assert_eq!(s.env.as_ref().unwrap().force_rate, 48000);
    }
}
