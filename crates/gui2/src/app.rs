use std::collections::HashMap;
use std::time::{Duration, Instant};

use iced::keyboard::{key, Key};
use iced::widget::{column, container, scrollable, stack};
use iced::window::Id;
use iced::{Alignment, Element, Length, Size, Subscription, Task, Theme};

use lm_protocol::{
    BusId, BusState as ProtoBus, CompParams, DeviceInfo, EngineCommand, EngineEvent, GateParams,
    StripKind,
    StripState as ProtoStrip, Target,
};

use crate::components::audio_settings::{self, AudioEnv, AudioServicesStatus, AudioSettings};
use crate::components::midi_settings;
use crate::components::network_settings;
use crate::components::plugin_settings;
use crate::components::ui_settings;
use crate::components::about_settings;
use crate::components::settings_dialog::{self, SettingsTab};
use crate::components::theme_settings;
use crate::components::bus_strip::BusStripMessage;
use crate::components::color_pad::ColorPadState;
use crate::components::dynpanel::{self, DynPanelMsg};
use crate::components::eqpanel::{self, EqPanelMsg, SpectrumView};
use crate::components::fxpanel::{self, FxPanelMsg};
use crate::components::upmixpanel::{self, UpmixPanelMsg};
use crate::components::profile_menu::{self, ProfileMenu, ProfileMenuMsg};
use crate::components::input_strip::InputStripMessage;
use crate::components::knob::{KnobId, KnobMessage};
use crate::components::meter::{self, MeterSnapshot};
use crate::components::resize_frame;
use crate::components::strip_header::StripHeaderMessage;
use crate::components::strip_rack::{self, RackMessage};
use crate::components::top_bar::{self, TopBarMessage, TopBarState};
use crate::components::window_controls::WindowControlMessage;
use crate::engine;
use crate::services::audio_settings as audio_service;
use crate::services::autostart;
use crate::state::mixer::{BusState, Compressor, Device, Eq, Format, Gate, Limiter, Route, Strip};
use crate::state::meters::{MeterFrame, MeterKey, MeterManager};
use crate::theme;
use lm_i18n::tr;

/// X-Achse des Farb-Pads: Low/High-Tilt mit je 10 dB Ausschlag.
const TILT_DB: f32 = 10.0;
/// Y-Achse positiv: Präsenz mit 10 dB Ausschlag.
const PRESENCE_DB: f32 = 10.0;
/// Y-Achse negativ: Muddiness mit 5 dB Ausschlag.
const MUD_DB: f32 = 5.0;

/// Das geöffnete Panel unterhalb des Rack.
#[derive(Debug, Clone)]
pub enum Panel {
    Eq(String),
    Dyn(String),
    /// Eigene LV2-Plugins des Kanals.
    Fx(String),
    /// Upmix eines Busses (Bus-ID, z. B. „A1“).
    Upmix(String),
    /// Audio-Settings-Dialog (Zahnrad in der Top-Bar).
    Settings,
}

// `Engine(EngineEvent::State)` is large; messages are moved one at a time,
// boxing would only add an allocation per engine event.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum Message {
    /// Ziehen eines Programms: Maus bewegt / losgelassen (nur während des Ziehens abonniert).
    DragMoved(iced::Point),
    DragReleased,
    /// Maus losgelassen, während ein Glied der FX-Kette gezogen wird.
    FxDragReleased,
    TopBar(TopBarMessage),
    Rack(RackMessage),
    EqPanel(EqPanelMsg),
    DynPanel(DynPanelMsg),
    FxPanel(FxPanelMsg),
    UpmixPanel(UpmixPanelMsg),
    Network(network_settings::NetMsg),
    SettingsDialog(settings_dialog::DialogMsg),
    Theme(theme_settings::ThemeMsg),
    /// Seiten About/Lizenzen: Dokument öffnen.
    About(about_settings::AboutMsg),
    AudioSettings(audio_settings::Message),
    /// Ergebnis von `pw-metadata -n settings`.
    AudioEnvLoaded(Result<AudioEnv, String>),
    AudioServicesLoaded(AudioServicesStatus),
    /// Ergebnis von Apply/Follow PipeWire bzw. Speichern; Ok = Statusmeldung.
    AudioApplied(Result<String, String>),
    Escape,
    Engine(EngineEvent),
    Tick(Instant),
    WindowId(Option<Id>),
    /// Fenster ist (wieder) offen (`open_window`).
    WindowOpened(Id),
    /// Skalierungsfaktor des Systems für das Fenster (beim Öffnen erfragt).
    SystemScale(f32),
    /// Fenster-Events (Skala, Größe, Schließen-Anfrage).
    WindowEvent(Id, iced::window::Event),
    /// Effekt-Umschalter (eigenes Fenster, aus dem Menü des Infobereichs).
    Switcher(crate::components::fx_switcher::SwitcherMsg),
    /// Effekt-Umschalter ist offen (nichts zu tun, die Id ist schon gemerkt).
    SwitcherOpened,
    /// Breite weicht bei automatischer Breite ab (Breite, ist maximiert).
    WindowWidthChanged(f32, bool),
    /// Klick oder Menü des Symbols im Infobereich.
    Tray(crate::services::tray::TrayEvent),
    /// Seite „Oberfläche“ der Einstellungen.
    Ui(ui_settings::UiMsg),
    /// Ergebnis von „in der Fensterliste verstecken“ (X11).
    SkipTaskbarApplied(Result<(), String>),
    /// Druck auf eine Kante/Ecke des Resize-Rahmens (BUG-008).
    ResizeWindow(iced::window::Direction),
    /// Hinweis „abgesicherter Start“ gelesen.
    DismissSafeMode,
    ProfileMenu(ProfileMenuMsg),
    /// Seite „MIDI“ der Einstellungen.
    Midi(midi_settings::MidiMsg),
    Plugins(plugin_settings::PluginMsg),
}

pub struct App {
    pub top_bar: TopBarState,
    /// Autostart-Eintrag vorhanden (⚙ Oberfläche, BUG-032).
    autostart: bool,

    /// Source-of-Truth: der Zustand der Engine (lm-protocol-Typen).
    pub strips: Vec<ProtoStrip>,
    pub buses: Vec<ProtoBus>,
    pub devices: Vec<DeviceInfo>,

    /// View-Structs für die Komponenten; werden bei jedem Engine-State neu gebaut,
    /// damit das `view` auf App-Felder leihen kann.
    pub view_strips: Vec<Strip>,
    pub view_buses: Vec<BusState>,
    pub view_devices: Vec<Device>,

    /// Reihenfolge der Busse für das Routing-Raster.
    pub bus_ids: Vec<String>,

    /// Meter-Snapshots pro Strip-/Bus-ID, jeden Tick neu gebaut.
    pub snapshots: HashMap<String, MeterSnapshot>,

    /// XY-Pad-Position pro Strip.
    pub pads: HashMap<String, ColorPadState>,

    pub meters: MeterManager,

    /// Ausgewähltes Band im EQ-Panel.
    pub eq_selected: usize,
    /// Live-Analyse des Strips im EQ-Fenster (geglättet): Strip-ID und Werte.
    pub spectrum: Option<(String, SpectrumView)>,
    /// Zuletzt an die Engine gemeldeter Analyse-Strip.
    pub analyzer_sent: Option<String>,
    /// Pegelverlauf (vor Gate, nach Gate, nach Comp) des Strips im offenen DYN-Fenster.
    pub dyn_history: Option<(String, std::collections::VecDeque<dynpanel::DynLevels>)>,

    pub panel: Option<Panel>,

    /// Zustand des Audio-Settings-Dialogs.
    pub audio_settings: AudioSettings,

    /// Offenes Fenster; `None`, solange es im Infobereich versteckt ist.
    pub window_id: Option<Id>,
    /// Fenster des Effekt-Umschalters, solange offen; unabhängig vom
    /// Hauptfenster (bleibt offen, wenn das im Infobereich verschwindet).
    pub switcher_id: Option<Id>,
    /// Letzter Fehler beim Laden eines Presets aus dem Umschalter.
    pub switcher_error: Option<String>,
    /// Größe, auf die der Umschalter zuletzt gesetzt wurde (Kanäle × Presets).
    pub switcher_size: Option<Size>,
    /// Stand des Symbols im Infobereich (aus `tray::status()`).
    pub tray: crate::services::tray::TrayStatus,
    /// Start mit `--minimized` und Symbol: Fenster bleibt zu, bis das Symbol
    /// steht; scheitert es (oder dauert > 5 s), öffnet es doch.
    pub start_hidden: Option<Instant>,
    /// Nach dem Öffnen minimieren (`--minimized` ohne Symbol).
    pub minimize_on_open: bool,
    /// Zuletzt gesetzte Fensterlisten-Angabe (X11).
    pub skip_taskbar_applied: bool,
    /// Angabe kurz nach dem Öffnen noch einmal schicken: Vor der Übernahme
    /// durch den Fenstermanager geht sie verloren (gesehen mit Openbox).
    pub skip_taskbar_resend: Option<Instant>,

    /// Zuletzt an das Fenster geschickte Zielgröße (BUG-009): nur bei echter
    /// Änderung der Strip-/Bus-Anzahl neu setzen, nicht bei jedem Engine-State.
    pub window_target: Option<Size>,

    /// Aktuelle Fenstergröße laut letztem `Resized`-Event (vom Nutzer gezogen).
    pub window_size: Option<Size>,
    /// Automatische Breite: die Breite, die das Fenster haben soll (zuletzt
    /// angefordert bzw. kurz danach tatsächlich bekommen). Weicht ein
    /// `Resized` davon ab, hat der Nutzer die Breite gezogen → ↔ aus.
    pub auto_width_expect: Option<f32>,
    /// Bis dahin gelten `Resized`-Events als Folge unserer eigenen Anfrage
    /// (Fenstermanager kann die Breite noch begrenzen oder runden).
    pub auto_width_grace: Option<Instant>,

    /// Fenster-Einstellungen (Breite automatisch / feste Breite), window.json.
    pub window_prefs: crate::services::window_prefs::WindowPrefs,
    /// Feste Breite geändert, noch nicht gespeichert: seit wann (1 s Ruhe).
    pub window_prefs_dirty: Option<Instant>,
    /// Skalierung des Fensters (für die gemerkte Position).
    window_scale: f32,
    /// Skalierung geändert: diese Größe (App-Einheiten) im nächsten Takt
    /// wieder setzen.
    rescale_to: Option<Size>,
    /// Rückmeldung im Reiter Themes (EXPORT, RELOAD, OPEN FOLDER).
    pub theme_note: Option<String>,
    /// Rückmeldung der Lizenzseite (geöffnete Datei oder Fehler).
    pub about_note: Option<String>,

    /// Engine erlaubt Kanäle hinzuzufügen/zu entfernen (sobald ihr Zustand da ist).
    pub can_edit_strips: bool,
    /// Abgesicherter Start: eigene Plugins nach unsauberem Ende ausgeschaltet.
    pub plugins_safe_mode: bool,
    /// Alle gespeicherten Profile (Engine-State); das aktive steht in `top_bar`.
    pub profiles: Vec<String>,
    /// Offenes Profil-Menü unter dem Profil-Knopf.
    pub profile_menu: Option<ProfileMenu>,
    /// Last je laufendem Plugin (Strip, Slot) → Anteil der Audiodauer.
    pub plugin_load: HashMap<(u32, u32), f32>,
    /// Gemeldete Latenz je laufendem Plugin (Strip, Slot) → ms.
    pub plugin_latency: HashMap<(u32, u32), f32>,
    /// Installierte LV2-Plugins (leer, bis der Scan der Engine fertig ist).
    pub plugin_catalog: Vec<lm_protocol::PluginInfo>,
    /// Eingeschaltete Plugin-Formate, laufende Scans, übersprungene CLAP-Dateien (Engine-State).
    pub plugin_formats: Vec<lm_protocol::PluginFormat>,
    pub plugin_scanning: Vec<lm_protocol::PluginFormat>,
    pub plugin_blocked: Vec<String>,
    /// Formatfilter der Plugin-Auswahl (für die Sitzung gemerkt).
    pub fx_filter: Option<lm_protocol::PluginFormat>,
    /// Letzte Plugin-Fehlermeldung der Engine (im FX-Fenster angezeigt).
    pub plugin_error: Option<String>,
    /// Last refused network command or VBAN load failure (shown in the
    /// settings' network section, docs/PlanNetzwerkAudio.md phase 3).
    pub network_error: Option<String>,
    /// Netzwerk-Audio (Engine-State): Hauptschalter, Einträge des Profils, Laufzeitstatus.
    pub network_enabled: bool,
    pub network: lm_protocol::NetworkConfig,
    pub network_status: lm_protocol::NetworkStatus,
    /// Entwürfe der Textfelder im Netzwerk-Teil (bis Enter).
    pub network_drafts: network_settings::Drafts,
    /// MIDI (Engine-State): Hauptschalter, Verknüpfungen des Profils, Geräte.
    pub midi_enabled: bool,
    pub midi: lm_protocol::MidiConfig,
    pub midi_devices: Vec<String>,
    /// Lernmodus an (MIDI in der Titelleiste) und das Ziel, das wartet.
    pub midi_learning: bool,
    pub midi_waiting: Option<lm_protocol::MidiTarget>,
    /// Letzte MIDI-Fehlermeldung der Engine (MIDI-Seite).
    pub midi_error: Option<String>,
    /// „Alle entfernen“ wartet auf Bestätigung.
    pub midi_clear_armed: bool,
    /// Beginn des Blinkens (wartendes Ziel).
    pub midi_blink_epoch: Instant,
    /// Offene Seite des Einstellungsdialogs (bleibt bis zum nächsten Öffnen).
    pub settings_tab: SettingsTab,
    /// FX-Fenster: gewählter Slot, Plugin-Auswahl offen, Suchtexte.
    pub fx_selected: Option<u32>,

    /// Zuletzt benutzte Upmix-Methode je Bus: Klick auf UPMIX schaltet
    /// zwischen „Aus“ und ihr (Standard: Einfach). Nur für diese Sitzung.
    pub upmix_last: HashMap<BusId, lm_protocol::UpmixMethod>,
    pub fx_browsing: bool,
    /// FX-Kette per Ziehen sortieren (BUG-042): gezogenes Glied und die Zeile,
    /// über der es gerade ist (wird erst beim Loslassen verschoben).
    pub fx_drag: Option<(lm_protocol::ChainItem, Option<usize>)>,
    pub fx_search: String,
    pub fx_param_search: String,
    /// Nach „Add“: beim nächsten State das letzte Plugin wählen.
    pub fx_pending_select: bool,
    /// Externer Insert, dessen Latenzmessung läuft (Strip, Slot).
    pub fx_ext_measuring: Option<(u32, u32)>,
    /// Entwurf im Latenzfeld des externen Inserts.
    pub fx_ext_latency_draft: Option<String>,
    /// FX-Fenster: Preset-Verwaltung rechts offen, ihr Zustand.
    pub fx_presets_open: bool,
    pub fx_preset_menu: fxpanel::presets::PresetMenu,
    /// Alle gespeicherten FX-Presets (Engine-State).
    pub fx_presets: Vec<String>,
    /// Davon im Effekt-Umschalter ausgeblendet.
    pub fx_presets_hidden: Vec<String>,
    /// Name-Feld der Preset-Verwaltung fokussieren (nach `update_fx_panel`).
    fx_preset_focus: bool,
    /// Offene Plugin-Fenster (Strip, Slot).
    pub fx_ui_open: std::collections::HashSet<(u32, u32)>,

    /// Kanal, dessen „×“ einmal geklickt wurde; der zweite Klick entfernt ihn.
    pub remove_armed: Option<String>,

    /// Kanal im Umbenennen (Doppelklick auf den Namen) und der Eingabetext.
    pub renaming: Option<(String, String)>,

    /// Latenz-Korrekturfeld in Bearbeitung: Bus-ID und Eingabetext.
    pub latency_edit: Option<(String, String)>,
    /// Gescrollte Knopfspalten der Eingangskanäle: Kanal → erster sichtbarer
    /// Knopf (nur für die Sitzung).
    pub button_scroll: HashMap<String, crate::components::input_strip::ButtonScroll>,

    /// Programm, das gerade auf einen anderen virtuellen Kanal gezogen wird.
    pub app_drag: Option<AppDrag>,
    /// Virtueller Kanal unter der Maus beim Ziehen.
    pub drop_hover: Option<String>,
    /// Mausposition beim Ziehen (Vorschau-Chip folgt ihr).
    pub drag_cursor: Option<iced::Point>,
    /// Lautstärkeregler eines Programms oder Streams wird gezogen: Kanal,
    /// Streams des Reglers, linearer Wert.
    pub app_volume_drag: Option<(String, Vec<u32>, f32)>,
    /// Aufgeklappte Programmgruppen: (Kanal, Programmname).
    pub expanded_apps: std::collections::HashSet<(String, String)>,
}

