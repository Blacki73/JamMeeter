use iced::{
    executor,
    widget::{button, column, row, slider, text},
    Application, Settings, Theme,
};
use std::sync::{Arc, Mutex};
// The subscription API changed in recent iced versions. We use the `channel`
// helper to create a custom async subscription that sends messages into the
// GUI event loop.
use iced::subscription::channel as iced_channel;

// Local modules
mod engine_helper;
mod state;

use crate::engine_helper::start_engine;
use lm_protocol::{EngineCommand, Target};
// EventRecipe is no longer needed; we create the subscription directly.
use crate::state::{get_state, set_state, GlobalState};

/// Simple mixer control – currently only a volume value.
/// Einzelne Strip‑Informationen – Name, aktueller Gain und Mute‑Status.
#[derive(Debug, Clone)]
struct StripState {
    name: String,
    gain_db: f32,
    muted: bool,
}

fn main() {
    // Start the engine and store channels in global state
    let (cmd_tx, event_rx) = start_engine();
    set_state(GlobalState {
        cmd_tx,
        event_rx: Arc::new(Mutex::new(event_rx)),
    });

    GuiApp::run(Settings::default());
}

/// Application state. Holds the current slider value.
/// Das Haupt‑GUI‑Struct. Es hält die aktuelle State‑Liste aller Strips.
struct GuiApp {
    strips: Vec<StripState>,
}

impl Default for GuiApp {
    fn default() -> Self {
        // Dummy initialisierung – die echten Werte werden später aus der Engine geladen.
        Self {
            strips: vec![
                StripState {
                    name: "Input 1".into(),
                    gain_db: 0.8,
                    muted: false,
                },
                StripState {
                    name: "Input 2".into(),
                    gain_db: 0.6,
                    muted: true,
                },
            ],
        }
    }
}
#[derive(Debug, Clone)]
enum Message {
    // Slider‑Änderung für einen bestimmten Strip
    GainChanged(usize, f32), // index, neuer db-Wert
    MuteToggled(usize),      // index
    Engine {
        state: lm_protocol::AppState,
        meters: Vec<f32>,
    },

    EngineMeters(Vec<f32>),
}

impl Application for GuiApp {
    type Executor = executor::Default;
    type Message = Message;
    type Flags = ();
    type Theme = iced::Theme;

    fn new(_flags: Self::Flags) -> (Self, iced::Command<Self::Message>) {
        (GuiApp::default(), iced::Command::none())
    }

    /// Title of the window.
    fn title(&self) -> String {
        "LinuxMeeter GUI".into()
    }

    /// Handle user interactions and update state.
    fn update(&mut self, msg: Self::Message) -> iced::Command<Self::Message> {
        match msg {
            Message::GainChanged(idx, val) => {
                if let Some(strip) = self.strips.get_mut(idx) {
                    strip.gain_db = val;
                    // Sende Befehl an Engine
                    if let Some(ref s) = *get_state().lock().unwrap() {
                        let _ = s.cmd_tx.send(EngineCommand::SetGain {
                            target: Target::Strip { strip: idx as u32 },
                            db: val,
                        });
                    }
                }
            }
            Message::MuteToggled(idx) => {
                if let Some(strip) = self.strips.get_mut(idx) {
                    strip.muted ^= true;
                    // Optional: Befehl zum Mute‑Toggle an Engine senden
                }
            }
            Message::Engine { .. } => {}
            // Engine events are handled via subscription, no state change
            Message::Engine { state, meters } => {
                // Engine-Status und Messwerte verarbeiten
            }
            Message::EngineMeters(_) => {}
        }
        iced::Command::none()
    }

    /// Render the UI.
    fn view(&self) -> iced::Element<'_, Self::Message> {
        // Für jeden Strip einen Slider und Mute‑Button erzeugen
        let strip_rows: Vec<_> = self
            .strips
            .iter()
            .enumerate()
            .map(|(idx, s)| {
                row![
                    text(&s.name),
                    slider(0.0..=1.0, s.gain_db, move |v| Message::GainChanged(idx, v)).step(0.01),
                    button(if s.muted { "Unmute" } else { "Mute" })
                        .on_press(Message::MuteToggled(idx)),
                ]
            })
            .collect();

        let title: iced::Element<'_, Message> = text("LinuxMeeter – Rust GUI").into();

        let rows: Vec<iced::Element<'_, Message>> =
            strip_rows.into_iter().map(Into::into).collect();

        column(std::iter::once(title).chain(rows).collect::<Vec<_>>()).into()
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }

    /// Subscribe to engine events.
    fn subscription(&self) -> iced::Subscription<Self::Message> {
        // Grab a clone of the event receiver from global state
        let rx = get_state()
            .lock()
            .unwrap()
            .as_ref()
            .expect("Engine not initialized")
            .event_rx
            .clone();

        // Use the channel helper to spawn an async task that forwards engine
        // events into the iced event loop.
        use iced::futures::sink::SinkExt;

        iced_channel::<_, _, Self::Message>(
            std::any::TypeId::of::<Self>(),
            1024,
            move |mut output| async move {
                loop {
                    let event = {
                        let guard = rx.lock().unwrap();
                        guard.recv()
                    };

                    match event {
                        Ok(event) => {
                            let msg = match event {
                                lm_protocol::EngineEvent::State(s) => Message::Engine {
                                    state: s,
                                    meters: vec![],
                                },
                                lm_protocol::EngineEvent::Meters(m) => {
                                    let flat: Vec<f32> =
                                        m.strips.iter().flat_map(|s| s.iter().cloned()).collect();

                                    Message::EngineMeters(flat)
                                }
                            };

                            if output.send(msg).await.is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }

                std::future::pending::<std::convert::Infallible>().await
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lm_protocol::{EngineCommand, Target};
    use std::sync::mpsc;

    #[test]
    fn test_slider_sends_setgain() {
        // Create a dummy command channel
        let (cmd_tx, cmd_rx) = mpsc::channel::<EngineCommand>();
        // Dummy event receiver – no events will be sent during this test
        let (_event_tx, event_rx) = mpsc::channel();

        // Initialise the global state with our dummy channels
        set_state(GlobalState {
            cmd_tx,
            event_rx: Arc::new(Mutex::new(event_rx)),
        });

        // Create a fresh app instance and trigger a slider change
        let mut app = GuiApp::default();
        app.update(Message::MixerChanged(0.42));

        // Verify that the engine received a SetGain command with correct parameters
        if let Ok(cmd) = cmd_rx.recv_timeout(std::time::Duration::from_millis(100)) {
            match cmd {
                EngineCommand::SetGain { target, db } => {
                    assert_eq!(target, Target::Strip { strip: 1 });
                    assert!((db - 0.42).abs() < 1e-6);
                }
                _ => panic!("Unexpected command received"),
            }
        } else {
            panic!("No command was sent to the engine");
        }
    }
}
