use std::collections::HashMap;
use std::time::{Duration, Instant};

use iced::widget::{column, container, text};
use iced::window::Id;
use iced::{Element, Length, Subscription, Task, Theme};

use crate::components::audio_settings::{
    self, AudioEnv, AudioServicesStatus, AudioSettings, OutputDraft,
};
use crate::components::bus_strip::{self, BusStripMessage};
use crate::components::color_pad::{self, ColorPadState};
use crate::components::dynpanel;
use crate::components::eqpanel;
use crate::components::input_strip::{self, InputStripMessage};
use crate::components::knob::{KnobId, KnobMessage};
use crate::components::meter::{self, MeterSnapshot};
use crate::components::strip_header::StripHeaderMessage;
use crate::components::strip_rack::{self, RackMessage};
use crate::components::top_bar::{self, TopBarMessage, TopBarState};
use crate::components::window_controls::WindowControlMessage;
use crate::state::meters::{MeterFrame, MeterKey, MeterManager};
use crate::state::mixer::{BusState, Compressor, Device, Eq, Gate, Limiter, Route, Strip};

/// Rauschuntergrenze für simulierte Meterwerte.
const SILENT_DB: f32 = -90.0;

/// Das geöffnete Panel unterhalb des Rack.
#[derive(Debug, Clone)]
pub enum Panel {
    Eq(String),
    Dyn(String),
}

#[derive(Debug, Clone)]
pub enum Message {
    TopBar(TopBarMessage),
    Rack(RackMessage),
    Settings(audio_settings::Message),
    Tick(Instant),
    WindowId(Option<Id>),
}

pub struct App {
    pub top_bar: TopBarState,

    pub strips: Vec<Strip>,
    pub buses: Vec<BusState>,
    pub devices: Vec<Device>,

    /// Reihenfolge der Busse für das Routing-Raster.
    pub bus_ids: Vec<String>,

    /// Meter-Snapshots pro Strip-/Bus-ID, jeden Tick neu gebaut.
    pub snapshots: HashMap<String, MeterSnapshot>,

    /// XY-Pad-Position pro Strip.
    pub pads: HashMap<String, ColorPadState>,

    pub meters: MeterManager,

    pub settings: AudioSettings,
    pub audio_env: AudioEnv,
    pub settings_open: bool,

    pub panel: Option<Panel>,

    pub window_id: Option<Id>,
    pub start: Instant,
}