/// Größe, mit der main.rs das Fenster öffnet (aus dem gespeicherten Profil).
pub static STARTUP_WINDOW: std::sync::OnceLock<Size> = std::sync::OnceLock::new();
/// Mindestgröße beim Start (vor dem ersten Engine-State), aus main.rs.
pub static STARTUP_MIN_SIZE: std::sync::OnceLock<Size> = std::sync::OnceLock::new();
/// `--minimized` (Autostart-Eintrag).
pub static START_MINIMIZED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Fenster-Einstellungen (beim Start und beim Wiederöffnen aus dem Infobereich).
pub fn window_settings(size: Size, min: Size, position: Option<iced::Point>) -> iced::window::Settings {
    iced::window::Settings {
        position: position.map_or(iced::window::Position::Default, iced::window::Position::Specific),
        // Eigene Titelleiste via TopBar/window_controls (wie im Original).
        // Anders als im Tauri-Original (resizable=false) ist das Fenster
        // skalierbar (BUG-008): Startgröße = Inhaltsgröße, Mindestgröße fest,
        // keine Maximalgröße. Gezogen wird über components::resize_frame.
        size,
        min_size: Some(min),
        max_size: None,
        resizable: true,
        decorations: false,
        // Schließen entscheidet `App::request_close` (beenden oder in den Infobereich).
        exit_on_close_request: false,
        // Wayland app_id / X11 WM_CLASS: muss zu packaging/jammeeter.desktop
        // (StartupWMClass, Dateiname) passen, sonst ordnet die Taskleiste
        // das Fenster nicht dem Starter-Icon zu.
        platform_specific: iced::window::settings::PlatformSpecific {
            application_id: "jammeeter".into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

impl App {
    /// Skalierung der Oberfläche relativ zum System (`window.json` `ui_scale`).
    pub fn ui_scale(&self) -> f32 {
        self.window_prefs.scale()
    }

    /// Demo-Daten nur für die Startfenstergröße; echte Daten kommen von der Engine.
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
                hw_label: None,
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
                sync: false,
                sync_delays: Vec::new(),
                apps: Vec::new(),
                fx_count: 0,
                fx_bypass: false,
                format: Format::default(),
            },
            Strip {
                id: "2".to_string(),
                label: "MIC 2".to_string(),
                kind: "hardware".to_string(),
                online: true,
                hw_key: Some(devices[1].node_name.clone()),
                hw_label: None,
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
                sync: false,
                sync_delays: Vec::new(),
                apps: Vec::new(),
                fx_count: 0,
                fx_bypass: false,
                format: Format::default(),
            },
            Strip {
                id: "3".to_string(),
                label: "VIRTUAL".to_string(),
                kind: "virtual".to_string(),
                online: true,
                hw_key: None,
                hw_label: None,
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
                sync: false,
                sync_delays: Vec::new(),
                apps: Vec::new(),
                fx_count: 0,
                fx_bypass: false,
                format: Format::default(),
            },
        ];

        let buses = vec![
            BusState {
                id: "A1".to_string(),
                label: "A1".to_string(),
                target_hw_key: Some(devices[2].node_name.clone()),
                target_label: None,
                online: true,
                output_connected: true,
                gain_db: 0.0,
                limiter: Limiter {
                    threshold_db: -3.0,
                    enabled: true,
                },
                mute: false,
                extra_delay_ms: 0.0,
                device_latency_ms: None,
                format: Format::default(),
                upmix: Default::default(),
                net: None,
            },
            BusState {
                id: "A2".to_string(),
                label: "A2".to_string(),
                target_hw_key: Some(devices[3].node_name.clone()),
                target_label: None,
                online: true,
                output_connected: true,
                gain_db: -6.0,
                limiter: Limiter {
                    threshold_db: -3.0,
                    enabled: true,
                },
                mute: false,
                extra_delay_ms: 0.0,
                device_latency_ms: None,
                format: Format::default(),
                upmix: Default::default(),
                net: None,
            },
            BusState {
                id: "B1".to_string(),
                label: "B1".to_string(),
                target_hw_key: None,
                target_label: None,
                online: true,
                output_connected: true,
                gain_db: 0.0,
                limiter: Limiter {
                    threshold_db: -1.0,
                    enabled: false,
                },
                mute: false,
                extra_delay_ms: 0.0,
                device_latency_ms: None,
                format: Format::default(),
                upmix: Default::default(),
                net: None,
            },
            BusState {
                id: "B2".to_string(),
                label: "B2".to_string(),
                target_hw_key: None,
                target_label: None,
                online: true,
                output_connected: true,
                gain_db: 0.0,
                limiter: Limiter {
                    threshold_db: -1.0,
                    enabled: false,
                },
                mute: false,
                extra_delay_ms: 0.0,
                device_latency_ms: None,
                format: Format::default(),
                upmix: Default::default(),
                net: None,
            },
        ];

        (strips, buses, devices)
    }

    pub fn init() -> (Self, Task<Message>) {
        engine::start();
        engine::send(EngineCommand::SetMetersEnabled { on: true });

        let prefs = crate::services::window_prefs::load();
        let mut app = Self {
            top_bar: TopBarState { auto_width: prefs.auto_width, density: prefs.density(), ..TopBarState::default() },
            autostart: false,
            window_prefs: prefs,
            window_prefs_dirty: None,
            window_scale: 1.0,
            rescale_to: None,
            theme_note: None,
            about_note: None,
            strips: Vec::new(),
            buses: Vec::new(),
            devices: Vec::new(),
            view_strips: Vec::new(),
            view_buses: Vec::new(),
            view_devices: Vec::new(),
            bus_ids: default_bus_ids(),
            snapshots: HashMap::new(),
            pads: HashMap::new(),
            meters: MeterManager::new(),
            eq_selected: 0,
            spectrum: None,
            analyzer_sent: None,
            dyn_history: None,
            panel: None,
            audio_settings: AudioSettings::default(),
            window_id: None,
            switcher_id: None,
            switcher_error: None,
            switcher_size: None,
            tray: Default::default(),
            start_hidden: None,
            minimize_on_open: false,
            skip_taskbar_applied: false,
            skip_taskbar_resend: None,
            // Das Fenster öffnet bereits in dieser Größe (main.rs); stimmt der
            // erste Engine-State damit überein, folgt kein Resize (BUG-017).
            window_target: STARTUP_WINDOW.get().copied(),
            window_size: None,
            auto_width_expect: None,
            auto_width_grace: None,
            can_edit_strips: false,
            plugins_safe_mode: false,
            plugin_formats: lm_protocol::default_plugin_formats(),
            plugin_scanning: Vec::new(),
            plugin_blocked: Vec::new(),
            fx_filter: None,
            plugin_load: HashMap::new(),
            plugin_latency: HashMap::new(),
            profiles: Vec::new(),
            fx_presets: Vec::new(),
            fx_presets_hidden: Vec::new(),
            profile_menu: None,
            plugin_catalog: Vec::new(),
            plugin_error: None,
            network_error: None,
            network_enabled: false,
            network: Default::default(),
            network_status: Default::default(),
            network_drafts: Default::default(),
            midi_enabled: false,
            midi: Default::default(),
            midi_devices: Vec::new(),
            midi_learning: false,
            midi_waiting: None,
            midi_error: None,
            midi_clear_armed: false,
            midi_blink_epoch: Instant::now(),
            settings_tab: SettingsTab::default(),
            fx_selected: None,
            upmix_last: HashMap::new(),
            fx_browsing: false,
            fx_drag: None,
            fx_search: String::new(),
            fx_param_search: String::new(),
            fx_pending_select: false,
            fx_ext_measuring: None,
            fx_ext_latency_draft: None,
            fx_presets_open: false,
            fx_preset_menu: Default::default(),
            fx_preset_focus: false,
            fx_ui_open: Default::default(),
            remove_armed: None,
            renaming: None,
            latency_edit: None,
            button_scroll: HashMap::new(),
            app_drag: None,
            drop_hover: None,
            drag_cursor: None,
            app_volume_drag: None,
            expanded_apps: Default::default(),
        };
        app.autostart = autostart::enabled();

        // `--minimized` (Autostart): mit Symbol im Infobereich gar kein
        // Fenster, sonst minimiert öffnen.
        let minimized = START_MINIMIZED.load(std::sync::atomic::Ordering::Relaxed);
        if app.window_prefs.tray {
            crate::services::tray::start(!minimized, app.window_prefs.tray_icon);
            app.tray = crate::services::tray::TrayStatus::Starting;
        }
        let task = if minimized && app.window_prefs.tray {
            app.start_hidden = Some(Instant::now());
            Task::none()
        } else {
            app.minimize_on_open = minimized;
            app.open_window()
        };
        (app, task)
    }

    /// Fenster öffnen: beim Start in der Startgröße, nach dem Verstecken in
    /// der zuletzt benutzten Größe.
    fn open_window(&mut self) -> Task<Message> {
        if self.window_id.is_some() {
            return Task::none();
        }
        let size = self.window_size.or(STARTUP_WINDOW.get().copied()).unwrap_or(strip_rack::MIN_WINDOW_SIZE);
        let min = if self.view_buses.is_empty() {
            STARTUP_MIN_SIZE.get().copied().unwrap_or(strip_rack::MIN_WINDOW_SIZE)
        } else {
            strip_rack::min_window_size(self.window_prefs.density(), self.view_buses.len())
        };
        // Beim Öffnen rechnet iced nur mit dem Systemfaktor; die eigene
        // Skalierung (BUG-048) kommt hier dazu.
        let k = self.window_prefs.scale();
        let (size, min) = (Size::new(size.width * k, size.height * k), Size::new(min.width * k, min.height * k));
        // Gemerkte Position, falls noch sichtbar; sonst eine vergleichbare.
        let position = if crate::services::window_position::supported() {
            use crate::services::window_position as wp;
            wp::place(self.window_prefs.position, size, &wp::monitors())
        } else {
            None
        };
        let (id, task) = iced::window::open(window_settings(size, min, position));
        self.window_id = Some(id);
        self.skip_taskbar_applied = false;
        task.map(Message::WindowOpened)
    }

    /// Fenster in den Infobereich: nur, wenn das Symbol wirklich da ist.
    fn hide_window(&mut self) -> Task<Message> {
        if !self.tray.is_ready() {
            return Task::none();
        }
        match self.window_id.take() {
            Some(id) => {
                crate::services::tray::set_window_open(false);
                iced::window::close(id)
            }
            None => Task::none(),
        }
    }

    /// Fenster zeigen: versteckt → neu öffnen, minimiert → hervorholen.
    fn show_window(&mut self) -> Task<Message> {
        match self.window_id {
            Some(id) => Task::batch([iced::window::minimize(id, false), iced::window::gain_focus(id)]),
            None => self.open_window(),
        }
    }

    /// Effekt-Umschalter öffnen, oder nach vorn holen, wenn er offen ist.
    fn open_switcher(&mut self) -> Task<Message> {
        use crate::components::fx_switcher;
        if let Some(id) = self.switcher_id {
            return Task::batch([iced::window::minimize(id, false), iced::window::gain_focus(id)]);
        }
        self.switcher_error = None;
        let size = fx_switcher::window_size(self.strips.len(), self.switcher_preset_count());
        let (id, task) = iced::window::open(iced::window::Settings {
            size,
            min_size: Some(Size::new(300.0, 200.0)),
            resizable: true,
            // Ein gewöhnliches Fenster mit der Titelleiste des Systems.
            decorations: true,
            exit_on_close_request: false,
            platform_specific: iced::window::settings::PlatformSpecific {
                application_id: "jammeeter".into(),
                ..Default::default()
            },
            ..Default::default()
        });
        self.switcher_id = Some(id);
        self.switcher_size = Some(size);
        task.map(|_| Message::SwitcherOpened)
    }

    /// Presets, die der Umschalter zeigt.
    fn switcher_preset_count(&self) -> usize {
        self.fx_presets.iter().filter(|p| !self.fx_presets_hidden.contains(p)).count()
    }

    /// Kommen Kanäle oder Presets dazu (oder fallen weg), passt der
    /// Umschalter seine Größe an; sonst bleibt eine vom Nutzer gezogene.
    fn fit_switcher(&mut self) -> Task<Message> {
        let Some(id) = self.switcher_id else { return Task::none() };
        let size = crate::components::fx_switcher::window_size(self.strips.len(), self.switcher_preset_count());
        if self.switcher_size == Some(size) {
            return Task::none();
        }
        self.switcher_size = Some(size);
        iced::window::resize(id, size)
    }

    fn update_switcher(&mut self, msg: crate::components::fx_switcher::SwitcherMsg) {
        use crate::components::fx_switcher::SwitcherMsg;
        match msg {
            SwitcherMsg::Load(id, name) => {
                let Some(strip) = self.strips.iter_mut().find(|s| s.id == id) else { return };
                strip.fx_preset = Some(name.clone());
                self.switcher_error = None;
                // Ist das FX-Fenster dieses Kanals offen: seine Auswahl gilt
                // dem alten Plugin (wie beim Laden im FX-Fenster).
                if matches!(&self.panel, Some(Panel::Fx(p)) if *p == id.to_string()) {
                    self.fx_selected = None;
                }
                engine::send(EngineCommand::LoadFxPreset { strip: id, name });
            }
            SwitcherMsg::ToggleBypass(id) => {
                let Some(strip) = self.strips.iter_mut().find(|s| s.id == id) else { return };
                strip.fx_bypass = !strip.fx_bypass;
                engine::send(EngineCommand::SetFxBypass { strip: id, bypass: strip.fx_bypass });
            }
        }
        self.rebuild_view_data();
    }

    /// Fenstertitel: Hauptfenster „JAMMeeter“, der Umschalter mit Zusatz.
    pub fn title(&self, id: Id) -> String {
        if self.switcher_id == Some(id) {
            tr!("JAMMeeter – Effect switcher").to_string()
        } else {
            "JAMMeeter".to_string()
        }
    }

    /// X-Knopf, Alt+F4, Schließen aus der Taskleiste.
    fn request_close(&mut self) -> Task<Message> {
        if self.window_prefs.wants_close_to_tray() && self.tray.is_ready() {
            self.hide_window()
        } else {
            self.quit()
        }
    }

    /// `window.json` schreiben; zur Position den Bildschirm eintragen, auf dem
    /// das Fenster liegt (Maßstab, falls er später fehlt).
    fn save_window_prefs(&mut self) {
        use crate::services::window_position as wp;
        if let (Some(pos), Some(size)) = (self.window_prefs.position, self.window_size) {
            self.window_prefs.position = Some(pos.with_screen(size, &wp::monitors()));
        }
        crate::services::window_prefs::save(&self.window_prefs);
    }

    /// Programm beenden (main.rs fährt danach die Engine herunter).
    fn quit(&mut self) -> Task<Message> {
        if self.window_prefs_dirty.take().is_some() {
            self.save_window_prefs();
        }
        crate::services::tray::stop();
        iced::exit()
    }

    /// „In der Fensterliste verstecken“ auf das offene Fenster anwenden, wenn
    /// es sich geändert hat (nur X11/XWayland, sonst eine Warnung im Log).
    fn sync_skip_taskbar(&mut self) -> Task<Message> {
        let want = self.window_prefs.wants_skip_taskbar() && self.tray.is_ready();
        let Some(id) = self.window_id else { return Task::none() };
        if want == self.skip_taskbar_applied {
            return Task::none();
        }
        self.skip_taskbar_applied = want;
        iced::window::run(id, move |w| {
            use raw_window_handle::RawWindowHandle;
            let xid = match w.window_handle().map(|h| h.as_raw()) {
                Ok(RawWindowHandle::Xlib(h)) => Some(h.window as u32),
                Ok(RawWindowHandle::Xcb(h)) => Some(h.window.get()),
                _ => None,
            };
            match xid {
                Some(xid) => crate::services::x11_taskbar::set_skip_taskbar(xid, want),
                None => Err(tr!("the window runs under Wayland (takes effect after a restart)").into()),
            }
        })
        .map(Message::SkipTaskbarApplied)
    }

    fn update_ui_settings(&mut self, msg: ui_settings::UiMsg) -> Task<Message> {
        use crate::services::tray;
        match msg {
            ui_settings::UiMsg::Tray(on) => {
                self.window_prefs.tray = on;
                if on {
                    tray::start(self.window_id.is_some(), self.window_prefs.tray_icon);
                    self.tray = tray::TrayStatus::Starting;
                } else {
                    tray::stop();
                    self.tray = tray::TrayStatus::Off;
                }
            }
            ui_settings::UiMsg::Autostart(on) => {
                // Eigene Datei (services::autostart), nicht window.json.
                self.autostart = on;
                autostart::set(on);
                return Task::none();
            }
            ui_settings::UiMsg::SkipTaskbar(on) => self.window_prefs.skip_taskbar = on,
            ui_settings::UiMsg::CloseToTray(on) => self.window_prefs.close_to_tray = on,
            ui_settings::UiMsg::Icon(style) => {
                self.window_prefs.tray_icon = style;
                tray::set_style(style);
            }
            ui_settings::UiMsg::Scale(choice) => {
                // Gleicher Inhalt im neuen Maßstab: die Größe in App-Einheiten
                // erst im nächsten Takt setzen, wenn iced den Faktor übernommen
                // hat (BUG-048).
                self.window_prefs.ui_scale = choice.factor();
                self.rescale_to = self.window_size;
            }
            ui_settings::UiMsg::Language(choice) => {
                self.window_prefs.language = choice.setting().to_string();
                lm_i18n::set(lm_i18n::resolve(&self.window_prefs.language));
                crate::theme::invalidate_caches();
                tray::refresh_texts();
                self.rebuild_view_data();
            }
        }
        self.save_window_prefs();
        self.sync_skip_taskbar()
    }

    /// Stand des Symbols nachführen (33-ms-Takt). Ohne Symbol darf das Fenster
    /// nie versteckt bleiben.
    fn tray_tick(&mut self, now: Instant) -> Task<Message> {
        use crate::services::tray::{self, TrayStatus};
        let status = tray::status();
        if !self.window_prefs.tray {
            // Eine noch laufende Anmeldung kam nach dem Ausschalten an.
            if status != TrayStatus::Off {
                tray::stop();
            }
            self.tray = TrayStatus::Off;
        } else if status != self.tray {
            tracing::info!("tray: {status:?}");
            self.tray = status;
        }
        if self.skip_taskbar_resend.is_some_and(|t| now >= t) {
            self.skip_taskbar_resend = None;
            if self.skip_taskbar_applied {
                self.skip_taskbar_applied = false;
            }
        }
        let mut tasks = vec![self.sync_skip_taskbar()];
        if self.window_id.is_none() {
            let waiting = self.start_hidden.is_some_and(|t| now.duration_since(t) < Duration::from_secs(5));
            let open = match &self.tray {
                TrayStatus::Ready => false,
                TrayStatus::Starting => !waiting,
                TrayStatus::Off | TrayStatus::Failed(_) => true,
            };
            if open {
                tracing::warn!("kein Symbol im Infobereich ({:?}): Fenster wird geöffnet", self.tray);
                self.start_hidden = None;
                tasks.push(self.open_window());
            }
        } else {
            self.start_hidden = None;
        }
        Task::batch(tasks)
    }

    /// 33-ms-Takt für die Meter-Ballistik plus Engine-Events.
    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            iced::time::every(Duration::from_millis(33)).map(Message::Tick),
            // Größe und Position kommen beim Ziehen in dichter Folge; jede
            // Nachricht baut die ganze Oberfläche neu auf (5–10 ms je Schritt
            // gemessen). Sie werden nur gemerkt und im Takt verarbeitet,
            // dazwischen legt iced das Fenster nur neu aus.
            iced::event::listen_with(|event, _status, id| match event {
                iced::event::Event::Window(event @ (iced::window::Event::Resized(_) | iced::window::Event::Moved(_))) => {
                    defer_window_event(id, event);
                    None
                }
                iced::event::Event::Window(event) => Some(Message::WindowEvent(id, event)),
                _ => None,
            }),
            Subscription::run(tray_stream)
                .filter_map(|event: Result<crate::services::tray::TrayEvent, tokio_stream::wrappers::errors::BroadcastStreamRecvError>| event.ok())
                .map(Message::Tray),
            Subscription::run(engine_stream)
                .filter_map(|event: Result<EngineEvent, tokio_stream::wrappers::errors::BroadcastStreamRecvError>| event.ok())
                .map(Message::Engine),
            iced::event::listen_with(|event, _id, _mods| {
                if let iced::event::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key,
                    ..
                }) = event
                {
                    if key == Key::Named(key::Named::Escape) {
                        return Some(Message::Escape);
                    }
                }
                None
            }),
        ];
        // Nur während ein Programm gezogen wird: Mausbewegung und Loslassen.
        if self.app_drag.is_some() {
            subs.push(iced::event::listen_with(|event, _status, _id| match event {
                iced::event::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => Some(Message::DragMoved(position)),
                iced::event::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => {
                    Some(Message::DragReleased)
                }
                _ => None,
            }));
        }
        // FX-Kette: Loslassen irgendwo im Fenster legt ab oder bricht ab.
        if self.fx_drag.is_some() {
            subs.push(iced::event::listen_with(|event, _status, _id| match event {
                iced::event::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => Some(Message::FxDragReleased),
                _ => None,
            }));
        }
        Subscription::batch(subs)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TopBar(message) => self.update_top_bar(message),

            // Umbenennen von Kanälen und Bussen: ein gemeinsames Namensfeld,
            // `renaming.0` ist die Kanal-Id („1“) oder die Bus-Id („A1“).
            Message::Rack(
                RackMessage::InputStrip(InputStripMessage::Header(strip_id, StripHeaderMessage::RenameStart))
                | RackMessage::BusStrip(BusStripMessage::Header(strip_id, StripHeaderMessage::RenameStart)),
            ) => {
                let Some(current) = self.label_of(&strip_id) else {
                    return Task::none();
                };
                self.remove_armed = None;
                self.renaming = Some((strip_id, current));
                self.rebuild_view_data();
                let id = crate::components::strip_header::RENAME_INPUT_ID;
                Task::batch([iced::widget::operation::focus(id), iced::widget::operation::select_all(id)])
            }

            Message::Rack(
                RackMessage::InputStrip(InputStripMessage::Header(_, StripHeaderMessage::RenameInput(value)))
                | RackMessage::BusStrip(BusStripMessage::Header(_, StripHeaderMessage::RenameInput(value))),
            ) => {
                if let Some((_, text)) = self.renaming.as_mut() {
                    *text = value;
                }
                Task::none()
            }

            Message::Rack(
                RackMessage::InputStrip(InputStripMessage::Header(_, StripHeaderMessage::RenameSubmit))
                | RackMessage::BusStrip(BusStripMessage::Header(_, StripHeaderMessage::RenameSubmit)),
            ) => {
                if let Some((strip_id, label)) = self.renaming.take() {
                    let label = label.trim().to_owned();
                    if let Some(strip) = self.strips.iter_mut().find(|s| s.id.to_string() == strip_id) {
                        if !label.is_empty() && strip.label != label {
                            strip.label = label.clone();
                            engine::send(EngineCommand::SetStripLabel { strip: strip.id, label });
                        }
                    } else if let Some(bus) = parse_bus(&strip_id).and_then(|id| self.bus_mut(id)) {
                        if !label.is_empty() && bus.label != label {
                            bus.label = label.clone();
                            engine::send(EngineCommand::SetBusLabel { bus: bus.id, label });
                        }
                    }
                    self.rebuild_view_data();
                }
                Task::none()
            }

            Message::Rack(RackMessage::InputStrip(InputStripMessage::AppDragStart { strip_id, name, streams, remember })) => {
                self.app_drag = Some(AppDrag { from: strip_id, name, streams, remember });
                self.drop_hover = None;
                self.drag_cursor = None;
                self.rebuild_view_data();
                Task::none()
            }

            Message::Rack(RackMessage::InputStrip(InputStripMessage::AppToggleExpand { strip_id, name })) => {
                let key = (strip_id, name);
                if !self.expanded_apps.remove(&key) {
                    self.expanded_apps.insert(key);
                }
                self.rebuild_view_data();
                Task::none()
            }

            Message::Rack(RackMessage::InputStrip(InputStripMessage::AppVolume { strip_id, streams, percent })) => {
                let volume = crate::state::mixer::percent_to_volume(percent);
                engine::send(EngineCommand::SetStreamVolume { streams: streams.clone(), volume });
                self.app_volume_drag = Some((strip_id, streams, volume));
                self.rebuild_view_data();
                Task::none()
            }

            Message::Rack(RackMessage::InputStrip(InputStripMessage::AppVolumeReleased)) => {
                // Letzten Wert lokal behalten, bis die Engine ihn bestätigt.
                if let Some((sid, streams, v)) = self.app_volume_drag.take() {
                    if let Some(s) = self.strips.iter_mut().find(|s| s.id.to_string() == sid) {
                        for app in &mut s.apps {
                            if app.streams == streams {
                                app.volume = Some(v);
                                app.details.iter_mut().for_each(|d| d.volume = Some(v));
                            }
                            for d in app.details.iter_mut().filter(|d| streams == [d.id]) {
                                d.volume = Some(v);
                            }
                        }
                    }
                }
                self.rebuild_view_data();
                Task::none()
            }

            Message::Rack(RackMessage::DropEnter(strip_id)) => {
                self.drop_hover = Some(strip_id);
                Task::none()
            }

            Message::Rack(RackMessage::DropLeave(strip_id)) => {
                if self.drop_hover.as_deref() == Some(strip_id.as_str()) {
                    self.drop_hover = None;
                }
                Task::none()
            }

            Message::DragMoved(position) => {
                if self.app_drag.is_some() {
                    self.drag_cursor = Some(position);
                }
                Task::none()
            }

            Message::FxDragReleased => {
                // Erst jetzt wird verschoben (BUG-042); außerhalb der Liste
                // oder an der alten Stelle: nichts.
                if let Some((item, Some(to))) = self.fx_drag.take() {
                    self.update_fx_panel(FxPanelMsg::Move(item, to));
                }
                Task::none()
            }

            Message::DragReleased => {
                if let Some(drag) = self.app_drag.take() {
                    match self.drop_hover.take() {
                        Some(target) if target != drag.from => {
                            if let Ok(strip) = target.parse() {
                                engine::send(EngineCommand::MoveStreams {
                                    streams: drag.streams,
                                    strip,
                                    remember: drag.remember,
                                });
                            }
                        }
                        _ => {}
                    }
                }
                self.drag_cursor = None;
                self.rebuild_view_data();
                Task::none()
            }

            Message::Rack(message) => {
                match message {
                    RackMessage::InputStrip(message) => {
                        let was_fx = matches!(self.panel, Some(Panel::Fx(_)));
                        self.update_input(message);
                        if !was_fx && matches!(self.panel, Some(Panel::Fx(_))) && self.fx_browsing {
                            self.rebuild_view_data();
                            return iced::widget::operation::focus(fxpanel::SEARCH_ID);
                        }
                    }
                    RackMessage::BusStrip(BusStripMessage::OpenNet) => {
                        self.settings_tab = SettingsTab::Network;
                        return self.update_top_bar(TopBarMessage::OpenSettings);
                    }
                    RackMessage::BusStrip(message) => self.update_bus(message),
                    // Ziehen wird oben behandelt.
                    RackMessage::DropEnter(_) | RackMessage::DropLeave(_) => {}
                    RackMessage::AddStrip(kind) => {
                        self.remove_armed = None;
                        let kind = if kind == "hardware" { StripKind::Hardware } else { StripKind::Virtual };
                        engine::send(EngineCommand::AddStrip { kind });
                    }
                    RackMessage::AddBus(kind) => {
                        self.remove_armed = None;
                        engine::send(EngineCommand::AddBus { kind });
                    }
                }
                // Optimistische UI: lokal geänderte Werte sofort ins View-Data
                // übernehmen; die Engine sendet für Gain/Parameter keinen State.
                self.rebuild_view_data();
                Task::none()
            }

            // Die Panels ändern dieselben Strip-Daten wie der Rack (EQ/Gate/Comp
            // an/aus, Schwellen). Ohne Neuaufbau zeigen die Strips veraltete
            // Werte, weil die Engine für Parameter keinen State sendet (BUG-013).
            Message::EqPanel(message) => {
                let task = self.update_eq_panel(message);
                self.rebuild_view_data();
                task
            }

            Message::DynPanel(message) => {
                let task = self.update_dyn_panel(message);
                self.rebuild_view_data();
                task
            }

            Message::UpmixPanel(message) => {
                self.update_upmix_panel(message);
                self.rebuild_view_data();
                Task::none()
            }

            Message::SettingsDialog(message) => {
                match message {
                    settings_dialog::DialogMsg::Tab(tab) => {
                        if tab == SettingsTab::Themes && self.settings_tab != tab {
                            crate::theme::reload_user();
                            self.theme_note = None;
                        }
                        self.settings_tab = tab;
                    }
                    settings_dialog::DialogMsg::Close => self.panel = None,
                }
                Task::none()
            }

            Message::Theme(msg) => {
                use crate::theme::user;
                match msg {
                    theme_settings::ThemeMsg::Select(id) => {
                        let id = crate::theme::select(&id);
                        if self.window_prefs.theme != id {
                            self.window_prefs.theme = id;
                            self.save_window_prefs();
                        }
                    }
                    theme_settings::ThemeMsg::Reload => {
                        crate::theme::reload_user();
                        self.theme_note = Some(tr!("{count} user themes read", count = crate::theme::user_themes().len()));
                    }
                    theme_settings::ThemeMsg::Restore => {
                        self.theme_note = Some(match user::restore_bundled(&user::dir()) {
                            Ok(files) if files.is_empty() => tr!("All example themes are there.").to_string(),
                            Ok(files) => tr!("Example themes restored: {files}", files = files.join(", ")),
                            Err(e) => tr!("Restoring the example themes failed: {error}", error = e),
                        });
                        crate::theme::reload_user();
                    }
                    theme_settings::ThemeMsg::Export => {
                        let dir = user::dir();
                        let id = crate::theme::current_id();
                        let base = if crate::theme::presets::by_id(&id).is_some() { id.clone() } else { crate::theme::DEFAULT_ID.into() };
                        let name = tr!("{name} (own)", name = crate::theme::current_name());
                        let path = user::free_path(&dir, &name);
                        let res = std::fs::create_dir_all(&dir)
                            .and_then(|_| std::fs::write(&path, user::export(&name, &base, crate::theme::t(), crate::theme::shapes_for(0), [crate::theme::shapes_for(1), crate::theme::shapes_for(2)], crate::theme::images(), crate::theme::buttons())));
                        self.theme_note = Some(match res {
                            Ok(()) => tr!("Saved: {path}", path = path.display()),
                            Err(e) => tr!("Export failed: {path}: {error}", path = path.display(), error = e),
                        });
                        crate::theme::reload_user();
                    }
                    theme_settings::ThemeMsg::OpenFolder => {
                        let dir = user::dir();
                        let res = std::fs::create_dir_all(&dir)
                            .and_then(|_| std::process::Command::new("xdg-open").arg(&dir).spawn().map(drop));
                        self.theme_note = match res {
                            Ok(()) => None,
                            Err(e) => Some(tr!("Cannot open folder {path}: {error}", path = dir.display(), error = e)),
                        };
                    }
                }
                // Kanalbreiten kommen aus dem Theme: Fenster anpassen (nur wenn
                // sich die Zielgröße ändert, sonst nichts).
                self.resize_window()
            }

            Message::About(about_settings::AboutMsg::Open(doc)) => {
                self.about_note = Some(match about_settings::open(doc) {
                    Ok(path) => tr!("Opened: {path}", path = path.display()),
                    Err(e) => tr!("Opening failed: {error}", error = e),
                });
                Task::none()
            }

            Message::Network(message) => {
                if matches!(message, network_settings::NetMsg::DismissError) {
                    self.network_error = None;
                    return Task::none();
                }
                match network_settings::update(&mut self.network_drafts, self.network_enabled, &self.network, message) {
                    Ok(Some(cmd)) => {
                        self.network_error = None;
                        engine::send(cmd);
                    }
                    Ok(None) => {}
                    Err(e) => self.network_error = Some(e),
                }
                Task::none()
            }

            Message::FxPanel(message) => {
                let browsing = self.fx_browsing;
                self.update_fx_panel(message);
                self.rebuild_view_data();
                if !browsing && self.fx_browsing {
                    return iced::widget::operation::focus(fxpanel::SEARCH_ID);
                }
                if std::mem::take(&mut self.fx_preset_focus) {
                    let id = fxpanel::presets::NAME_ID;
                    return Task::batch([iced::widget::operation::focus(id), iced::widget::operation::select_all(id)]);
                }
                Task::none()
            }

            Message::AudioSettings(message) => self.update_audio_settings(message),

            Message::AudioEnvLoaded(result) => {
                match result {
                    Ok(env) => {
                        self.audio_settings.error = None;
                        self.audio_settings.sync_from_state(env);
                    }
                    Err(error) => {
                        self.audio_settings.env = None;
                        self.audio_settings.error = Some(error);
                    }
                }
                Task::none()
            }

            Message::AudioServicesLoaded(status) => {
                self.audio_settings.services = Some(status);
                Task::none()
            }

            Message::AudioApplied(result) => {
                self.audio_settings.busy = false;
                match result {
                    Ok(status) => {
                        self.audio_settings.editing = false;
                        self.audio_settings.error = None;
                        self.audio_settings.status = Some(status);
                    }
                    Err(error) => {
                        self.audio_settings.status = None;
                        self.audio_settings.error = Some(error);
                    }
                }
                // Wirksame Werte neu lesen (bestätigt bzw. korrigiert den Entwurf).
                load_audio_env()
            }

            Message::DismissSafeMode => {
                self.plugins_safe_mode = false;
                engine::send(EngineCommand::DismissPluginsSafeMode);
                Task::none()
            }
            Message::ProfileMenu(msg) => {
                let Some(menu) = &mut self.profile_menu else { return Task::none() };
                let out = menu.update(msg, &self.top_bar.profile_name);
                if out.close {
                    self.profile_menu = None;
                }
                if let Some(cmd) = out.command {
                    engine::send(cmd);
                }
                if out.focus {
                    let id = profile_menu::NAME_ID;
                    return Task::batch([iced::widget::operation::focus(id), iced::widget::operation::select_all(id)]);
                }
                Task::none()
            }
            Message::Escape => {
                if self.profile_menu.take().is_some() {
                    return Task::none();
                }
                if self.fx_drag.take().is_some() {
                    return Task::none();
                }
                if self.app_drag.take().is_some() {
                    self.drop_hover = None;
                    self.drag_cursor = None;
                    self.rebuild_view_data();
                    return Task::none();
                }
                if self.renaming.take().is_some()
                    || self.remove_armed.take().is_some()
                    || self.latency_edit.take().is_some()
                {
                    self.rebuild_view_data();
                    return Task::none();
                }
                // Lernmodus: erst das wartende Ziel, dann den Modus beenden.
                if self.panel.is_none() && self.midi_learning {
                    if self.midi_waiting.is_some() {
                        self.midi_waiting = None;
                        engine::send(EngineCommand::MidiLearn { target: None });
                    } else {
                        self.stop_midi_learn(true);
                    }
                    return Task::none();
                }
                self.panel = None;
                Task::none()
            }

            Message::Plugins(message) => {
                engine::send(plugin_settings::command(&message));
                Task::none()
            }
            Message::Midi(message) => {
                if let Some(cmd) = midi_settings::command(&self.midi, &message) {
                    engine::send(cmd);
                }
                match message {
                    midi_settings::MidiMsg::ClearAll => self.midi_clear_armed = true,
                    midi_settings::MidiMsg::ClearAllConfirm | midi_settings::MidiMsg::ClearAllCancel => self.midi_clear_armed = false,
                    midi_settings::MidiMsg::DismissError => self.midi_error = None,
                    midi_settings::MidiMsg::Enable(_) => self.midi_error = None,
                    _ => {}
                }
                Task::none()
            }

            Message::Engine(event) => {
                match event {
                    EngineEvent::State(state) => {
                        let profile_changed = state.profile_name != self.top_bar.profile_name;
                        // Anderes Profil: Kanal-Fenster gehören zum alten (Kanal-IDs).
                        if profile_changed
                            && matches!(self.panel, Some(Panel::Eq(_) | Panel::Dyn(_) | Panel::Fx(_) | Panel::Upmix(_)))
                        {
                            self.panel = None;
                            self.fx_selected = None;
                        }
                        if let Some(menu) = &mut self.profile_menu {
                            menu.on_state();
                        }
                        self.fx_preset_menu.on_state();
                        self.profiles = state.profiles;
                        self.fx_presets = state.fx_presets;
                        self.fx_presets_hidden = state.fx_presets_hidden;
                        // Andere Kanal-/Busfolge: wartende Pegel-Frames gehören zur alten.
                        let old = (self.strips.iter().map(|s| s.id).collect::<Vec<_>>(), self.buses.iter().map(|b| b.id).collect::<Vec<_>>());
                        let new = (state.strips.iter().map(|s| s.id).collect::<Vec<_>>(), state.buses.iter().map(|b| b.id).collect::<Vec<_>>());
                        if old != new {
                            engine::take_meter_frames();
                        }
                        self.strips = state.strips;
                        self.buses = state.buses;
                        self.devices = state.devices;
                        self.top_bar.profile_name = state.profile_name;
                        self.top_bar.take_default_output = state.take_default_output;
                        self.can_edit_strips = state.can_edit_strips;
                        self.plugins_safe_mode = state.plugins_safe_mode;
                        self.plugin_formats = state.plugin_formats;
                        self.plugin_scanning = state.plugin_scanning;
                        self.plugin_blocked = state.plugin_blocked;
                        self.network_enabled = state.network_enabled;
                        self.network = state.network;
                        self.network_status = state.network_status;
                        self.network_drafts.retain(&self.network);
                        self.midi_enabled = state.midi_enabled;
                        self.midi = state.midi;
                        self.midi_devices = state.midi_devices;
                        if self.midi.bindings.is_empty() {
                            self.midi_clear_armed = false;
                        }
                        // MIDI aus oder anderes Profil: Lernen endet (die Engine
                        // vergisst ein wartendes Ziel beim Profilwechsel selbst).
                        if !self.midi_enabled || profile_changed {
                            self.stop_midi_learn(!self.midi_enabled);
                        }
                        self.top_bar.midi_learn = self.midi_enabled.then_some(self.midi_learning);
                        // Entfernte Plugins/Kanäle: ihre Fenster schließt die Engine.
                        let strips = &self.strips;
                        self.fx_ui_open.retain(|(st, sl)| {
                            strips.iter().any(|s| s.id == *st && s.plugins.iter().any(|p| p.slot_id == *sl))
                        });
                        if let Some(Panel::Fx(id)) = &self.panel {
                            let slots = self.strips.iter().find(|s| &s.id.to_string() == id).map(|s| &s.plugins);
                            if std::mem::take(&mut self.fx_pending_select) {
                                self.fx_selected = slots.and_then(|v| v.last()).map(|p| p.slot_id);
                            } else if self.fx_selected.is_some_and(|sel| !slots.is_some_and(|v| v.iter().any(|p| p.slot_id == sel))) {
                                self.fx_selected = slots.and_then(|v| v.first()).map(|p| p.slot_id);
                            }
                        }
                        // Kanal oder Bus, der auf „entfernen?“ wartete, ist weg.
                        if self.remove_armed.as_ref().is_some_and(|id| self.label_of(id).is_none()) {
                            self.remove_armed = None;
                        }
                        if self.renaming.as_ref().is_some_and(|(id, _)| self.label_of(id).is_none()) {
                            self.renaming = None;
                        }

                        self.rebuild_view_data();

                        for strip in &self.strips {
                            let key = strip.id.to_string();
                            self.pads.entry(key).or_insert_with(|| pad_from_eq(strip));
                        }

                        self.rebuild_snapshots();
                        Task::batch([self.resize_window(), self.fit_switcher()])
                    }

                    // Kommt nicht mehr als Nachricht: `engine::take_meter_frames` im Tick.
                    EngineEvent::Meters(frame) => {
                        self.ingest_engine_frame(&frame);
                        Task::none()
                    }

                    EngineEvent::Spectrum(frame) => {
                        let id = frame.strip.to_string();
                        match &mut self.spectrum {
                            Some((sid, view)) if *sid == id => {
                                smooth_spectrum(&mut view.pre, &frame.pre);
                                smooth_spectrum(&mut view.post, &frame.post);
                            }
                            _ => self.spectrum = Some((id, SpectrumView { pre: frame.pre, post: frame.post })),
                        }
                        Task::none()
                    }

                    EngineEvent::Dynamics(frame) => {
                        let id = frame.strip.to_string();
                        if self.dyn_history.as_ref().is_none_or(|(sid, _)| *sid != id) {
                            self.dyn_history = Some((id, Default::default()));
                        }
                        if let Some((_, h)) = &mut self.dyn_history {
                            if h.len() == dynpanel::HISTORY_LEN {
                                h.pop_front();
                            }
                            h.push_back(dynpanel::DynLevels { input: frame.input_db, gate: frame.gate_db, comp_in: frame.comp_in_db, output: frame.output_db });
                        }
                        Task::none()
                    }
                    EngineEvent::PluginLoad(loads) => {
                        self.plugin_latency = loads.iter().map(|l| ((l.strip, l.slot), l.latency_ms)).collect();
                        self.plugin_load = loads.into_iter().map(|l| ((l.strip, l.slot), l.load)).collect();
                        Task::none()
                    }
                    EngineEvent::ProfileError { message } => {
                        self.profile_menu.get_or_insert_with(ProfileMenu::default).on_error(message);
                        Task::none()
                    }
                    EngineEvent::FxPresetError { message } => {
                        if self.switcher_id.is_some() {
                            self.switcher_error = Some(message.clone());
                        }
                        self.fx_preset_menu.on_error(message);
                        Task::none()
                    }
                    EngineEvent::PluginCatalog(catalog) => {
                        self.plugin_catalog = catalog;
                        Task::none()
                    }
                    EngineEvent::PluginError { message, .. } => {
                        self.plugin_error = Some(message);
                        Task::none()
                    }
                    EngineEvent::ExternalLatency { strip, slot, .. } => {
                        // Der Wert kommt mit dem State; ein Fehler als PluginError.
                        if self.fx_ext_measuring == Some((strip, slot)) {
                            self.fx_ext_measuring = None;
                        }
                        Task::none()
                    }
                    EngineEvent::NetworkError { message } => {
                        tracing::warn!("network: {message}");
                        self.network_error = Some(message);
                        Task::none()
                    }
                    EngineEvent::PluginParam { strip, slot, symbol, value } => {
                        if let Some(p) = self
                            .strips
                            .iter_mut()
                            .find(|s| s.id == strip)
                            .and_then(|s| s.plugins.iter_mut().find(|p| p.slot_id == slot))
                        {
                            p.params.insert(symbol, value);
                        }
                        Task::none()
                    }
                    EngineEvent::PluginUi { strip, slot, open } => {
                        if open {
                            self.fx_ui_open.insert((strip, slot));
                        } else {
                            self.fx_ui_open.remove(&(strip, slot));
                        }
                        Task::none()
                    }
                    // MIDI (docs/PlanMidiLearn.md): die Engine hat den Wert schon
                    // gesetzt; Fader und Knöpfe ziehen nach. Lernmodus und Anzeige
                    // folgen in Phase 3; der `State` danach bringt die Verknüpfung.
                    EngineEvent::MidiControl { target, value } => {
                        if self.apply_midi_control(target, value) {
                            self.rebuild_view_data();
                        }
                        Task::none()
                    }
                    // Gelernt: das Ziel wartet nicht mehr; Marke kommt mit dem `State`.
                    EngineEvent::MidiLearned { binding } => {
                        if self.midi_waiting == Some(binding.target) {
                            self.midi_waiting = None;
                        }
                        Task::none()
                    }
                    EngineEvent::MidiError { message } => {
                        tracing::warn!("MIDI: {message}");
                        self.midi_error = Some(message);
                        Task::none()
                    }
                }
            }

            Message::Tick(now) => {
                let deferred: Vec<Task<Message>> =
                    take_deferred_window_events().into_iter().map(|(id, event)| self.update(Message::WindowEvent(id, event))).collect();
                if !deferred.is_empty() {
                    let tick = self.update(Message::Tick(now));
                    return Task::batch(deferred.into_iter().chain(std::iter::once(tick)));
                }
                // Natives Wayland: neue Sitzungs-ID des Compositors merken.
                if let Some(id) = crate::services::wayland_session::current() {
                    if self.window_prefs.wayland_session.as_deref() != Some(id.as_str()) {
                        tracing::info!("Wayland-Fenstersitzung {id} gespeichert");
                        self.window_prefs.wayland_session = Some(id);
                        self.window_prefs_dirty = Some(now);
                    }
                }
                if self.window_prefs_dirty.is_some_and(|t| now.duration_since(t) > Duration::from_secs(1)) {
                    self.window_prefs_dirty = None;
                    self.save_window_prefs();
                }
                // Analyse nur, solange ein EQ- oder DYN-Fenster offen ist.
                let wanted = match &self.panel {
                    Some(Panel::Eq(id) | Panel::Dyn(id)) => Some(id.clone()),
                    _ => None,
                };
                if wanted != self.analyzer_sent {
                    let strip = wanted.as_deref().and_then(|id| id.parse().ok());
                    engine::send(EngineCommand::SetAnalyzer { strip });
                    if wanted.is_none() {
                        self.spectrum = None;
                    }
                    self.dyn_history = None;
                    self.analyzer_sent = wanted;
                }
                for frame in engine::take_meter_frames() {
                    self.ingest_engine_frame(&frame);
                }
                self.meters.tick(now);
                // Skalierung geändert (BUG-048): dieselbe Inhaltsgröße im neuen
                // Maßstab, Mindestgröße neu (iced rechnet beides mit dem Faktor).
                if let (Some(size), Some(id)) = (self.rescale_to.take(), self.window_id) {
                    self.auto_width_grace = Some(Instant::now() + AUTO_WIDTH_GRACE);
                    let min = strip_rack::min_window_size(self.window_prefs.density(), self.view_buses.len());
                    return Task::batch(vec![
                        iced::window::set_min_size::<Message>(id, Some(min)),
                        iced::window::resize::<Message>(id, size),
                        self.tray_tick(now),
                    ]);
                }
                // Knopfspalten gleiten zu ihrem Ziel.
                for s in self.button_scroll.values_mut() {
                    s.glide();
                }
                self.rebuild_snapshots();
                self.tray_tick(now)
            }

            Message::WindowOpened(id) => {
                tracing::info!("window opened {id:?}");
                self.auto_width_grace = Some(Instant::now() + AUTO_WIDTH_GRACE);
                crate::services::tray::set_window_open(true);
                self.skip_taskbar_resend = Some(Instant::now() + Duration::from_millis(800));
                let mut tasks = vec![self.sync_skip_taskbar(), iced::window::scale_factor(id).map(Message::SystemScale)];
                if std::mem::take(&mut self.minimize_on_open) {
                    tasks.push(iced::window::minimize(id, true));
                }
                Task::batch(tasks)
            }

            Message::Tray(event) => {
                use crate::services::tray::TrayEvent;
                match event {
                    TrayEvent::Toggle if self.window_id.is_some() => self.hide_window(),
                    TrayEvent::Toggle | TrayEvent::Show => self.show_window(),
                    TrayEvent::Hide => self.hide_window(),
                    TrayEvent::Switcher => self.open_switcher(),
                    TrayEvent::Quit => self.quit(),
                }
            }

            Message::SystemScale(scale) => {
                // `Rescaled` kommt erst bei einer Änderung (Anzeige im ⚙).
                if scale.is_finite() && scale > 0.0 {
                    self.window_scale = scale;
                }
                Task::none()
            }

            Message::Ui(msg) => self.update_ui_settings(msg),

            Message::SkipTaskbarApplied(result) => {
                if let Err(e) = result {
                    tracing::warn!("Fensterliste verstecken: {e}");
                }
                Task::none()
            }

            Message::WindowId(id) => {
                // `window::oldest` kann bei verstecktem Hauptfenster den
                // Effekt-Umschalter liefern: der ist nicht das Hauptfenster.
                if id.is_some() && id == self.switcher_id {
                    return Task::none();
                }
                self.window_id = id;
                // Kam der erste Engine-State vor der Fenster-ID, Größe jetzt
                // anpassen (resize_window tut nichts, wenn sie schon passt).
                if id.is_some() && !self.view_strips.is_empty() {
                    self.resize_window()
                } else {
                    Task::none()
                }
            }

            Message::WindowEvent(id, event) if self.switcher_id == Some(id) => {
                match event {
                    iced::window::Event::CloseRequested => return iced::window::close(id),
                    iced::window::Event::Closed => self.switcher_id = None,
                    _ => {}
                }
                Task::none()
            }

            Message::Switcher(msg) => {
                self.update_switcher(msg);
                Task::none()
            }

            Message::SwitcherOpened => Task::none(),

            Message::WindowEvent(id, event) => {
                if self.window_id != Some(id) {
                    return Task::none();
                }
                match event {
                    iced::window::Event::CloseRequested => return self.request_close(),
                    iced::window::Event::Closed => {
                        self.window_id = None;
                        crate::services::tray::set_window_open(false);
                    }
                    iced::window::Event::Moved(point) => {
                        if crate::services::window_position::supported() {
                            let scale = self.window_scale;
                            let pos = crate::services::window_position::SavedPosition { x: point.x, y: point.y, scale, screen: None };
                            if self.window_prefs.position.is_none_or(|p| (p.x, p.y, p.scale) != (pos.x, pos.y, pos.scale)) {
                                self.window_prefs.position = Some(pos);
                                self.window_prefs_dirty = Some(Instant::now());
                            }
                        }
                    }
                    iced::window::Event::Rescaled(scale) => {
                        tracing::info!("window scale factor = {scale}");
                        self.window_scale = scale;
                        self.auto_width_grace = Some(Instant::now() + AUTO_WIDTH_GRACE);
                    }
                    iced::window::Event::Resized(size) => {
                        tracing::info!("window resized to {size:?}");
                        self.window_size = Some(size);
                        if self.window_prefs.auto_width {
                            let ours = self.auto_width_grace.is_some_and(|t| Instant::now() < t);
                            if ours || self.auto_width_expect.is_none() {
                                self.auto_width_expect = Some(size.width);
                            } else if width_dragged(self.auto_width_expect, size.width) {
                                // Maximieren ist kein Ziehen: erst nachfragen.
                                return iced::window::is_maximized(id)
                                    .map(move |max| Message::WindowWidthChanged(size.width, max));
                            }
                        }
                        // Feste Breite: die gezogene Breite gilt auch beim nächsten Start.
                        if !self.window_prefs.auto_width && self.window_prefs.width != Some(size.width) {
                            self.window_prefs.width = Some(size.width);
                            self.window_prefs_dirty = Some(Instant::now());
                        }
                    }
                    _ => {}
                }
                Task::none()
            }

            Message::WindowWidthChanged(width, maximized) => {
                if maximized || !self.window_prefs.auto_width {
                    return Task::none();
                }
                // Vom Nutzer gezogen: automatische Breite aus, diese Breite gilt.
                tracing::info!("window width dragged to {width}: automatic width off");
                self.window_prefs.auto_width = false;
                self.top_bar.auto_width = false;
                self.window_prefs.width = Some(width);
                self.auto_width_expect = None;
                self.save_window_prefs();
                self.window_prefs_dirty = None;
                Task::none()
            }

            Message::ResizeWindow(direction) => match self.window_id {
                Some(id) => iced::window::drag_resize::<Message>(id, direction),
                None => Task::none(),
            },
        }
    }

    pub fn theme(&self) -> Theme {
        theme::mixer_theme()
    }

    /// Ansicht für iced::daemon: der Effekt-Umschalter oder das Hauptfenster.
    pub fn view_window(&self, id: Id) -> Element<'_, Message> {
        if self.switcher_id == Some(id) {
            return crate::components::fx_switcher::view(&self.strips, &self.fx_presets, &self.fx_presets_hidden, self.switcher_error.as_deref())
                .map(Message::Switcher);
        }
        self.view()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let top_bar = top_bar::view(&self.top_bar, self.vban_badge()).map(Message::TopBar);
        let midi_learn = self.midi_learn_view();

        let rack = strip_rack::view(
            &self.view_strips,
            &self.view_buses,
            &self.view_devices,
            &self.bus_ids,
            &self.snapshots,
            &self.pads,
            strip_rack::StripEdit {
                enabled: self.can_edit_strips,
                remove_armed: self.remove_armed.as_deref(),
                renaming: self.renaming.as_ref().map(|(id, text)| (id.as_str(), text.as_str())),
                latency_edit: self.latency_edit.as_ref().map(|(id, text)| (id.as_str(), text.as_str())),
                dragging_from: self.app_drag.as_ref().map(|d| d.from.as_str()),
                density: self.window_prefs.density(),
                bus_remove_armed: self.remove_armed.as_deref(),
                drop_hover: self.drop_hover.as_deref(),
                midi: midi_learn,
                button_scroll: Some(&self.button_scroll),
            },
        )
        .map(Message::Rack);

        // Schmaler als der Inhalt: Rack horizontal scrollen statt abschneiden
        // (BUG-008). Die Höhe folgt dem Fenster (Fader/Meter strecken sich).
        let rack = scrollable(rack)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(6).scroller_width(6),
            ))
            .width(Length::Fill)
            .height(Length::Fill);

        // Ist das Fenster breiter als der Rack, bekommt die Fläche daneben
        // dieselbe Farbe wie der Rack.
        // Unten Platz lassen, damit die Scrollleiste über der unteren
        // Resize-Zone liegt und nicht von ihr verdeckt wird.
        let base: Element<'_, Message> = container(rack)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(iced::Padding {
                bottom: resize_frame::EDGE + 1.0,
                ..iced::Padding::ZERO
            })
            .style(|_theme: &Theme| container::Style {
                background: Some(iced::Background::Color(crate::theme::t().rack_bg)),
                ..container::Style::default()
            })
            .into();

        // Panel als Scrim-Overlay über dem Rack (wie das Original-Modal).
        let overlay: Option<Element<'_, Message>> = match &self.panel {
            Some(Panel::Eq(strip_id)) => {
                let strip = self.strips.iter().find(|s| s.id.to_string() == *strip_id);
                strip.map(|strip| {
                    scrim(
                        eqpanel::view(
                            &strip.eq,
                            &strip.label,
                            self.eq_selected,
                            self.spectrum.as_ref().filter(|(id, _)| id == strip_id).map(|(_, s)| s),
                        )
                            .map(Message::EqPanel),
                    )
                })
            }
            Some(Panel::Dyn(strip_id)) => {
                let strip = self.strips.iter().find(|s| s.id.to_string() == *strip_id);
                strip.map(|strip| {
                    scrim(
                        dynpanel::view(
                            &strip.comp,
                            &strip.gate,
                            &strip.duck,
                            self.strips.iter().filter(|s| s.id != strip.id).map(|s| (s.id, s.label.clone())).collect(),
                            &strip.label,
                            self.dyn_history.as_ref().filter(|(id, _)| id == strip_id).map(|(_, h)| h),
                        )
                            .map(Message::DynPanel),
                    )
                })
            }
            Some(Panel::Fx(strip_id)) => {
                let strip = self.strips.iter().find(|s| s.id.to_string() == *strip_id);
                strip.map(|strip| {
                    scrim(
                        fxpanel::view(fxpanel::FxView {
                            strip_label: &strip.label,
                            strip: strip.id,
                            slots: &strip.plugins,
                            presets_open: self.fx_presets_open,
                            preset_menu: &self.fx_preset_menu,
                            presets: &self.fx_presets,
                            current_preset: strip.fx_preset.as_deref().filter(|n| self.fx_presets.iter().any(|p| p == n)),
                            presets_hidden: &self.fx_presets_hidden,
                            chain: lm_protocol::normalize_chain(&strip.chain, &strip.plugins),
                            built_in_on: [strip.gate.enabled, strip.comp.enabled, strip.eq.enabled],
                            bypass: strip.fx_bypass,
                            catalog: &self.plugin_catalog,
                            selected: self.fx_selected,
                            drag: self.fx_drag,
                            browsing: self.fx_browsing,
                            search: &self.fx_search,
                            filter: self.fx_filter,
                            formats: &self.plugin_formats,
                            param_search: &self.fx_param_search,
                            error: self.plugin_error.as_deref(),
                            ui_open: self
                                .fx_ui_open
                                .iter()
                                .filter(|(s, _)| *s == strip.id)
                                .map(|(_, slot)| *slot)
                                .collect(),
                            load: self
                                .plugin_load
                                .iter()
                                .filter(|((s, _), _)| *s == strip.id)
                                .map(|((_, slot), l)| (*slot, *l))
                                .collect(),
                            latency: self
                                .plugin_latency
                                .iter()
                                .filter(|((s, _), _)| *s == strip.id)
                                .map(|((_, slot), l)| (*slot, *l))
                                .collect(),
                            chain_latency_ms: strip.plugin_latency_ms,
                            program_inputs: self.programs("Audio/Sink"),
                            program_outputs: self.programs("Audio/Source"),
                            measuring: self.fx_ext_measuring.is_some_and(|(s, slot)| s == strip.id && Some(slot) == self.fx_selected),
                            latency_draft: self.fx_ext_latency_draft.as_deref(),
                        })
                        .map(Message::FxPanel),
                    )
                })
            }
            Some(Panel::Upmix(bus_id)) => {
                let bus = self.view_buses.iter().find(|b| b.id == *bus_id);
                bus.map(|bus| {
                    scrim(
                        upmixpanel::view(upmixpanel::UpmixView {
                            bus_id: &bus.id,
                            bus_label: &bus.label,
                            upmix: &bus.upmix,
                            format: &bus.format,
                            meter: self.snapshots.get(bus_id).copied().unwrap_or_default(),
                        })
                        .map(Message::UpmixPanel),
                    )
                })
            }
            Some(Panel::Settings) => {
                let page = match self.settings_tab {
                    SettingsTab::Audio => {
                        let device_count = self
                            .devices
                            .iter()
                            .filter(|d| !d.program && matches!(d.media_class.as_str(), "Audio/Source" | "Audio/Sink"))
                            .count();
                        self.audio_settings.view(device_count).map(Message::AudioSettings)
                    }
                    SettingsTab::Ui => ui_settings::view(ui_settings::UiView {
                        autostart: self.autostart,
                        tray: self.window_prefs.tray,
                        skip_taskbar: self.window_prefs.skip_taskbar,
                        close_to_tray: self.window_prefs.close_to_tray,
                        icon: self.window_prefs.tray_icon,
                        language: ui_settings::LangChoice::from_setting(&self.window_prefs.language),
                        status: &self.tray,
                        skip_needs_restart: std::env::var_os("WAYLAND_DISPLAY").is_some(),
                        scale: ui_settings::ScaleChoice::from_factor(self.window_prefs.scale()),
                        system_scale: self.window_scale,
                    })
                    .map(Message::Ui),
                    SettingsTab::Network => self.network_page(),
                    SettingsTab::Midi => midi_settings::view(midi_settings::MidiView {
                        enabled: self.midi_enabled,
                        config: &self.midi,
                        devices: &self.midi_devices,
                        strips: &self.strips,
                        buses: &self.buses,
                        error: self.midi_error.as_deref(),
                        clear_armed: self.midi_clear_armed,
                    })
                    .map(Message::Midi),
                    SettingsTab::Plugins => plugin_settings::view(plugin_settings::PluginView {
                        formats: &self.plugin_formats,
                        scanning: &self.plugin_scanning,
                        catalog: &self.plugin_catalog,
                        blocked: &self.plugin_blocked,
                    })
                    .map(Message::Plugins),
                    SettingsTab::Themes => theme_settings::view(
                        &crate::theme::current_id(),
                        crate::theme::user_themes(),
                        self.theme_note.clone(),
                    )
                    .map(Message::Theme),
                    SettingsTab::About => about_settings::about_view().map(Message::About),
                    SettingsTab::Licenses => about_settings::licenses_view(self.about_note.clone()).map(Message::About),
                };
                Some(scrim(settings_dialog::view(
                    self.settings_tab,
                    settings_dialog::Badges {
                        network_on: self.network_enabled,
                        network_error: self.network_error.is_some(),
                        midi_error: self.midi_error.is_some(),
                    },
                    page,
                    Message::SettingsDialog,
                )))
            }
            None => None,
        };

        let main: Element<'_, Message> = match overlay {
            Some(overlay) => stack![base, overlay]
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            None => base,
        };



        let window: Element<'_, Message> = container(
            column![top_bar]
                .push(self.plugins_safe_mode.then(|| fxpanel::safe_mode_banner(Message::DismissSafeMode)))
                .push(main)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

        // Profil-Menü unter der Titelleiste; ein Klick daneben schließt es.
        let window: Element<'_, Message> = match &self.profile_menu {
            Some(menu) => stack![
                window,
                iced::widget::mouse_area(iced::widget::space().width(Length::Fill).height(Length::Fill))
                    .on_press(Message::ProfileMenu(ProfileMenuMsg::Close)),
                container(profile_menu::view(menu, &self.profiles, &self.top_bar.profile_name).map(Message::ProfileMenu))
                    .width(Length::Fill)
                    .align_x(Alignment::Center)
                    .padding(iced::Padding { top: 34.0, ..iced::Padding::ZERO }),
            ]
            .into(),
            None => window,
        };

        // Ohne Systemdekoration: eigener Rahmen zum Ziehen an Kanten/Ecken.
        let framed = resize_frame::view(window, Message::ResizeWindow);

        // Beim Ziehen eines Programms folgt ein Vorschau-Chip der Maus.
        match (&self.app_drag, self.drag_cursor) {
            (Some(drag), Some(p)) => {
                let label = if drag.streams.len() > 1 {
                    format!("{} ({})", drag.name, drag.streams.len())
                } else {
                    drag.name.clone()
                };
                let chip = container(crate::theme::text(label).size(10))
                    .padding(iced::Padding::from([2, 6]))
                    .style(crate::components::input_strip::app_chip_style);
                let floating = container(chip).padding(iced::Padding { top: p.y + 10.0, left: p.x + 12.0, ..iced::Padding::ZERO });
                stack![framed, floating].into()
            }
            _ => framed,
        }
    }

    fn update_top_bar(&mut self, message: TopBarMessage) -> Task<Message> {
        match message {
            TopBarMessage::ProfilePressed => {
                self.profile_menu = match self.profile_menu {
                    Some(_) => None,
                    None => Some(ProfileMenu::default()),
                };
                Task::none()
            }

            TopBarMessage::ToggleMidiLearn => {
                if self.midi_learning {
                    self.stop_midi_learn(true);
                } else if self.midi_enabled {
                    self.midi_learning = true;
                    self.midi_blink_epoch = Instant::now();
                    self.top_bar.midi_learn = Some(true);
                }
                Task::none()
            }

            TopBarMessage::ToggleCompact => {
                // Reihum: normal → kompakt → ultrakompakt (BUG-033).
                let from = self.window_prefs.density();
                let to = from.next();
                self.window_prefs.set_density(to);
                self.top_bar.density = to;
                // Formen der Ansicht (`[shape.compact]`/`[shape.ultra]`, BUG-040).
                crate::theme::set_density(to.layer());
                self.save_window_prefs();
                let target = strip_rack::window_size(&self.view_strips, &self.view_buses, to);
                self.window_target = Some(target);
                let Some(id) = self.window_id else { return Task::none() };
                // Höhe um den aus-/eingeblendeten Teil ändern; eine selbst
                // gezogene Höhe bleibt so relativ erhalten. Die Breite folgt den
                // Kanalbreiten der Ansicht, solange ↔ an ist (BUG-040).
                let current = self.window_size.unwrap_or(target);
                let delta = from.height_change(to, self.view_buses.len());
                let min = strip_rack::min_window_size(to, self.view_buses.len());
                let width = if self.window_prefs.auto_width { target.width } else { current.width };
                if self.window_prefs.auto_width {
                    // Eigene Größenänderung: kein Ziehen, ↔ bleibt an.
                    self.auto_width_expect = Some(width);
                    self.auto_width_grace = Some(Instant::now() + AUTO_WIDTH_GRACE);
                }
                let size = Size::new(width, (current.height + delta).max(min.height));
                tracing::info!("view {to:?}: resize to {size:?}");
                Task::batch(vec![
                    iced::window::set_min_size::<Message>(id, Some(min)),
                    iced::window::resize::<Message>(id, size),
                ])
            }

            TopBarMessage::ToggleAutoWidth => {
                let on = !self.window_prefs.auto_width;
                self.window_prefs.auto_width = on;
                self.top_bar.auto_width = on;
                if !on {
                    self.window_prefs.width = self.window_size.map(|s| s.width).or(self.window_prefs.width);
                }
                self.save_window_prefs();
                self.window_prefs_dirty = None;
                if on {
                    // Sofort an den Inhalt anpassen, nicht erst beim nächsten Kanal.
                    self.window_target = None;
                    self.resize_window()
                } else {
                    Task::none()
                }
            }

            TopBarMessage::DragStarted => match self.window_id {
                Some(id) => iced::window::drag::<Message>(id),
                None => Task::none(),
            },

            TopBarMessage::ToggleDefaultOutput => {
                self.top_bar.take_default_output = !self.top_bar.take_default_output;
                engine::send(EngineCommand::SetDefaultOutput {
                    on: self.top_bar.take_default_output,
                });
                Task::none()
            }

            TopBarMessage::OpenNetwork => {
                self.settings_tab = SettingsTab::Network;
                self.update_top_bar(TopBarMessage::OpenSettings)
            }

            TopBarMessage::OpenSettings => {
                // Im früheren Svelte-Frontend ohne Funktion; hier öffnet das Zahnrad den
                // Audio-Settings-Dialog (BUG-006).
                self.panel = Some(Panel::Settings);
                self.audio_settings.editing = false;
                self.audio_settings.error = None;
                self.audio_settings.status = None;
                if self.settings_tab == SettingsTab::Themes {
                    crate::theme::reload_user();
                    self.theme_note = None;
                }
                Task::batch([load_audio_env(), load_audio_services()])
            }

            TopBarMessage::Window(control) => {
                match (self.window_id, control) {
                    (Some(id), WindowControlMessage::Minimize) => {
                        iced::window::minimize::<Message>(id, true)
                    }
                    (Some(id), WindowControlMessage::ToggleMaximize) => {
                        iced::window::toggle_maximize::<Message>(id)
                    }
                    (Some(_), WindowControlMessage::Close) => self.request_close(),
                    (None, _) => Task::none(),
                }
            }
        }
    }

    fn update_audio_settings(&mut self, message: audio_settings::Message) -> Task<Message> {
        use audio_settings::Message as M;
        let s = &mut self.audio_settings;
        match message {
            M::SetRate(choice) => {
                s.rate = choice.value;
                s.editing = true;
                Task::none()
            }
            M::SetQuantum(choice) => {
                s.quantum = choice.value;
                s.editing = true;
                Task::none()
            }
            M::SetApplyOnStartup(on) => {
                // Sofort speichern, mit den aktuell *wirksamen* Overrides;
                // ein offener Entwurf wird erst mit Apply gespeichert.
                s.apply_on_startup = on;
                let env = s.env.clone().unwrap_or_default();
                let saved = audio_service::SavedSettings {
                    apply_on_startup: on,
                    force_rate: env.force_rate,
                    force_quantum: env.force_quantum,
                };
                Task::perform(
                    async move {
                        audio_service::save(&saved).map(|()| {
                            if on {
                                tr!("Overrides will be applied at startup.").to_string()
                            } else {
                                tr!("Overrides will no longer be applied at startup.").to_string()
                            }
                        })
                    },
                    Message::AudioApplied,
                )
            }
            M::Apply => {
                s.busy = true;
                apply_audio(s.rate, s.quantum, s.apply_on_startup)
            }
            M::FollowPipeWire => {
                s.rate = audio_service::FOLLOW;
                s.quantum = audio_service::FOLLOW;
                s.busy = true;
                apply_audio(audio_service::FOLLOW, audio_service::FOLLOW, s.apply_on_startup)
            }
            M::Refresh => {
                s.editing = false;
                s.error = None;
                s.status = None;
                Task::batch([load_audio_env(), load_audio_services()])
            }
        }
    }

    fn update_input(&mut self, message: InputStripMessage) {
        match message {
            InputStripMessage::Midi(m) => self.midi_learn_msg(m),
            // Ziehen wird in `update` behandelt.
            InputStripMessage::AppDragStart { .. }
            | InputStripMessage::AppToggleExpand { .. }
            | InputStripMessage::AppVolume { .. }
            | InputStripMessage::AppVolumeReleased => {}

            // Umbenennen wird in `update` behandelt (braucht Fokus-Tasks).
            InputStripMessage::Header(
                _,
                StripHeaderMessage::RenameStart | StripHeaderMessage::RenameInput(_) | StripHeaderMessage::RenameSubmit,
            ) => {}

            InputStripMessage::Header(strip_id, StripHeaderMessage::RemoveClicked) => {
                // Erster Klick fragt nach („entfernen?“), zweiter entfernt.
                if self.remove_armed.as_deref() == Some(strip_id.as_str()) {
                    self.remove_armed = None;
                    if let Ok(strip) = strip_id.parse() {
                        engine::send(EngineCommand::RemoveStrip { strip });
                    }
                } else {
                    self.remove_armed = Some(strip_id);
                }
            }

            InputStripMessage::Header(strip_id, StripHeaderMessage::FormatChanged(layout)) => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    // Auto behält das bisherige Format, bis die Engine das
                    // erkannte meldet.
                    strip.layout_auto = layout.is_none();
                    if let Some(l) = layout {
                        strip.layout = l;
                    }
                    engine::send(EngineCommand::SetStripLayout { strip: strip.id, layout });
                }
            }

            InputStripMessage::Header(strip_id, StripHeaderMessage::DeviceChanged(node_name)) => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.hw_key = Some(node_name.clone());
                    // Ein VBAN-Stream bringt nur seine Kanalzahl mit: Format
                    // „Auto“, sonst bliebe z. B. ein 5.1-Stream an einem
                    // Stereo-Kanal unverbunden (docs/PlanNetzwerkAudio.md).
                    let vban = node_name.starts_with("vban:") && !strip.layout_auto;
                    let id = strip.id;
                    engine::send(EngineCommand::SetStripDevice {
                        strip: id,
                        hw_key: node_name,
                    });
                    if vban {
                        engine::send(EngineCommand::SetStripLayout { strip: id, layout: None });
                    }
                }
            }

            InputStripMessage::GainChanged { strip_id, gain_db } => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.gain_db = gain_db;
                    engine::send(EngineCommand::SetGain {
                        target: Target::Strip { strip: strip.id },
                        db: gain_db,
                    });
                }
            }

            InputStripMessage::GainDragStarted | InputStripMessage::GainDragEnded => {}

            InputStripMessage::Knob(
                strip_id,
                KnobMessage::ValueChanged {
                    id,
                    value,
                },
            ) => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    match id {
                        KnobId::Gate => {
                            strip.gate.threshold_db = value;
                            engine::send(EngineCommand::SetGateParams {
                                strip: strip.id,
                                params: strip.gate,
                            });
                        }
                        KnobId::Compressor => {
                            strip.comp.threshold_db = value;
                            engine::send(EngineCommand::SetCompParams {
                                strip: strip.id,
                                params: strip.comp,
                            });
                        }
                        KnobId::Limiter => {}
                        _ => {}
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
                        KnobId::Gate => {
                            strip.gate.enabled = enabled;
                            engine::send(EngineCommand::SetGateParams {
                                strip: strip.id,
                                params: strip.gate,
                            });
                        }
                        KnobId::Compressor => {
                            strip.comp.enabled = enabled;
                            engine::send(EngineCommand::SetCompParams {
                                strip: strip.id,
                                params: strip.comp,
                            });
                        }
                        KnobId::Limiter => {}
                        _ => {}
                    }
                }
            }

            InputStripMessage::ToggleEq { strip_id } => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.eq.enabled = !strip.eq.enabled;
                    engine::send(EngineCommand::SetEqParams {
                        strip: strip.id,
                        params: strip.eq.clone(),
                    });
                }
            }

            InputStripMessage::ToggleDynamics { strip_id } => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    // Ist eines von beiden an, schaltet der Klick beide aus,
                    // sonst beide ein – passend zur Button-Anzeige (an, wenn
                    // Gate oder Kompressor aktiv ist).
                    let on = !(strip.gate.enabled || strip.comp.enabled);
                    strip.gate.enabled = on;
                    strip.comp.enabled = on;
                    engine::send(EngineCommand::SetGateParams {
                        strip: strip.id,
                        params: strip.gate,
                    });
                    engine::send(EngineCommand::SetCompParams {
                        strip: strip.id,
                        params: strip.comp,
                    });
                }
            }

            InputStripMessage::OpenEq { strip_id } => {
                // Erstes Band nach Frequenz (Index 8 = 32 Hz bei Standardwerten).
                self.eq_selected = self
                    .strips
                    .iter()
                    .find(|s| s.id.to_string() == strip_id)
                    .and_then(|s| {
                        lm_protocol::EQ_USER_BANDS
                            .iter()
                            .copied()
                            .filter(|&i| i < s.eq.bands.len())
                            .min_by(|&a, &b| s.eq.bands[a].freq_hz.total_cmp(&s.eq.bands[b].freq_hz))
                    })
                    .unwrap_or(0);
                self.panel = Some(Panel::Eq(strip_id));
            }

            InputStripMessage::OpenDynamics { strip_id } => {
                self.panel = Some(Panel::Dyn(strip_id));
            }

            InputStripMessage::ToggleFx { strip_id } => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.fx_bypass = !strip.fx_bypass;
                    engine::send(EngineCommand::SetFxBypass { strip: strip.id, bypass: strip.fx_bypass });
                }
            }

            InputStripMessage::OpenFx { strip_id } => {
                self.fx_selected = self
                    .strips
                    .iter()
                    .find(|s| s.id.to_string() == strip_id)
                    .and_then(|s| s.plugins.first().map(|p| p.slot_id));
                // Ohne Plugins gleich die Auswahl zeigen.
                self.fx_browsing = self.fx_selected.is_none();
                self.fx_search.clear();
                self.fx_param_search.clear();
                self.plugin_error = None;
                self.fx_presets_open = false;
                self.fx_preset_menu = Default::default();
                if self.plugin_catalog.is_empty() {
                    engine::send(EngineCommand::ListPlugins);
                }
                self.panel = Some(Panel::Fx(strip_id));
            }

            InputStripMessage::RouteChanged {
                strip_id,
                bus_id,
                enabled,
            } => {
                if let Some(bus) = parse_bus(&bus_id) {
                    if let Some(strip) = self.strip_mut(&strip_id) {
                        strip.routes.insert(bus, enabled);
                        engine::send(EngineCommand::SetRoute {
                            strip: strip.id,
                            bus,
                            on: enabled,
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
                    engine::send(EngineCommand::SetMute {
                        target: Target::Strip { strip: strip.id },
                        mute: muted,
                    });
                }
            }

            InputStripMessage::ButtonsScrolled { strip_id, pos, target } => {
                // `pos` ist der gezeichnete, begrenzte Versatz: nach einer
                // Größenänderung gleitet die Spalte von dort, nicht von einem
                // alten, größeren Wert.
                self.button_scroll.insert(strip_id, crate::components::input_strip::ButtonScroll { pos, target });
            }

            InputStripMessage::SyncChanged { strip_id, on } => {
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.sync = on;
                    engine::send(EngineCommand::SetStripSync { strip: strip.id, on });
                }
            }

            InputStripMessage::SoloChanged {
                strip_id,
                solo,
            } => {
                // Radioknopf (BUG-038): ein neues Solo nimmt das alte weg; die
                // Engine macht dasselbe, hier nur sofort sichtbar.
                if solo {
                    for s in self.strips.iter_mut().filter(|s| s.id.to_string() != strip_id) {
                        s.solo = false;
                    }
                }
                if let Some(strip) = self.strip_mut(&strip_id) {
                    strip.solo = solo;
                    engine::send(EngineCommand::SetSolo {
                        strip: strip.id,
                        solo,
                    });
                }
            }

            InputStripMessage::ColorChanged {
                strip_id,
                x,
                y,
            } => {
                let x = x.clamp(-1.0, 1.0);
                let y = y.clamp(-1.0, 1.0);

                if let Some(strip) = self.strip_mut(&strip_id) {
                    // Farb-Pad schreibt die Bänder 4..7:
                    // [4] Low-Tilt, [5] Mud, [6] Präsenz, [7] High-Tilt.
                    if strip.eq.bands.len() >= 8 {
                        strip.eq.bands[4].gain_db = round_db(-x * TILT_DB);
                        strip.eq.bands[5].gain_db = round_db(-y * MUD_DB);
                        strip.eq.bands[6].gain_db = round_db(y * PRESENCE_DB);
                        strip.eq.bands[7].gain_db = round_db(x * TILT_DB);
                        // Das Pad muss unabhängig vom EQ-Panel wirken, sonst bleibt
                        // der Plugin-Bypass aktiv und die Bandänderungen sind stumm.
                        strip.eq.enabled = true;
                        engine::send(EngineCommand::SetEqParams {
                            strip: strip.id,
                            params: strip.eq.clone(),
                        });
                    }
                }

                self.pads
                    .insert(strip_id, ColorPadState { x, y });
            }

            InputStripMessage::Meter(strip_id, meter::MeterMessage::ClearClip) => {
                self.meters
                    .clear_clip(&MeterKey::Strip(strip_id.parse().unwrap_or(0)));
            }

            InputStripMessage::Meter(_strip_id, meter::MeterMessage::ClearAllClips) => {
                self.meters.clear_all_clips();
            }
        }
    }

    fn update_bus(&mut self, message: BusStripMessage) {
        match message {
            BusStripMessage::Midi(m) => self.midi_learn_msg(m),
            // Umbenennen wird in `update` behandelt (braucht Fokus-Tasks).
            BusStripMessage::Header(
                _,
                StripHeaderMessage::RenameStart | StripHeaderMessage::RenameInput(_) | StripHeaderMessage::RenameSubmit,
            ) => {}

            BusStripMessage::Header(bus_id, StripHeaderMessage::RemoveClicked) => {
                // Wie bei Kanälen: erster Klick fragt nach, zweiter entfernt.
                if self.remove_armed.as_deref() == Some(bus_id.as_str()) {
                    self.remove_armed = None;
                    if let Some(bus) = parse_bus(&bus_id) {
                        engine::send(EngineCommand::RemoveBus { bus });
                    }
                } else {
                    self.remove_armed = Some(bus_id);
                }
            }

            BusStripMessage::Header(bus_id, StripHeaderMessage::FormatChanged(layout)) => {
                if let Some(bus) = parse_bus(&bus_id) {
                    if let Some(b) = self.bus_mut(bus) {
                        b.layout_auto = layout.is_none();
                        if let Some(l) = layout {
                            b.layout = l;
                        }
                        engine::send(EngineCommand::SetBusLayout { bus, layout });
                    }
                }
            }

            BusStripMessage::Header(bus_id, StripHeaderMessage::DeviceChanged(node_name)) => {
                if let Some(bus) = parse_bus(&bus_id) {
                    if let Some(b) = self.bus_mut(bus) {
                        b.target_hw_key = Some(node_name.clone());
                        engine::send(EngineCommand::SetBusTarget {
                            bus,
                            hw_key: node_name,
                        });
                    }
                }
            }

            BusStripMessage::RetryOutput { bus_id } => {
                if let Some(bus) = parse_bus(&bus_id) {
                    if let Some(b) = self.bus_mut(bus) {
                        if let Some(node) = b.target_hw_key.clone() {
                            engine::send(EngineCommand::SetBusTarget { bus, hw_key: node });
                        }
                    }
                }
            }

            BusStripMessage::GainChanged { bus_id, gain_db } => {
                if let Some(bus) = parse_bus(&bus_id) {
                    if let Some(b) = self.bus_mut(bus) {
                        b.gain_db = gain_db;
                        engine::send(EngineCommand::SetGain {
                            target: Target::Bus { bus },
                            db: gain_db,
                        });
                    }
                }
            }

            BusStripMessage::GainDragStarted | BusStripMessage::GainDragEnded => {}

            BusStripMessage::Knob(
                bus_id,
                KnobMessage::ValueChanged {
                    id,
                    value,
                },
            ) => {
                if id == KnobId::ExtraDelay {
                    // Regler → gleicher Weg wie das Textfeld; das Feld zeigt
                    // danach den neuen Wert (Bearbeitungspuffer verwerfen).
                    if let Some(bus) = parse_bus(&bus_id) {
                        let ms = value.round().clamp(
                            crate::components::bus_strip::EXTRA_DELAY_MIN,
                            crate::components::bus_strip::EXTRA_DELAY_MAX,
                        );
                        if let Some(b) = self.bus_mut(bus) {
                            b.extra_delay_ms = ms;
                        }
                        engine::send(EngineCommand::SetBusExtraDelay { bus, ms });
                        if self.latency_edit.as_ref().is_some_and(|(id, _)| *id == bus_id) {
                            self.latency_edit = None;
                        }
                    }
                }
                if id == KnobId::Limiter {
                    if let Some(bus) = parse_bus(&bus_id) {
                        if let Some(b) = self.bus_mut(bus) {
                            b.limiter.threshold_db = value;
                            engine::send(EngineCommand::SetLimiterParams {
                                bus,
                                params: b.limiter,
                            });
                        }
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
                    if let Some(bus) = parse_bus(&bus_id) {
                        if let Some(b) = self.bus_mut(bus) {
                            b.limiter.enabled = enabled;
                            engine::send(EngineCommand::SetLimiterParams {
                                bus,
                                params: b.limiter,
                            });
                        }
                    }
                }
            }

            // Jede gültige Eingabe wirkt sofort – kein Enter nötig (Wegklicken
            // ließ den Wert sonst unbemerkt unübernommen stehen). Zwischenwerte
            // beim Tippen sind unkritisch: der DSP überblendet Verzögerungswechsel.
            BusStripMessage::ExtraDelayInput { bus_id, text } => {
                if let (Some(bus), Some(ms)) = (parse_bus(&bus_id), crate::components::bus_strip::parse_offset(&text)) {
                    let ms = ms.clamp(
                        crate::components::bus_strip::EXTRA_DELAY_MIN,
                        crate::components::bus_strip::EXTRA_DELAY_MAX,
                    );
                    if let Some(b) = self.bus_mut(bus) {
                        b.extra_delay_ms = ms;
                    }
                    engine::send(EngineCommand::SetBusExtraDelay { bus, ms });
                }
                self.latency_edit = Some((bus_id, text));
            }

            BusStripMessage::ToggleUpmix { bus_id } => {
                if let Some(bus) = parse_bus(&bus_id) {
                    let last = self.upmix_last.get(&bus).copied().unwrap_or(lm_protocol::UpmixMethod::Simple);
                    let mut remember = None;
                    if let Some(b) = self.bus_mut(bus) {
                        if b.upmix.method == lm_protocol::UpmixMethod::Off {
                            b.upmix.method = last;
                        } else {
                            remember = Some(b.upmix.method);
                            b.upmix.method = lm_protocol::UpmixMethod::Off;
                        }
                        engine::send(EngineCommand::SetBusUpmix { bus, params: b.upmix });
                    }
                    if let Some(m) = remember {
                        self.upmix_last.insert(bus, m);
                    }
                }
            }

            BusStripMessage::OpenUpmix { bus_id } => {
                self.panel = Some(Panel::Upmix(bus_id));
            }

            // NET: alle Sender des Busses aus, wenn einer an ist, sonst alle an.
            BusStripMessage::ToggleNet { bus_id } => {
                if let Some(bus) = parse_bus(&bus_id) {
                    let sends: Vec<_> = self.network.sends.iter().filter(|s| s.bus == bus).cloned().collect();
                    let on = !sends.iter().any(|s| s.enabled);
                    for s in sends {
                        engine::send(EngineCommand::UpdateVbanSend { send: lm_protocol::VbanSend { enabled: on, ..s } });
                    }
                }
            }
            BusStripMessage::OpenNet => {}

            // Enter: Eingabe abschließen, Feld zeigt den übernommenen Wert.
            BusStripMessage::ExtraDelaySubmit { bus_id } => {
                if self.latency_edit.as_ref().is_some_and(|(id, _)| *id == bus_id) {
                    self.latency_edit = None;
                }
            }

            BusStripMessage::MuteChanged {
                bus_id,
                muted,
            } => {
                if let Some(bus) = parse_bus(&bus_id) {
                    if let Some(b) = self.bus_mut(bus) {
                        b.mute = muted;
                        engine::send(EngineCommand::SetMute {
                            target: Target::Bus { bus },
                            mute: muted,
                        });
                    }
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

    /// Engine-Meterframe in das lokale Meter-Format überführen und einspeisen.
    /// Frame-Einträge folgen der `strips`-/`buses`-Reihenfolge des AppState.
    fn ingest_engine_frame(&mut self, frame: &lm_protocol::MeterFrame) {
        let local = MeterFrame {
            strips: frame
                .strips
                .iter()
                .map(|values| values.to_vec())
                .collect(),
            buses: frame
                .buses
                .iter()
                .map(|values| values.to_vec())
                .collect(),
            strip_extra: frame.strip_extra.clone(),
            bus_extra: frame.bus_extra.clone(),
        };

        let strip_ids: Vec<u32> = self.strips.iter().map(|strip| strip.id).collect();
        let bus_ids: Vec<String> = self.buses.iter().map(|bus| bus_name(bus.id)).collect();

        self.meters.ingest_frame(&local, &strip_ids, &bus_ids);
    }

    /// Ballistik vorwärtsziehen und Snapshots für die nächste Render-Runde bauen.
    fn rebuild_snapshots(&mut self) {
        let mut snapshots = HashMap::new();

        for strip in &self.strips {
            snapshots.insert(
                strip.id.to_string(),
                self.snapshot(&MeterKey::Strip(strip.id)),
            );
        }

        for bus in &self.buses {
            let name = bus_name(bus.id);
            snapshots.insert(name.clone(), self.snapshot(&MeterKey::Bus(name)));
        }

        self.snapshots = snapshots;
    }

    fn snapshot(&self, key: &MeterKey) -> MeterSnapshot {
        let state = self.meters.snapshot(key);

        MeterSnapshot {
            rms: state.rms,
            peak: state.peak,
            hold: state.hold,
            channels: state.channels,
            clip: state.clip,
        }
    }

    fn update_eq_panel(&mut self, message: EqPanelMsg) -> Task<Message> {
        let Some(Panel::Eq(strip_id)) = self.panel.clone() else {
            return Task::none();
        };

        match message {
            EqPanelMsg::Close => {
                self.panel = None;
                return Task::none();
            }

            EqPanelMsg::Select(i) => {
                self.eq_selected = i;
                return Task::none();
            }

            EqPanelMsg::Drag(i, freq, gain) => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                if let Some(band) = strip.eq.bands.get_mut(i) {
                    band.freq_hz = freq;
                    band.gain_db = gain;
                }
                engine::send(EngineCommand::SetEqParams {
                    strip: strip.id,
                    params: strip.eq.clone(),
                });
            }

            EqPanelMsg::ResetBand(i) => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                if let Some(band) = strip.eq.bands.get_mut(i) {
                    band.gain_db = 0.0;
                }
                engine::send(EngineCommand::SetEqParams {
                    strip: strip.id,
                    params: strip.eq.clone(),
                });
            }

            EqPanelMsg::WheelQ(i, q) => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                if let Some(band) = strip.eq.bands.get_mut(i) {
                    band.q = q;
                }
                engine::send(EngineCommand::SetEqParams {
                    strip: strip.id,
                    params: strip.eq.clone(),
                });
            }

            EqPanelMsg::Reset => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                for i in lm_protocol::EQ_USER_BANDS {
                    if let Some(b) = strip.eq.bands.get_mut(i) {
                        *b = lm_protocol::EqParams::default_band(i);
                    }
                }
                strip.eq.preamp_db = 0.0;
                engine::send(EngineCommand::SetEqParams {
                    strip: strip.id,
                    params: strip.eq.clone(),
                });
            }

            EqPanelMsg::Preset(preset) => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                if preset == crate::utils::eq_presets::EqPreset::Manual {
                    return Task::none();
                }
                preset.apply(&mut strip.eq);
                // Ein Klang-Preset soll man hören: EQ einschalten (Normal ist
                // flach und lässt an/aus, wie es ist).
                if preset != crate::utils::eq_presets::EqPreset::Normal {
                    strip.eq.enabled = true;
                }
                engine::send(EngineCommand::SetEqParams {
                    strip: strip.id,
                    params: strip.eq.clone(),
                });
            }

            EqPanelMsg::Preamp(db) => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                strip.eq.preamp_db = db;
                engine::send(EngineCommand::SetEqParams {
                    strip: strip.id,
                    params: strip.eq.clone(),
                });
            }

            EqPanelMsg::ToggleEnabled => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                strip.eq.enabled = !strip.eq.enabled;
                engine::send(EngineCommand::SetEqParams {
                    strip: strip.id,
                    params: strip.eq.clone(),
                });
            }
        }

        Task::none()
    }

    /// FX-Fenster. Kettenänderungen kommen als State-Echo der Engine zurück;
    /// Parameter werden hier sofort gesetzt (die Engine sendet dafür keinen
    /// State, wie bei Gain).
    fn update_upmix_panel(&mut self, message: UpmixPanelMsg) {
        let Some(Panel::Upmix(bus_id)) = self.panel.clone() else {
            return;
        };
        let Some(bus) = parse_bus(&bus_id) else {
            return;
        };
        if let UpmixPanelMsg::Close = message {
            self.panel = None;
            return;
        }
        if let UpmixPanelMsg::Format(layout) = message {
            if let Some(b) = self.bus_mut(bus) {
                b.layout_auto = layout.is_none();
                if let Some(l) = layout {
                    b.layout = l;
                }
            }
            engine::send(EngineCommand::SetBusLayout { bus, layout });
            return;
        }
        let Some(b) = self.bus_mut(bus) else {
            return;
        };
        let before = b.upmix;
        match message {
            UpmixPanelMsg::Method(m) => b.upmix.method = m,
            UpmixPanelMsg::Knob(id, value) => upmixpanel::apply_knob(&mut b.upmix, id, value),
            UpmixPanelMsg::DownmixLfe(on) => b.upmix.downmix_lfe = on,
            UpmixPanelMsg::Reset => b.upmix = upmixpanel::reset(&b.upmix),
            UpmixPanelMsg::Close | UpmixPanelMsg::Format(_) => {}
        }
        let params = b.upmix;
        if params != before {
            engine::send(EngineCommand::SetBusUpmix { bus, params });
        }
        if params.method != lm_protocol::UpmixMethod::Off {
            self.upmix_last.insert(bus, params.method);
        }
    }

    fn update_fx_panel(&mut self, message: FxPanelMsg) {
        let Some(Panel::Fx(strip_id)) = self.panel.clone() else { return };
        let Some(strip) = self.strips.iter_mut().find(|s| s.id.to_string() == strip_id) else { return };
        let id = strip.id;
        let ext_send = matches!(message, FxPanelMsg::ExtSend(..));
        match message {
            FxPanelMsg::DragStart(item) => self.fx_drag = Some((item, None)),
            FxPanelMsg::DragOver(i) => {
                if let Some(d) = &mut self.fx_drag {
                    d.1 = Some(i);
                }
            }
            FxPanelMsg::DragLeave(i) => {
                if let Some(d) = &mut self.fx_drag {
                    if d.1 == Some(i) {
                        d.1 = None;
                    }
                }
            }
            FxPanelMsg::Close => {
                self.fx_drag = None;
                self.panel = None
            }
            FxPanelMsg::ToggleBypass => {
                strip.fx_bypass = !strip.fx_bypass;
                engine::send(EngineCommand::SetFxBypass { strip: id, bypass: strip.fx_bypass });
            }
            FxPanelMsg::Select(slot) => {
                self.fx_selected = Some(slot);
                self.fx_browsing = false;
                self.fx_param_search.clear();
            }
            FxPanelMsg::Toggle(slot) => {
                if let Some(p) = strip.plugins.iter_mut().find(|p| p.slot_id == slot) {
                    p.enabled = !p.enabled;
                    engine::send(EngineCommand::SetPluginEnabled { strip: id, slot, enabled: p.enabled });
                }
            }
            FxPanelMsg::Remove(slot) => {
                strip.plugins.retain(|p| p.slot_id != slot);
                if self.fx_selected == Some(slot) {
                    self.fx_selected = strip.plugins.first().map(|p| p.slot_id);
                }
                engine::send(EngineCommand::RemovePlugin { strip: id, slot });
            }
            FxPanelMsg::Move(item, index) => {
                // Sofort zeigen; die Engine bestätigt mit `State`.
                let mut chain = lm_protocol::normalize_chain(&strip.chain, &strip.plugins);
                if let Some(from) = chain.iter().position(|i| *i == item) {
                    let it = chain.remove(from);
                    chain.insert(index.min(chain.len()), it);
                    let order: Vec<u32> = chain.iter().filter_map(|i| if let lm_protocol::ChainItem::Slot(s) = i { Some(*s) } else { None }).collect();
                    strip.plugins.sort_by_key(|p| order.iter().position(|s| *s == p.slot_id));
                    strip.chain = chain;
                }
                engine::send(EngineCommand::MoveChainItem { strip: id, item, index });
            }
            FxPanelMsg::ToggleBuiltIn(item) => match item {
                lm_protocol::ChainItem::Gate => {
                    strip.gate.enabled = !strip.gate.enabled;
                    engine::send(EngineCommand::SetGateParams { strip: id, params: strip.gate });
                }
                lm_protocol::ChainItem::Comp => {
                    strip.comp.enabled = !strip.comp.enabled;
                    engine::send(EngineCommand::SetCompParams { strip: id, params: strip.comp });
                }
                _ => {
                    strip.eq.enabled = !strip.eq.enabled;
                    engine::send(EngineCommand::SetEqParams { strip: id, params: strip.eq.clone() });
                }
            },
            FxPanelMsg::OpenBuiltIn(item) => {
                let msg = if item == lm_protocol::ChainItem::Eq {
                    InputStripMessage::OpenEq { strip_id }
                } else {
                    InputStripMessage::OpenDynamics { strip_id }
                };
                self.update_input(msg);
            }
            FxPanelMsg::TogglePresets => {
                self.fx_presets_open = !self.fx_presets_open;
                self.fx_preset_menu = Default::default();
                if self.fx_presets_open {
                    self.fx_browsing = false;
                }
            }
            FxPanelMsg::Preset(msg) => {
                let ctx = fxpanel::presets::Ctx {
                    strip: id,
                    has_plugins: !strip.plugins.is_empty(),
                    presets: &self.fx_presets,
                    current: strip.fx_preset.as_deref(),
                    hidden: &self.fx_presets_hidden,
                };
                let out = self.fx_preset_menu.update(msg, &ctx);
                if let Some(cmd) = out.command {
                    // Optimistisch: der Umschalter zeigt es sofort (nicht) an.
                    if let EngineCommand::SetFxPresetInSwitcher { name, shown } = &cmd {
                        self.fx_presets_hidden.retain(|n| n != name);
                        if !shown {
                            self.fx_presets_hidden.push(name.clone());
                        }
                    }
                    if matches!(cmd, EngineCommand::LoadFxPreset { .. }) {
                        self.fx_selected = None;
                    }
                    engine::send(cmd);
                }
                self.fx_preset_focus = out.focus;
            }
            FxPanelMsg::Browse => {
                self.fx_presets_open = false;
                self.fx_browsing = !self.fx_browsing;
                self.fx_search.clear();
                if self.fx_browsing && self.plugin_catalog.is_empty() {
                    engine::send(EngineCommand::ListPlugins);
                }
            }
            FxPanelMsg::Search(q) => self.fx_search = q,
            FxPanelMsg::Filter(f) => self.fx_filter = f,
            FxPanelMsg::ParamSearch(q) => self.fx_param_search = q,
            FxPanelMsg::Add(uri) => {
                // Die Engine vergibt die Slot-ID; das State-Echo bringt sie.
                // Danach soll das neue (letzte) Plugin gewählt sein.
                self.fx_selected = None;
                self.fx_browsing = false;
                self.fx_pending_select = true;
                engine::send(EngineCommand::AddPlugin { strip: id, uri, index: None });
            }
            FxPanelMsg::SetParam(slot, symbol, value) => {
                if let Some(p) = strip.plugins.iter_mut().find(|p| p.slot_id == slot) {
                    p.params.insert(symbol.clone(), value);
                }
                engine::send(EngineCommand::SetPluginParam { strip: id, slot, symbol, value });
            }
            FxPanelMsg::ResetPlugin(slot) => {
                if let Some(p) = strip.plugins.iter_mut().find(|p| p.slot_id == slot) {
                    p.params.clear();
                }
                engine::send(EngineCommand::ResetPlugin { strip: id, slot });
            }
            FxPanelMsg::DismissError => self.plugin_error = None,
            FxPanelMsg::AddExternal => {
                self.fx_selected = None;
                self.fx_browsing = false;
                self.fx_pending_select = true;
                engine::send(EngineCommand::AddExternalInsert { strip: id, index: None });
            }
            FxPanelMsg::ExtSend(slot, node) | FxPanelMsg::ExtReturn(slot, node) => {
                let send = ext_send;
                let Some(e) = strip.plugins.iter_mut().find(|p| p.slot_id == slot).and_then(|p| p.external.as_mut()) else { return };
                if send {
                    e.send_to = node;
                } else {
                    e.return_from = node;
                }
                engine::send(EngineCommand::SetExternalInsert {
                    strip: id,
                    slot,
                    send_to: e.send_to.clone(),
                    return_from: e.return_from.clone(),
                });
            }
            FxPanelMsg::ExtLatencyInput(s) => self.fx_ext_latency_draft = Some(s),
            FxPanelMsg::ExtLatencySubmit(slot) => {
                let Some(draft) = self.fx_ext_latency_draft.take() else { return };
                let Ok(ms) = draft.trim().replace(',', ".").parse::<f32>() else { return };
                if let Some(e) = strip.plugins.iter_mut().find(|p| p.slot_id == slot).and_then(|p| p.external.as_mut()) {
                    e.latency_ms = ms.clamp(0.0, 1000.0);
                }
                engine::send(EngineCommand::SetExternalLatency { strip: id, slot, latency_ms: ms });
            }
            FxPanelMsg::ExtMeasure(slot) => {
                self.fx_ext_latency_draft = None;
                self.fx_ext_measuring = Some((id, slot));
                engine::send(EngineCommand::MeasureExternalLatency { strip: id, slot });
            }
            FxPanelMsg::ToggleUi(slot) => {
                if self.fx_ui_open.contains(&(id, slot)) {
                    engine::send(EngineCommand::ClosePluginUi { strip: id, slot });
                } else {
                    engine::send(EngineCommand::OpenPluginUi { strip: id, slot });
                }
            }
        }
    }

    fn update_dyn_panel(&mut self, message: DynPanelMsg) -> Task<Message> {
        let Some(Panel::Dyn(strip_id)) = self.panel.clone() else {
            return Task::none();
        };

        match message {
            DynPanelMsg::Close => {
                self.panel = None;
                return Task::none();
            }

            DynPanelMsg::CompKnob(id, v) => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                use KnobId::*;
                match id {
                    CompThreshold => strip.comp.threshold_db = round_db(v),
                    CompRatio => strip.comp.ratio = v,
                    CompMakeup => strip.comp.makeup_db = (v * 2.0).round() / 2.0,
                    CompAttack => strip.comp.attack_ms = v,
                    CompRelease => strip.comp.release_ms = v,
                    _ => {}
                }
                engine::send(EngineCommand::SetCompParams {
                    strip: strip.id,
                    params: strip.comp,
                });
            }

            DynPanelMsg::GateKnob(id, v) => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                use KnobId::*;
                match id {
                    GateThreshold => strip.gate.threshold_db = round_db(v),
                    GateAttack => strip.gate.attack_ms = v,
                    GateRelease => strip.gate.release_ms = v,
                    GateHold => strip.gate.hold_ms = v,
                    GateRange => strip.gate.range_db = v.round().clamp(lm_protocol::GATE_RANGE_MIN_DB, 0.0),
                    _ => {}
                }
                engine::send(EngineCommand::SetGateParams {
                    strip: strip.id,
                    params: strip.gate,
                });
            }

            DynPanelMsg::ToggleComp => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                strip.comp.enabled = !strip.comp.enabled;
                engine::send(EngineCommand::SetCompParams {
                    strip: strip.id,
                    params: strip.comp,
                });
            }

            DynPanelMsg::ToggleGate => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                strip.gate.enabled = !strip.gate.enabled;
                engine::send(EngineCommand::SetGateParams {
                    strip: strip.id,
                    params: strip.gate,
                });
            }

            DynPanelMsg::ResetComp => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                // RESET setzt nur die Werte zurück, an/aus bleibt (BUG-014).
                strip.comp = CompParams {
                    enabled: strip.comp.enabled,
                    ..dynpanel::COMP_DEFAULTS
                };
                engine::send(EngineCommand::SetCompParams {
                    strip: strip.id,
                    params: strip.comp,
                });
            }

            DynPanelMsg::ToggleDuck | DynPanelMsg::ResetDuck | DynPanelMsg::DuckKnob(..) | DynPanelMsg::DuckTarget(_) => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                let d = &mut strip.duck;
                match message {
                    DynPanelMsg::ToggleDuck => d.enabled = !d.enabled,
                    // RESET: Werte zurück, an/aus und Ziele bleiben.
                    DynPanelMsg::ResetDuck => {
                        *d = lm_protocol::DuckParams { enabled: d.enabled, targets: std::mem::take(&mut d.targets), ..Default::default() }
                    }
                    DynPanelMsg::DuckKnob(KnobId::DuckThreshold, v) => d.threshold_db = round_db(v),
                    DynPanelMsg::DuckKnob(KnobId::DuckDepth, v) => d.depth_db = v.round().min(0.0),
                    DynPanelMsg::DuckKnob(KnobId::DuckAttack, v) => d.attack_ms = v,
                    DynPanelMsg::DuckKnob(KnobId::DuckRelease, v) => d.release_ms = v,
                    DynPanelMsg::DuckTarget(id) => {
                        if let Some(i) = d.targets.iter().position(|t| *t == id) {
                            d.targets.remove(i);
                        } else {
                            d.targets.push(id);
                            d.targets.sort_unstable();
                        }
                    }
                    _ => {}
                }
                engine::send(EngineCommand::SetDuckParams { strip: strip.id, params: strip.duck.clone() });
            }

            DynPanelMsg::ResetGate => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                // RESET setzt nur die Werte zurück, an/aus bleibt (BUG-014).
                strip.gate = GateParams {
                    enabled: strip.gate.enabled,
                    ..dynpanel::GATE_DEFAULTS
                };
                engine::send(EngineCommand::SetGateParams {
                    strip: strip.id,
                    params: strip.gate,
                });
            }

            DynPanelMsg::CompDrag { threshold_db, makeup_db } => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                strip.comp.threshold_db = threshold_db;
                strip.comp.makeup_db = makeup_db;
                engine::send(EngineCommand::SetCompParams {
                    strip: strip.id,
                    params: strip.comp,
                });
            }

            DynPanelMsg::CompRatio(r) => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                strip.comp.ratio = r;
                engine::send(EngineCommand::SetCompParams {
                    strip: strip.id,
                    params: strip.comp,
                });
            }

            DynPanelMsg::Preset(preset) => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                if preset == crate::utils::dyn_presets::DynPreset::Manual {
                    return Task::none();
                }
                preset.apply(&mut strip.gate, &mut strip.comp);
                engine::send(EngineCommand::SetGateParams { strip: strip.id, params: strip.gate });
                engine::send(EngineCommand::SetCompParams { strip: strip.id, params: strip.comp });
            }

            DynPanelMsg::ResetCompCanvas => {
                let Some(strip) = self.strip_mut(&strip_id) else { return Task::none() };
                // Wie das Original: Doppelklick setzt Parameter zurück, ohne zu aktivieren.
                strip.comp = CompParams {
                    enabled: strip.comp.enabled,
                    ..dynpanel::COMP_DEFAULTS
                };
                engine::send(EngineCommand::SetCompParams {
                    strip: strip.id,
                    params: strip.comp,
                });
            }
        }

        Task::none()
    }

    fn strip_mut(&mut self, id: &str) -> Option<&mut ProtoStrip> {
        let id: u32 = id.parse().ok()?;
        self.strips.iter_mut().find(|strip| strip.id == id)
    }

    /// Aktueller Name eines Kanals („1“) oder Busses („A1“).
    fn label_of(&self, id: &str) -> Option<String> {
        self.strips
            .iter()
            .find(|s| s.id.to_string() == id)
            .map(|s| s.label.clone())
            .or_else(|| parse_bus(id).and_then(|b| self.buses.iter().find(|bus| bus.id == b)).map(|b| b.label.clone()))
    }

    fn bus_mut(&mut self, id: BusId) -> Option<&mut ProtoBus> {
        self.buses.iter_mut().find(|bus| bus.id == id)
    }

    /// Engine-Zustand in die View-Structs der Komponenten überführen.
    /// Lernmodus beenden (`leave`) oder nur ein wartendes Ziel aufgeben.
    fn stop_midi_learn(&mut self, leave: bool) {
        if self.midi_waiting.take().is_some() {
            engine::send(EngineCommand::MidiLearn { target: None });
        }
        if leave {
            self.midi_learning = false;
            self.top_bar.midi_learn = self.midi_enabled.then_some(false);
        }
    }

    /// Klick (wählen; nochmal: abbrechen) oder Rechtsklick (entfernen) im Lernmodus.
    fn midi_learn_msg(&mut self, m: crate::components::midi_learn::LearnMsg) {
        use crate::components::midi_learn::LearnMsg;
        match m {
            LearnMsg::Select(target) if self.midi_waiting == Some(target) => {
                self.midi_waiting = None;
                engine::send(EngineCommand::MidiLearn { target: None });
            }
            LearnMsg::Select(target) => {
                self.midi_waiting = Some(target);
                self.midi_blink_epoch = Instant::now();
                engine::send(EngineCommand::MidiLearn { target: Some(target) });
            }
            LearnMsg::Clear(target) => {
                if self.midi_waiting == Some(target) {
                    self.midi_waiting = None;
                    engine::send(EngineCommand::MidiLearn { target: None });
                }
                engine::send(EngineCommand::ClearMidiBindings { target: Some(target) });
            }
        }
    }

    /// Was die Strips im Lernmodus zeichnen (`None`: Lernmodus aus).
    fn midi_learn_view(&self) -> Option<crate::components::midi_learn::Learn<'_>> {
        self.midi_learning.then(|| crate::components::midi_learn::Learn {
            bindings: &self.midi.bindings,
            waiting: self.midi_waiting,
            blink: (self.midi_blink_epoch.elapsed().as_millis() / 400).is_multiple_of(2),
        })
    }

    /// Übernimmt einen Wert, den MIDI in der Engine gesetzt hat, in den
    /// eigenen Zustand (wie ein Klick, nur ohne Befehl an die Engine).
    fn apply_midi_control(&mut self, t: lm_protocol::MidiTarget, value: lm_protocol::ControlValue) -> bool {
        use lm_protocol::{ControlValue::*, MidiControl as C};
        let strip = t.strip.and_then(|id| self.strips.iter_mut().find(|s| s.id == id));
        if let (Some(s), None) = (strip, t.bus) {
            match (t.control, value) {
                (C::Gain, Level(db)) => s.gain_db = db,
                (C::Mute, Switch(on)) => s.mute = on,
                (C::Solo, Switch(on)) => s.solo = on,
                (C::Sync, Switch(on)) => s.sync = on,
                (C::GateThreshold, Level(db)) => s.gate.threshold_db = db,
                (C::GateOn, Switch(on)) => s.gate.enabled = on,
                (C::CompThreshold, Level(db)) => s.comp.threshold_db = db,
                (C::CompOn, Switch(on)) => s.comp.enabled = on,
                (C::DynOn, Switch(on)) => {
                    s.gate.enabled = on;
                    s.comp.enabled = on;
                }
                (C::EqOn, Switch(on)) => s.eq.enabled = on,
                (C::FxOn, Switch(on)) => s.fx_bypass = !on,
                _ => return false,
            }
            return true;
        }
        if let (Some(strip), Some(bus), C::Route, Switch(on)) = (t.strip, t.bus, t.control, value) {
            let Some(s) = self.strips.iter_mut().find(|s| s.id == strip) else { return false };
            s.routes.insert(bus, on);
            return true;
        }
        let Some(b) = t.bus.and_then(|id| self.buses.iter_mut().find(|b| b.id == id)) else { return false };
        match (t.control, value) {
            (C::Gain, Level(db)) => b.gain_db = db,
            (C::Mute, Switch(on)) => b.mute = on,
            (C::LimiterThreshold, Level(db)) => b.limiter.threshold_db = db,
            (C::LimiterOn, Switch(on)) => b.limiter.enabled = on,
            (C::ExtraDelay, Level(ms)) => b.extra_delay_ms = ms,
            _ => return false,
        }
        true
    }

    fn rebuild_view_data(&mut self) {
        self.bus_ids = self.buses.iter().map(|b| bus_name(b.id)).collect();
        self.view_strips = self.gui_strips();
        self.view_buses = self.gui_buses();
        self.view_devices = self.gui_devices();
    }

    /// Engine-Zustand in die gui2-View-Structs der Komponenten überführen.
    fn gui_strips(&self) -> Vec<Strip> {
        self.strips
            .iter()
            .map(|strip| Strip {
                id: strip.id.to_string(),
                label: strip.label.clone(),
                kind: match strip.kind {
                    StripKind::Hardware => "hardware".to_string(),
                    StripKind::Virtual => "virtual".to_string(),
                },
                online: strip.online,
                hw_key: strip.hw_key.clone(),
                hw_label: strip.hw_label.clone(),
                gain_db: strip.gain_db,
                gate: Gate {
                    threshold_db: strip.gate.threshold_db,
                    enabled: strip.gate.enabled,
                },
                comp: Compressor {
                    threshold_db: strip.comp.threshold_db,
                    enabled: strip.comp.enabled,
                },
                eq: Eq {
                    enabled: strip.eq.enabled,
                },
                routes: self
                    .buses
                    .iter()
                    .map(|bus| Route {
                        bus_id: bus_name(bus.id),
                        enabled: strip.routes.get(&bus.id).copied().unwrap_or(false),
                    })
                    .collect(),
                mute: strip.mute,
                solo: strip.solo,
                sync: strip.sync,
                sync_delays: strip
                    .sync_delay_ms
                    .iter()
                    .map(|(bus, ms)| format!("{} +{:.0}", bus_name(*bus), ms))
                    .collect(),
                apps: strip
                    .apps
                    .iter()
                    .map(|a| {
                        // Beim Ziehen eines Reglers gilt der eigene Wert, nicht das Echo der Engine.
                        let dragged = |streams: &[u32]| match &self.app_volume_drag {
                            Some((sid, s, v)) if *sid == strip.id.to_string() && s.as_slice() == streams => Some(*v),
                            _ => None,
                        };
                        let group = dragged(&a.streams);
                        crate::state::mixer::AppChip {
                            name: a.name.clone(),
                            streams: a.streams.clone(),
                            volume: group.or(a.volume),
                            expanded: self.expanded_apps.contains(&(strip.id.to_string(), a.name.clone())),
                            details: a
                                .details
                                .iter()
                                .map(|d| crate::state::mixer::StreamChip {
                                    id: d.id,
                                    title: d.title.clone().unwrap_or_else(|| format!("Stream {}", d.id)),
                                    volume: dragged(&[d.id]).or(group).or(d.volume),
                                })
                                .collect(),
                        }
                    })
                    .collect(),
                fx_count: strip.plugins.len(),
                fx_bypass: strip.fx_bypass,
                format: Format {
                    layout: strip.layout,
                    auto: strip.layout_auto,
                    can_auto: strip.kind == StripKind::Hardware,
                    device: match strip.kind {
                        StripKind::Hardware => self.device_layout(strip.hw_key.as_deref()),
                        StripKind::Virtual => None,
                    },
                    supported: match strip.kind {
                        StripKind::Hardware => crate::state::mixer::supported_layouts(self.device_info(strip.hw_key.as_deref())),
                        StripKind::Virtual => 0,
                    },
                },
            })
            .collect()
    }

    fn gui_buses(&self) -> Vec<BusState> {
        self.buses
            .iter()
            .map(|bus| BusState {
                id: bus_name(bus.id),
                label: bus.label.clone(),
                target_hw_key: bus.target_hw_key.clone(),
                target_label: bus.target_label.clone(),
                online: bus.online,
                output_connected: bus.target_hw_key.is_some(),
                gain_db: bus.gain_db,
                limiter: Limiter {
                    threshold_db: bus.limiter.threshold_db,
                    enabled: bus.limiter.enabled,
                },
                mute: bus.mute,
                extra_delay_ms: bus.extra_delay_ms,
                device_latency_ms: bus.device_latency_ms,
                format: Format {
                    layout: bus.layout,
                    auto: bus.layout_auto,
                    can_auto: bus.target_hw_key.is_some(),
                    device: self.device_layout(bus.target_hw_key.as_deref()),
                    // Nur A-Busse haben ein Ziel; B-Busse bleiben frei.
                    supported: crate::state::mixer::supported_layouts(self.device_info(bus.target_hw_key.as_deref())),
                },
                upmix: bus.upmix,
                net: self.net_badge(bus.id),
            })
            .collect()
    }

    /// Seite „Network (VBAN)“ des Einstellungsdialogs.
    fn network_page(&self) -> Element<'_, Message> {
        let incoming = self
            .devices
            .iter()
            .filter(|d| d.node_name.starts_with("vban:"))
            .map(|d| network_settings::Incoming {
                label: d.description.clone(),
                channels: d.channels,
                used_by: self
                    .strips
                    .iter()
                    .filter(|s| s.hw_key.as_deref() == Some(d.node_name.as_str()))
                    .map(|s| s.label.clone())
                    .collect(),
            })
            .collect();
        network_settings::view(network_settings::NetView {
            enabled: self.network_enabled,
            net: &self.network,
            status: &self.network_status,
            buses: self.buses.iter().map(|b| network_settings::BusChoice { id: b.id, label: b.label.clone() }).collect(),
            incoming,
            error: self.network_error.as_deref(),
            drafts: &self.network_drafts,
        })
        .map(Message::Network)
    }

    /// VBAN-Symbol der Titelleiste: nur bei eingeschaltetem Netzwerk-Audio,
    /// mit kurzer Liste der Sender, Empfänger und eintreffenden Streams.
    fn vban_badge(&self) -> Option<top_bar::VbanBadge> {
        use top_bar::VbanLine;
        if !self.network_enabled {
            return None;
        }
        let st = &self.network_status;
        let mut lines = vec![VbanLine::Head(tr!("Network audio (VBAN)").into()), VbanLine::Head(tr!("Send").into())];
        if self.network.sends.is_empty() {
            lines.push(VbanLine::Note(tr!("no senders").into()));
        }
        for s in &self.network.sends {
            let bus = self.buses.iter().find(|b| b.id == s.bus).map_or_else(|| s.bus.name(), |b| format!("{} {}", s.bus.name(), b.label));
            let to = if s.host.is_empty() { tr!("no address").to_string() } else { format!("{}:{}", s.host, s.port) };
            let on = st.active_sends.contains(&s.id);
            let state = if !s.enabled { format!(" ({})", tr!("off")) } else if !on { format!(" ({})", tr!("not running")) } else { String::new() };
            lines.push(VbanLine::Item { text: format!("{bus} → {to} · {} · {}{state}", s.stream_name, network_settings::format_label(s.format)), on });
        }
        lines.push(VbanLine::Head(tr!("Receive").into()));
        if self.network.receivers.is_empty() {
            lines.push(VbanLine::Note(tr!("no receivers").into()));
        }
        for r in &self.network.receivers {
            let on = st.active_receivers.contains(&r.id);
            let state = if !r.enabled { format!(" ({})", tr!("off")) } else if !on { format!(" ({})", tr!("not running")) } else { String::new() };
            let guard = if r.format_guard { format!(" · {}", tr!("Catch format changes")) } else { String::new() };
            lines.push(VbanLine::Item { text: format!("Port {} · {} ms{guard}{state}", r.port, r.latency_ms), on });
        }
        for d in self.devices.iter().filter(|d| d.node_name.starts_with("vban:")) {
            let used: Vec<&str> = self.strips.iter().filter(|s| s.hw_key.as_deref() == Some(d.node_name.as_str())).map(|s| s.label.as_str()).collect();
            let name = d.description.strip_prefix("VBAN: ").unwrap_or(&d.description);
            let to = if used.is_empty() { tr!("unused").to_string() } else { format!("→ {}", used.join(", ")) };
            lines.push(VbanLine::Item { text: format!("  {name} ({}) {to}", tr!("{count} channels", count = d.channels)), on: !used.is_empty() });
        }
        lines.push(VbanLine::Note(tr!("Click: settings").into()));
        Some(top_bar::VbanBadge { active: !st.active_sends.is_empty() || !st.active_receivers.is_empty(), lines })
    }

    /// NET-Knopf eines Busses: nur, wenn er Netzwerk-Sender hat und
    /// Netzwerk-Audio eingeschaltet ist (BUG-043).
    fn net_badge(&self, bus: BusId) -> Option<crate::state::mixer::NetBadge> {
        let sends: Vec<_> = self.network.sends.iter().filter(|s| s.bus == bus).collect();
        if sends.is_empty() || !self.network_enabled {
            return None;
        }
        Some(crate::state::mixer::NetBadge {
            enabled: sends.iter().any(|s| s.enabled),
            active: sends.iter().any(|s| self.network_status.active_sends.contains(&s.id)),
            targets: sends
                .iter()
                .map(|s| {
                    let to = if s.host.is_empty() { format!("({})", tr!("no address")) } else { format!("{}:{}", s.host, s.port) };
                    let off = if s.enabled { String::new() } else { format!(" ({})", tr!("off")) };
                    format!("{} → {to}{off}", s.stream_name)
                })
                .collect(),
        })
    }

    /// Format eines Geräts laut seinen Ports (Engine: `DeviceInfo.layout`).
    fn device_info(&self, node_name: Option<&str>) -> Option<&lm_protocol::DeviceInfo> {
        let node_name = node_name?;
        self.devices.iter().find(|d| d.node_name == node_name)
    }

    fn device_layout(&self, node_name: Option<&str>) -> Option<lm_protocol::ChannelLayout> {
        let node_name = node_name?;
        self.devices.iter().find(|d| d.node_name == node_name).and_then(|d| d.layout)
    }

    fn gui_devices(&self) -> Vec<Device> {
        self.devices
            .iter()
            .map(|device| Device {
                node_name: device.node_name.clone(),
                // Andere Programme (Plugin-Hosts …) stehen hinter der Hardware.
                description: if device.program {
                    tr!("Program: {name}", name = device.description)
                } else {
                    device.description.clone()
                },
                media_class: device.media_class.clone(),
            })
            .collect()
    }

    /// Andere Programme mit Ports der Klasse `class` (`Audio/Sink`: Eingänge).
    fn programs(&self, class: &str) -> Vec<fxpanel::Program> {
        self.devices
            .iter()
            .filter(|d| d.program && d.media_class == class)
            .map(|d| fxpanel::Program { node: d.node_name.clone(), label: d.description.clone() })
            .collect()
    }

    /// Fenstergröße an die Rack-Größe anpassen (nicht skalierbar, selbst dimensioniert).
    fn resize_window(&mut self) -> Task<Message> {
        // Inhaltsgröße: der ganze Rack ohne Scrollen sichtbar.
        let density = self.window_prefs.density();
        let target = strip_rack::window_size(&self.view_strips, &self.view_buses, density);
        let min = strip_rack::min_window_size(density, self.view_buses.len());

        // Jeder Engine-State (z. B. nach Auswahl einer Audioquelle) landet hier.
        // Ändert sich die Anzahl der Strips/Busse nicht, bleibt das Fenster, wie
        // es ist (BUG-009) – auch wenn der Nutzer es selbst skaliert hat.
        if self.window_id.is_some() && self.window_target == Some(target) {
            return Task::none();
        }

        let Some(id) = self.window_id else {
            if !self.window_prefs.auto_width {
                self.window_target = Some(target);
                return Task::none();
            }
            // Fenster-ID noch unbekannt: holen; Message::WindowId holt das
            // Anpassen dann nach.
            return iced::window::oldest().map(Message::WindowId);
        };

        // Höhe: Ändert sich die Inhaltshöhe (mehr/weniger Busse → längere
        // Knopfspalte), ändert sich die Fensterhöhe um genau so viel; eine vom
        // Nutzer gewählte Höhe bleibt so relativ erhalten (BUG-008). Vor dem
        // ersten Resized-Event gilt die Inhaltshöhe.
        let current = self.window_size.unwrap_or(target);
        let dh = self.window_target.map_or(0.0, |prev| target.height - prev.height);
        let height = (current.height + dh).max(min.height);
        // Breite: dem Inhalt folgen, bei festem ↔ bleibt sie.
        let width = if self.window_prefs.auto_width { target.width } else { current.width };
        self.window_target = Some(target);
        if !self.window_prefs.auto_width && dh == 0.0 {
            return Task::none();
        }
        let size = Size::new(width, height);
        if self.window_prefs.auto_width {
            self.auto_width_expect = Some(width);
            self.auto_width_grace = Some(Instant::now() + AUTO_WIDTH_GRACE);
        }

        tracing::info!(
            "resize to {size:?} (content {target:?}, strips={}, buses={})",
            self.view_strips.len(),
            self.view_buses.len()
        );

        // Keine Maximalgröße mehr; die Mindestgröße liegt unter jeder
        // Inhaltsgröße, daher klemmt winit die Anfrage nicht.
        Task::batch(vec![
            iced::window::set_max_size::<Message>(id, None),
            iced::window::set_min_size::<Message>(id, Some(min)),
            iced::window::resize::<Message>(id, size),
        ])
    }

}

