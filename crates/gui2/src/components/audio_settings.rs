
use iced::widget::{
    button, checkbox, column, container, pick_list, row, scrollable, text,
};
use iced::{Element, Length};

/// Live-Umgebung der Einstellungsseite. Phase-1-Werte kommen aus der App;
/// später wird dieses Modell aus dem Engine-Zustand befüllt.
#[derive(Debug, Clone, Default)]
pub struct AudioEnv {
    pub sample_rate: Option<u32>,
    pub quantum: Option<u32>,
    pub allowed_rates: Vec<u32>,
    pub default_rate: Option<u32>,
    pub force_rate: u32,
    pub force_quantum: u32,
    pub apply_on_startup: bool,
    pub settings_available: bool,
    pub output_settings: Vec<OutputSetting>,
    pub device_count: usize,
}

#[derive(Debug, Clone)]
pub struct OutputSetting {
    pub node_name: String,
    pub rate: u32,
    pub format: String,
}

#[derive(Debug, Clone)]
pub enum Message {
    Close,
    Edit,

    SetRate(u32),
    SetQuantum(u32),
    SetApplyOnStartup(bool),

    Apply,
    FollowPipeWire,

    RefreshServices,
    RestartServices,

    SetOutputRate {
        node_name: String,
        rate: u32,
    },
    SetOutputFormat {
        node_name: String,
        format: String,
    },
    ApplyOutput(String),
}

#[derive(Debug, Default)]
pub struct AudioSettings {
    pub rate: u32,
    pub quantum: u32,
    pub apply_on_startup: bool,

    pub editing: bool,
    pub busy: bool,

    pub saving_output: Option<String>,
    pub output_drafts:
        std::collections::HashMap<String, OutputDraft>,
    pub output_messages:
        std::collections::HashMap<String, String>,

    pub error: Option<String>,
    pub status: Option<String>,

    pub services: Option<AudioServicesStatus>,
    pub services_busy: bool,
    pub services_error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct OutputDraft {
    pub rate: u32,
    pub format: String,
}

#[derive(Debug, Clone)]
pub struct AudioServicesStatus {
    pub pipewire: String,
    pub wireplumber: String,
}

impl AudioSettings {
    pub fn sync_from_state(&mut self, env: &AudioEnv) {
        if !self.editing && !self.busy {
            self.rate = env.force_rate;
            self.quantum = env.force_quantum;
            self.apply_on_startup = env.apply_on_startup;
        }

        for output in &env.output_settings {
            self.output_drafts
                .entry(output.node_name.clone())
                .or_insert_with(|| OutputDraft {
                    rate: output.rate,
                    format: output.format.clone(),
                });
        }
    }

    pub fn view<'a>(
        &'a self,
        env: &'a AudioEnv,
    ) -> Element<'a, Message> {
        let audio = env;

        let duration = match (audio.sample_rate, audio.quantum) {
            (Some(rate), Some(quantum)) if rate > 0 => {
                format!("{:.2} ms", 1000.0 * quantum as f64 / rate as f64)
            }
            _ => "—".to_string(),
        };

        let header = row![
            text("Audio settings").size(18),
            iced::widget::Space::new()
                .width(Length::Fill),
            button("×").on_press(Message::Close),
        ]
        .spacing(12);

        let readouts = column![
            text(format!(
                "Processing rate: {}",
                audio.sample_rate
                    .map(|v| format!("{} kHz", v as f64 / 1000.0))
                    .unwrap_or_else(|| "Waiting for audio".into())
            )),
            text(format!(
                "Buffer size: {}",
                audio.quantum
                    .map(|v| format!("{v} frames"))
                    .unwrap_or_else(|| "—".into())
            )),
            text(format!("Buffer duration: {duration}")),
        ]
        .spacing(8);

        let services = column![
            text("Audio services").size(15),
            text(format!(
                "PipeWire: {}",
                self.services.as_ref()
                    .map(|s| s.pipewire.as_str())
                    .unwrap_or("Checking…")
            )),
            text(format!(
                "WirePlumber: {}",
                self.services.as_ref()
                    .map(|s| s.wireplumber.as_str())
                    .unwrap_or("Checking…")
            )),
            button(if self.services_busy {
                "Restarting…"
            } else {
                "Restart audio services"
            })
            .on_press_maybe(
                (!self.services_busy)
                    .then_some(Message::RestartServices)
            ),
        ]
        .spacing(8);

        let advanced = column![
            text("Advanced · PipeWire session overrides")
                .size(15),

            text("Sample rate"),

            pick_list(
                {
                    let mut rates = audio.allowed_rates.clone();
                    rates.extend([0, audio.default_rate.unwrap_or(0), audio.force_rate]);
                    rates.sort_unstable();
                    rates.dedup();
                    rates
                },
                Some(self.rate),
                Message::SetRate,
            ),

            text("Buffer size"),

            pick_list(
                {
                    let mut values =
                        vec![0, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192];

                    if audio.force_quantum > 0 {
                        values.push(audio.force_quantum);
                    }

                    values.sort_unstable();
                    values.dedup();
                    values
                },
                Some(self.quantum),
                Message::SetQuantum,
            ),

            checkbox(self.apply_on_startup)
                .label("Apply these overrides when LinuxMeeter starts")
                .on_toggle(Message::SetApplyOnStartup),

            row![
                button("Follow PipeWire")
                    .on_press(Message::FollowPipeWire),

                button(if self.busy { "Applying…" } else { "Apply" })
                    .on_press_maybe(
                        (!self.busy && audio.settings_available)
                            .then_some(Message::Apply)
                    ),
            ]
            .spacing(8),
        ]
        .spacing(10);

        let content = column![
            header,
            readouts,
            services,
            text("Device formats").size(15),
            text(format!(
                "{} physical devices detected",
                env.device_count
            )),
            text("Per-output quality").size(15),
            text(format!(
                "{} outputs available",
                audio.output_settings.len()
            )),
            advanced,
            self.error.as_deref().map(text).unwrap_or_else(|| text("")),
            self.status.as_deref().map(text).unwrap_or_else(|| text("")),
        ]
        .spacing(18)
        .padding(20)
        .width(Length::Fill);

        container(scrollable(content))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}