impl App {
    /// Demo-Daten für die lauffähige Phase-1-Version.
    /// Später ersetzt durch den echten Zustand aus lm-engine / lm-protocol.
    pub fn demo_data() -> (Vec<Strip>, Vec<BusState>, Vec<Device>) {
        let devices = vec![
            Device {
                node_name: "alsa_input.pci-0000_00_1f.3.analog-stereo".to_string(),
                description: "Internal Audio — Analog Stereo Input".to_string(),
                media_class: "Audio/Source".to_string(),
            },
            Device {
                node_name: "alsa_input.usb-Blue_Microphones_787-00.analog-stereo".to_string(),
                description: "Blue USB Microphone".to_string(),
                media_class: "Audio/Source".to_string(),
            },
            Device {
                node_name: "alsa_output.pci-0000_00_1f.3.analog-stereo".to_string(),
                description: "Internal Audio — Analog Stereo Output".to_string(),
                media_class: "Audio/Sink".to_string(),
            },
            Device {
                node_name: "alsa_output.usb-JBL_Quantum_30-00.analog-stereo".to_string(),
                description: "JBL Quantum Headphones".to_string(),
                media_class: "Audio/Sink".to_string(),
            },
        ];

        let strips = vec![
            Strip {
                id: "1".to_string(),
                label: "MIC 1".to_string(),
                kind: "hardware".to_string(),
                online: true,
                hw_key: Some(devices[0].node_name.clone()),
                gain_db: 0.0,
                gate: Gate {
                    threshold_db: -50.0,
                    enabled: true,
                },
                comp: Compressor {
                    threshold_db: -24.0,
                    enabled: false,
                },
                eq: Eq { enabled: false },
                routes: vec![
                    Route {
                        bus_id: "A1".to_string(),
                        enabled: true,
                    },
                    Route {
                        bus_id: "B1".to_string(),
                        enabled: false,
                    },
                ],
                mute: false,
                solo: false,
            },
            Strip {
                id: "2".to_string(),
                label: "MIC 2".to_string(),
                kind: "hardware".to_string(),
                online: true,
                hw_key: Some(devices[1].node_name.clone()),
                gain_db: -6.0,
                gate: Gate {
                    threshold_db: -70.0,
                    enabled: false,
                },
                comp: Compressor {
                    threshold_db: -18.0,
                    enabled: true,
                },
                eq: Eq { enabled: false },
                routes: vec![
                    Route {
                        bus_id: "A2".to_string(),
                        enabled: true,
                    },
                    Route {
                        bus_id: "B2".to_string(),
                        enabled: false,
                    },
                ],
                mute: false,
                solo: false,
            },
            Strip {
                id: "3".to_string(),
                label: "VIRTUAL".to_string(),
                kind: "virtual".to_string(),
                online: true,
                hw_key: None,
                gain_db: 0.0,
                gate: Gate {
                    threshold_db: -40.0,
                    enabled: true,
                },
                comp: Compressor {
                    threshold_db: -18.0,
                    enabled: false,
                },
                eq: Eq { enabled: true },
                routes: vec![
                    Route {
                        bus_id: "B1".to_string(),
                        enabled: true,
                    },
                    Route {
                        bus_id: "B2".to_string(),
                        enabled: true,
                    },
                ],
                mute: false,
                solo: false,
            },
        ];

        let buses = vec![
            BusState {
                id: "A1".to_string(),
                label: "A1".to_string(),
                target_hw_key: Some(devices[2].node_name.clone()),
                online: true,
                output_connected: true,
                gain_db: 0.0,
                limiter: Limiter {
                    threshold_db: -3.0,
                    enabled: true,
                },
                mute: false,
            },
            BusState {
                id: "A2".to_string(),
                label: "A2".to_string(),
                target_hw_key: Some(devices[3].node_name.clone()),
                online: true,
                output_connected: true,
                gain_db: -6.0,
                limiter: Limiter {
                    threshold_db: -3.0,
                    enabled: true,
                },
                mute: false,
            },
            BusState {
                id: "B1".to_string(),
                label: "B1".to_string(),
                target_hw_key: None,
                online: true,
                output_connected: true,
                gain_db: 0.0,
                limiter: Limiter {
                    threshold_db: -1.0,
                    enabled: false,
                },
                mute: false,
            },
            BusState {
                id: "B2".to_string(),
                label: "B2".to_string(),
                target_hw_key: None,
                online: true,
                output_connected: true,
                gain_db: 0.0,
                limiter: Limiter {
                    threshold_db: -1.0,
                    enabled: false,
                },
                mute: false,
            },
        ];

        (strips, buses, devices)
    }

    pub fn init() -> (Self, Task<Message>) {
        let (strips, buses, devices) = Self::demo_data();

        let bus_ids = buses.iter().map(|bus| bus.id.clone()).collect::<Vec<_>>();

        let pads = strips
            .iter()
            .map(|strip| (strip.id.clone(), ColorPadState { x: 0.0, y: 0.0 }))
            .collect::<HashMap<_, _>>();

        let audio_env = AudioEnv {
            sample_rate: Some(48000),
            quantum: Some(1024),
            allowed_rates: vec![44100, 48000, 88200, 96000],
            default_rate: Some(48000),
            force_rate: 0,
            force_quantum: 0,
            apply_on_startup: false,
            settings_available: true,
            output_settings: Vec::new(),
            device_count: devices.len(),
        };

        let app = Self {
            top_bar: TopBarState::default(),
            strips,
            buses,
            devices,
            bus_ids,
            snapshots: HashMap::new(),
            pads,
            meters: MeterManager::new(),
            settings: AudioSettings::default(),
            audio_env,
            settings_open: false,
            panel: None,
            window_id: None,
            start: Instant::now(),
        };

        (app, iced::window::oldest().map(Message::WindowId))
    }