/// Größen- und Positionsereignisse, die auf den nächsten Takt warten (je
/// Fenster und Art nur das letzte).
static DEFERRED_WINDOW_EVENTS: std::sync::Mutex<Vec<(iced::window::Id, iced::window::Event)>> = std::sync::Mutex::new(Vec::new());

fn defer_window_event(id: iced::window::Id, event: iced::window::Event) {
    let mut list = DEFERRED_WINDOW_EVENTS.lock().unwrap_or_else(|e| e.into_inner());
    list.retain(|(i, e)| !(*i == id && std::mem::discriminant(e) == std::mem::discriminant(&event)));
    list.push((id, event));
}

fn take_deferred_window_events() -> Vec<(iced::window::Id, iced::window::Event)> {
    std::mem::take(&mut *DEFERRED_WINDOW_EVENTS.lock().unwrap_or_else(|e| e.into_inner()))
}

/// So lange nach einer eigenen Größenanfrage (oder Öffnen, Skalenwechsel)
/// gelten `Resized`-Events als deren Folge.
const AUTO_WIDTH_GRACE: Duration = Duration::from_millis(700);

/// Mehr als Rundung (gebrochene Skalierung): die Breite wurde gezogen.
const AUTO_WIDTH_TOLERANCE: f32 = 2.0;

