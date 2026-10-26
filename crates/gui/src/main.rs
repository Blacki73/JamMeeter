use iced::widget::{button, column, row, slider, text};
use iced::{Element, Length, Task};

use std::sync::{Arc, Mutex};

mod engine_helper;
mod state;
pub mod theme;
pub mod widgets;

use crate::engine_helper::start_engine;
use crate::state::{get_state, set_state, GlobalState};
use lm_protocol::{EngineCommand, Target};

#[derive(Debug, Clone)]
struct StripState {
    name: String,
    gain_db: f32,
    muted: bool,
    rms_left: f32,
    rms_right: f32,
}

fn main() -> iced::Result {
    let (cmd_tx, event_rx) = start_engine();

    set_state(GlobalState {
        cmd_tx,
        event_rx: Arc::new(Mutex::new(event_rx)),
    });

    iced::application(GuiApp::default, GuiApp::update, GuiApp::view)
        .title("LinuxMeeter GUI")
        .run()
}

struct GuiApp {
    strips: Vec<StripState>,
}

impl Default for GuiApp {
    fn default() -> Self {
        Self {
            strips: vec![
                StripState {
                    name: "Input 1".into(),
                    gain_db: 0.8,
                    muted: false,
                    rms_left: 0.2,
                    rms_right: 0.3,
                },
                StripState {
                    name: "Input 2".into(),
                    gain_db: 0.6,
                    muted: true,
                    rms_left: 0.1,
                    rms_right: 0.4,
                },
            ],
        }
    }
}

#[derive(Debug, Clone)]
enum Message {
    GainChanged(usize, f32),
    MuteToggled(usize),
    EngineEvent(lm_protocol::EngineEvent),
}

impl GuiApp {
    fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::GainChanged(idx, db) => {
                if let Some(strip) = self.strips.get_mut(idx) {
                    strip.gain_db = db;
                }

                if let Some(state) = get_state().lock().unwrap().as_ref() {
                    let _ = state.cmd_tx.send(EngineCommand::SetGain {
                        target: Target::Strip { strip: idx as u32 },
                        db,
                    });
                }
            }

            Message::MuteToggled(idx) => {
                if let Some(strip) = self.strips.get_mut(idx) {
                    strip.muted = !strip.muted;
                }
            }

            Message::EngineEvent(_event) => {}
        }

        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let mut content = column![].spacing(12).padding(16);

        for (idx, strip) in self.strips.iter().enumerate() {
            // Convert dB (-72..12) to the normalized slider range (0..1).
            let gain_norm = ((strip.gain_db + 72.0) / 84.0).clamp(0.0, 1.0);

            let gain_slider = slider(0.0..=1.0, gain_norm, move |value| {
                let db = value * 84.0 - 72.0;
                Message::GainChanged(idx, db)
            })
            .step(0.01)
            .width(Length::Fill);

            let meter = widgets::meter::Meter::new([strip.rms_left, strip.rms_right]).view();

            let strip_row = row![
                text(&strip.name).width(Length::Fixed(100.0)),
                gain_slider,
                button(if strip.muted { "Unmute" } else { "Mute" })
                    .on_press(Message::MuteToggled(idx)),
                meter,
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center);

            content = content.push(strip_row);
        }

        content.into()
    }
}