    /// 30-Hz-Metronom für die Meter-Ballistik.
    pub fn subscription(&self) -> Subscription<Message> {
        iced::time::every(Duration::from_millis(33)).map(Message::Tick)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TopBar(message) => self.update_top_bar(message),

            Message::Rack(message) => {
                match message {
                    RackMessage::InputStrip(message) => self.update_input(message),
                    RackMessage::BusStrip(message) => self.update_bus(message),
                }
                Task::none()
            }

            Message::Settings(message) => {
                self.update_settings(message);
                Task::none()
            }

            Message::Tick(now) => {
                self.tick(now);
                Task::none()
            }

            Message::WindowId(id) => {
                self.window_id = id;
                Task::none()
            }
        }
    }

    pub fn theme(&self) -> Theme {
        Theme::Dark
    }

    pub fn view(&self) -> Element<'_, Message> {
        let top_bar = top_bar::view(&self.top_bar).map(Message::TopBar);

        let main: Element<'_, Message> = if self.settings_open {
            self.settings.view(&self.audio_env).map(Message::Settings)
        } else {
            let rack = strip_rack::view(
                &self.strips,
                &self.buses,
                &self.devices,
                &self.bus_ids,
                &self.snapshots,
                &self.pads,
            )
            .map(Message::Rack);

            let panel: Element<'_, Message> = match &self.panel {
                Some(Panel::Eq(strip_id)) => container(
                    column![
                        text(format!("Equalizer — strip {strip_id}")).size(14),
                        eqpanel::view(),
                    ]
                    .spacing(8)
                    .padding(12),
                )
                .width(Length::Fill)
                .into(),

                Some(Panel::Dyn(strip_id)) => container(
                    column![
                        text(format!("Dynamics — strip {strip_id}")).size(14),
                        dynpanel::view(),
                    ]
                    .spacing(8)
                    .padding(12),
                )
                .width(Length::Fill)
                .into(),

                None => container(
                    text("EQ / DYN öffnet das passende Panel in dieser Zeile.")
                        .size(11),
                )
                .width(Length::Fill)
                .padding(12)
                .into(),
            };

            column![rack, panel]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        };

        container(
            column![top_bar, main]
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn update_top_bar(&mut self, message: TopBarMessage) -> Task<Message> {
        match message {
            TopBarMessage::ProfilePressed => Task::none(),

            TopBarMessage::ToggleDefaultOutput => {
                self.top_bar.take_default_output = !self.top_bar.take_default_output;
                Task::none()
            }

            TopBarMessage::ToggleAutostart => {
                self.top_bar.autostart = !self.top_bar.autostart;
                Task::none()
            }

            TopBarMessage::OpenSettings => {
                self.settings_open = true;
                Task::none()
            }

            TopBarMessage::Window(control) => {
                match (self.window_id, control) {
                    (Some(id), WindowControlMessage::Minimize) => {
                        iced::window::minimize::<Message>(id, true)
                    }
                    (Some(id), WindowControlMessage::ToggleMaximize) => {
                        iced::window::toggle_maximize::<Message>(id)
                    }
                    (Some(id), WindowControlMessage::Close) => iced::window::close::<Message>(id),
                    (None, _) => Task::none(),
                }
            }
        }
    }

    fn update_input(&mut self, message: InputStripMessage) {
        match message {
            InputStripMessage::DeviceChanged {
                strip_id,
                node_name,
            } => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.hw_key = Some(node_name);
                }
            }

            InputStripMessage::Header(strip_id, StripHeaderMessage::DeviceChanged(node_name)) => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.hw_key = Some(node_name);
                }
            }

            InputStripMessage::GainChanged { strip_id, gain_db } => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.gain_db = gain_db;
                }
            }

            InputStripMessage::GainDragStarted { .. }
            | InputStripMessage::GainDragEnded { .. } => {}

            InputStripMessage::GateThresholdChanged {
                strip_id,
                threshold_db,
            } => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.gate.threshold_db = threshold_db;
                }
            }

            InputStripMessage::GateEnabledChanged {
                strip_id,
                enabled,
            } => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.gate.enabled = enabled;
                }
            }

            InputStripMessage::CompressorThresholdChanged {
                strip_id,
                threshold_db,
            } => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.comp.threshold_db = threshold_db;
                }
            }

            InputStripMessage::CompressorEnabledChanged {
                strip_id,
                enabled,
            } => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.comp.enabled = enabled;
                }
            }

            InputStripMessage::Knob(
                strip_id,
                KnobMessage::ValueChanged {
                    id,
                    value,
                },
            ) => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    match id {
                        KnobId::Gate => strip.gate.threshold_db = value,
                        KnobId::Compressor => strip.comp.threshold_db = value,
                        KnobId::Limiter => {}
                    }
                }
            }

            InputStripMessage::Knob(
                strip_id,
                KnobMessage::EnabledChanged {
                    id,
                    enabled,
                },
            ) => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    match id {
                        KnobId::Gate => strip.gate.enabled = enabled,
                        KnobId::Compressor => strip.comp.enabled = enabled,
                        KnobId::Limiter => {}
                    }
                }
            }

            InputStripMessage::OpenEq { strip_id } => {
                self.panel = Some(Panel::Eq(strip_id));
            }

            InputStripMessage::OpenDynamics { strip_id } => {
                self.panel = Some(Panel::Dyn(strip_id));
            }

            InputStripMessage::RouteChanged {
                strip_id,
                bus_id,
                enabled,
            } => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    if let Some(route) = strip.routes.iter_mut().find(|route| route.bus_id == bus_id) {
                        route.enabled = enabled;
                    } else {
                        strip.routes.push(Route {
                            bus_id,
                            enabled,
                        });
                    }
                }
            }

            InputStripMessage::MuteChanged {
                strip_id,
                muted,
            } => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.mute = muted;
                }
            }

            InputStripMessage::SoloChanged {
                strip_id,
                solo,
            } => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.solo = solo;
                }
            }

            InputStripMessage::ColorChanged {
                strip_id,
                x,
                y,
            } => {
                self.pads.insert(strip_id, ColorPadState { x, y });
            }

            InputStripMessage::Meter(strip_id, meter::MeterMessage::ClearClip) => {
                self.meters.clear_clip(&MeterKey::Strip(strip_id.parse().unwrap_or(0)));
            }

            InputStripMessage::Meter(_strip_id, meter::MeterMessage::ClearAllClips) => {
                self.meters.clear_all_clips();
            }
        }
    }

    fn update_bus(&mut self, message: BusStripMessage) {
        match message {
            BusStripMessage::DeviceChanged {
                bus_id,
                node_name,
            } => {
                if let Some(bus) = self.bus_mut(&bus_id) {
                    bus.target_hw_key = Some(node_name);
                }
            }

            BusStripMessage::Header(bus_id, StripHeaderMessage::DeviceChanged(node_name)) => {
                if let Some(bus) = self.bus_mut(&bus_id) {
                    bus.target_hw_key = Some(node_name);
                }
            }

            BusStripMessage::RetryOutput { bus_id, .. } => {
                if let Some(bus) = self.bus_mut(&bus_id) {
                    bus.output_connected = true;
                }
            }

            BusStripMessage::GainChanged { bus_id, gain_db } => {
                if let Some(bus) = self.bus_mut(&bus_id) {
                    bus.gain_db = gain_db;
                }
            }

            BusStripMessage::GainDragStarted { .. }
            | BusStripMessage::GainDragEnded { .. } => {}

            BusStripMessage::LimiterThresholdChanged {
                bus_id,
                threshold_db,
            } => {
                if let Some(bus) = self.bus_mut(&bus_id) {
                    bus.limiter.threshold_db = threshold_db;
                }
            }

            BusStripMessage::LimiterEnabledChanged {
                bus_id,
                enabled,
            } => {
                if let Some(bus) = self.bus_mut(&bus_id) {
                    bus.limiter.enabled = enabled;
                }
            }

            BusStripMessage::Knob(
                bus_id,
                KnobMessage::ValueChanged {
                    id,
                    value,
                },
            ) => {
                if id == KnobId::Limiter {
                    if let Some(bus) = self.bus_mut(&bus_id) {
                        bus.limiter.threshold_db = value;
                    }
                }
            }

            BusStripMessage::Knob(
                bus_id,
                KnobMessage::EnabledChanged {
                    id,
                    enabled,
                },
            ) => {
                if id == KnobId::Limiter {
                    if let Some(bus) = self.bus_mut(&bus_id) {
                        bus.limiter.enabled = enabled;
                    }
                }
            }

            BusStripMessage::MuteChanged {
                bus_id,
                muted,
            } => {
                if let Some(bus) = self.bus_mut(&bus_id) {
                    bus.mute = muted;
                }
            }

            BusStripMessage::Meter(bus_id, meter::MeterMessage::ClearClip) => {
                self.meters.clear_clip(&MeterKey::Bus(bus_id));
            }

            BusStripMessage::Meter(_bus_id, meter::MeterMessage::ClearAllClips) => {
                self.meters.clear_all_clips();
            }
        }
    }

    fn update_settings(&mut self, message: audio_settings::Message) {
        match message {
            audio_settings::Message::Close => {
                self.settings_open = false;
            }

            audio_settings::Message::Edit => {
                self.settings.editing = true;
            }

            audio_settings::Message::SetRate(rate) => {
                self.settings.rate = rate;
            }

            audio_settings::Message::SetQuantum(quantum) => {
                self.settings.quantum = quantum;
            }

            audio_settings::Message::SetApplyOnStartup(apply) => {
                self.settings.apply_on_startup = apply;
            }

            audio_settings::Message::Apply => {
                self.settings.busy = false;
                self.settings.editing = false;
                self.audio_env.force_rate = self.settings.rate;
                self.audio_env.force_quantum = self.settings.quantum;
                self.audio_env.apply_on_startup = self.settings.apply_on_startup;
                self.settings.status = Some("Settings applied (mock)".to_string());
            }

            audio_settings::Message::FollowPipeWire => {
                self.settings.rate = 0;
                self.settings.quantum = 0;
            }

            audio_settings::Message::RefreshServices => {
                self.settings.services = Some(AudioServicesStatus {
                    pipewire: "active".to_string(),
                    wireplumber: "active".to_string(),
                });
                self.settings.services_busy = false;
            }

            audio_settings::Message::RestartServices => {
                self.settings.services_busy = false;
                self.settings.services = Some(AudioServicesStatus {
                    pipewire: "active".to_string(),
                    wireplumber: "active".to_string(),
                });
                self.settings.status = Some("Audio services restarted (mock)".to_string());
            }

            audio_settings::Message::SetOutputRate { node_name, rate } => {
                let draft = self
                    .settings
                    .output_drafts
                    .entry(node_name)
                    .or_insert_with(|| OutputDraft {
                        rate: 0,
                        format: String::new(),
                    });
                draft.rate = rate;
            }

            audio_settings::Message::SetOutputFormat { node_name, format } => {
                let draft = self
                    .settings
                    .output_drafts
                    .entry(node_name)
                    .or_insert_with(|| OutputDraft {
                        rate: 0,
                        format: String::new(),
                    });
                draft.format = format;
            }

            audio_settings::Message::ApplyOutput(node) => {
                self.settings.saving_output = None;
                self.settings.status = Some(format!("Applied output {node} (mock)"));
            }
        }
    }

 /// Simulierte 30-Hz-Meterframes: Sinus-Carrier pro Strip,
    /// Leistungssumme für die Busse, dann Ballistik im MeterManager.
    fn tick(&mut self, now: Instant) {
        let t = now.duration_since(self.start).as_secs_f32();

        let strip_ids: Vec<u32> = self
            .strips
            .iter()
            .map(|strip| strip.id.parse().unwrap_or(0))
            .collect();

        let strip_rms: Vec<f32> = self
            .strips
            .iter()
            .enumerate()
            .map(|(index, strip)| {
                if strip.mute || !strip.online {
                    SILENT_DB
                } else {
                    (strip.gain_db - 24.0
                        + 6.0 * (t * 1.2 + index as f32 * 1.7).sin())
                        .clamp(-60.0, -1.0)
                }
            })
            .collect();

        let mut frame = MeterFrame {
            strips: Vec::new(),
            buses: Vec::new(),
        };

        for rms in &strip_rms {
            let peak = (rms + 4.0).clamp(-60.0, -0.1);
            frame.strips.push(vec![peak, peak, *rms, *rms]);
        }

        for bus in &self.buses {
            let rms = if bus.mute || !bus.online {
                SILENT_DB
            } else {
                let mut sum_sq = 0.0f32;

                for (index, strip) in self.strips.iter().enumerate() {
                    if !strip.mute
                        && strip.online
                        && strip
                            .routes
                            .iter()
                            .any(|route| route.bus_id == bus.id && route.enabled)
                    {
                        let linear = 10.0f32.powf(strip_rms[index] / 20.0);
                        sum_sq += linear * linear;
                    }
                }

                if sum_sq > 0.0 {
                    (sum_sq.sqrt().log10() * 20.0 + bus.gain_db).clamp(-60.0, -1.0)
                } else {
                    SILENT_DB
                }
            };

            let peak = (rms + 3.0).clamp(-60.0, -0.1);
            frame.buses.push(vec![peak, peak, rms, rms]);
        }

        self.meters.ingest_frame(&frame, &strip_ids, &self.bus_ids);

        self.meters.tick(now);

        // Snapshots für die nächste Render-Runde bauen.
        let mut snapshots = HashMap::new();

        for strip in &self.strips {
            let key = MeterKey::Strip(strip.id.parse().unwrap_or(0));
            snapshots.insert(strip.id.clone(), self.snapshot(&key));
        }

        for bus in &self.buses {
            let key = MeterKey::Bus(bus.id.clone());
            snapshots.insert(bus.id.clone(), self.snapshot(&key));
        }

        self.snapshots = snapshots;
    }

    fn snapshot(&self, key: &MeterKey) -> MeterSnapshot {
        let state = self.meters.snapshot(key);

        MeterSnapshot {
            rms: state.rms,
            peak: state.peak,
            hold: state.hold,
            clip: state.clip,
        }
    }

    fn strip_mut(&mut self, id: &str) -> Option<&mut Strip> {
        self.strips.iter_mut().find(|strip| strip.id == id)
    }

    fn bus_mut(&mut self, id: &str) -> Option<&mut BusState> {
        self.buses.iter_mut().find(|bus| bus.id == id)
    }
}