/// Weicht `width` von der erwarteten automatischen Breite ab?
fn width_dragged(expect: Option<f32>, width: f32) -> bool {
    expect.is_some_and(|e| (width - e).abs() > AUTO_WIDTH_TOLERANCE)
}

/// Scrim-Overlay: dunkler halbtransparenter Belag, Dialog zentriert.
fn scrim(dialog: Element<'_, Message>) -> Element<'_, Message> {
    container(dialog)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(scrim_style)
        .into()
}

fn scrim_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(crate::theme::t().scrim)),
        text_color: Some(crate::theme::t().panel_text_1),
        ..container::Style::default()
    }
}

/// PipeWire-`settings`-Metadatum lesen (Prozessaufruf, daher als Task).
fn load_audio_env() -> Task<Message> {
    Task::perform(async { audio_service::read_env() }, Message::AudioEnvLoaded)
}

/// Status von pipewire/wireplumber abfragen.
fn load_audio_services() -> Task<Message> {
    Task::perform(async { audio_service::services_status() }, Message::AudioServicesLoaded)
}

/// Overrides setzen und für „beim Start anwenden“ speichern.
fn apply_audio(rate: u32, quantum: u32, apply_on_startup: bool) -> Task<Message> {
    Task::perform(
        async move {
            audio_service::apply(rate, quantum)?;
            audio_service::save(&audio_service::SavedSettings {
                apply_on_startup,
                force_rate: rate,
                force_quantum: quantum,
            })?;
            Ok(if rate == audio_service::FOLLOW && quantum == audio_service::FOLLOW {
                tr!("Following PipeWire defaults.").to_string()
            } else {
                tr!("Overrides applied.").to_string()
            })
        },
        Message::AudioApplied,
    )
}

/// Vor der Umbenennung in JAMMeeter hieß der Autostart-Eintrag
/// `linuxmeeter.desktop`. War er an, wird er durch den neuen ersetzt (mit dem
/// Pfad des laufenden Programms). Danach wird ein Eintrag repariert, der in
/// den Einhängepunkt eines AppImages zeigt. Einmal beim Start, vor `App::new`.
pub fn migrate_autostart() {
    let old = lm_engine::persist::config_home().join("autostart").join("linuxmeeter.desktop");
    if old.exists() && !autostart::enabled() {
        autostart::set(true);
        std::fs::remove_file(&old).ok();
    }
    autostart::repair();
}

/// Engine-Events als iced-Subscription-Stream.
fn tray_stream() -> tokio_stream::wrappers::BroadcastStream<crate::services::tray::TrayEvent> {
    tokio_stream::wrappers::BroadcastStream::new(crate::services::tray::events())
}

fn engine_stream() -> tokio_stream::wrappers::BroadcastStream<EngineEvent> {
    tokio_stream::wrappers::BroadcastStream::new(engine::events())
}

/// Bus-ID als Anzeigename: "A1", "B3".
fn bus_name(bus: BusId) -> String {
    bus.name()
}

/// Anzeigename als Bus-ID zurückparsen.
fn parse_bus(name: &str) -> Option<BusId> {
    BusId::parse(name)
}

/// Busse eines neuen Profils, bis die Engine ihren Zustand meldet.
fn default_bus_ids() -> Vec<String> {
    BusId::DEFAULTS.iter().map(|bus| bus_name(*bus)).collect()
}

/// Runden auf 0.1 dB.
fn round_db(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

/// Pad-Position aus den Color-Bändern eines Strips rekonstruieren.
fn pad_from_eq(strip: &ProtoStrip) -> ColorPadState {
    if strip.eq.bands.len() < 8 {
        return ColorPadState { x: 0.0, y: 0.0 };
    }

    let low = strip.eq.bands[4].gain_db;
    let presence = strip.eq.bands[6].gain_db;
    let high = strip.eq.bands[7].gain_db;

    ColorPadState {
        x: ((high - low) / (2.0 * TILT_DB)).clamp(-1.0, 1.0),
        y: (presence / PRESENCE_DB).clamp(-1.0, 1.0),
    }
}

/// Ein Programm wird von einem virtuellen Kanal auf einen anderen gezogen.
#[derive(Debug, Clone)]
pub struct AppDrag {
    /// Kanal-ID, aus dem es kommt.
    pub from: String,
    pub name: String,
    pub streams: Vec<u32>,
    /// Ganze Anwendung (Kanal merken) oder ein einzelner Stream.
    pub remember: bool,
}

/// Analyse-Ballistik: Anstieg sofort, Abfall höchstens `SPECTRUM_FALL_DB` pro
/// Frame (~30/s) – ruhiger als die rohe FFT, ohne Spitzen zu verschlucken.
const SPECTRUM_FALL_DB: f32 = 1.5;

fn smooth_spectrum(shown: &mut Vec<f32>, new: &[f32]) {
    if shown.len() != new.len() {
        *shown = new.to_vec();
        return;
    }
    for (s, &n) in shown.iter_mut().zip(new) {
        *s = if n >= *s { n } else { (*s - SPECTRUM_FALL_DB).max(n) };
    }
}

#[cfg(test)]
mod spectrum_tests {

    #[test]
    fn only_a_real_width_change_counts_as_dragged() {
        assert!(!super::width_dragged(None, 900.0), "nothing expected yet");
        assert!(!super::width_dragged(Some(1031.0), 1031.0));
        assert!(!super::width_dragged(Some(1031.0), 1030.0), "rounding at fractional scaling");
        assert!(!super::width_dragged(Some(1031.0), 1033.0));
        assert!(super::width_dragged(Some(1031.0), 980.0), "dragged narrower");
        assert!(super::width_dragged(Some(1031.0), 1100.0), "dragged wider");
    }

    use super::*;

    #[test]
    fn spectrum_rises_at_once_and_falls_slowly() {
        let mut shown = vec![-60.0, -20.0];
        smooth_spectrum(&mut shown, &[-30.0, -80.0]);
        assert_eq!(shown, vec![-30.0, -21.5]);
        smooth_spectrum(&mut shown, &[-30.0, -21.0]);
        assert_eq!(shown, vec![-30.0, -21.0]);
    }
}

