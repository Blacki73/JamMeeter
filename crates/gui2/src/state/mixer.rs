#[derive(Debug, Clone)]
pub struct Device {
    /// PipeWire-Node-Name, z. B. "alsa_input.usb-..."
    pub node_name: String,

    /// Anzeigename des Geräts
    pub description: String,

    /// Medienklasse, z. B. "Audio/Source"
    pub media_class: String,
}

#[derive(Debug, Clone)]
pub struct Gate {
    pub threshold_db: f32,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct Compressor {
    pub threshold_db: f32,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct Eq {
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct Route {
    pub bus_id: String,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct Strip {
    pub id: String,
    pub label: String,

    /// "hardware" oder "virtual"
    pub kind: String,

    pub online: bool,
    pub hw_key: Option<String>,
    /// Zuletzt bekannter Gerätename, solange das Gerät fehlt (aus dem Profil).
    pub hw_label: Option<String>,

    pub gain_db: f32,

    pub gate: Gate,
    pub comp: Compressor,
    pub eq: Eq,

    pub routes: Vec<Route>,

    pub mute: bool,
    pub solo: bool,

    /// Ausgänge synchronisieren (SYNC).
    pub sync: bool,

    /// Aktive SYNC-Verzögerungen laut Engine, z. B. ["A1 +243"]; leer = keine.
    pub sync_delays: Vec<String>,

    /// Programme, die gerade in diesen (virtuellen) Kanal spielen.
    pub apps: Vec<AppChip>,

    /// Anzahl eigener Plugins (FX-Knopf) und ob ihre Kette überbrückt ist.
    pub fx_count: usize,
    pub fx_bypass: bool,

    /// Kanalformat (Formatknopf im Kopf).
    pub format: Format,
}

/// Kanalformat eines Kanals oder Busses für den Formatknopf.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Format {
    /// Aktuelles Format (bei Auto: das erkannte).
    pub layout: lm_protocol::ChannelLayout,
    /// Folgt dem Gerät.
    pub auto: bool,
    /// Auto ist möglich (Hardware-Kanal, A-Bus).
    pub can_auto: bool,
    /// Format des zugeordneten Geräts laut Ports, falls bekannt.
    pub device: Option<lm_protocol::ChannelLayout>,
}

/// Ein Programm in der App-Liste eines virtuellen Kanals.
#[derive(Debug, Clone, PartialEq)]
pub struct AppChip {
    pub name: String,
    /// PipeWire-Stream-IDs (für MoveStreams / SetStreamVolume).
    pub streams: Vec<u32>,
    /// Lineare Lautstärke laut PipeWire; `None` = noch unbekannt.
    pub volume: Option<f32>,
    /// Gruppe aufgeklappt (Rechtsklick): die Streams einzeln.
    pub expanded: bool,
    /// Die einzelnen Streams (Titel, eigene Lautstärke).
    pub details: Vec<StreamChip>,
}

/// Ein einzelner Stream einer aufgeklappten Gruppe (z. B. ein Firefox-Tab).
#[derive(Debug, Clone, PartialEq)]
pub struct StreamChip {
    pub id: u32,
    /// `media.name` (Firefox: Seitentitel), sonst „Stream <id>“.
    pub title: String,
    pub volume: Option<f32>,
}

/// Lineare Lautstärke → Reglerposition in Prozent (kubisch wie pavucontrol:
/// 100 % = unverändert, 50 % ≈ −18 dB).
pub fn volume_to_percent(linear: f32) -> f32 {
    linear.max(0.0).cbrt() * 100.0
}

/// Reglerposition in Prozent → lineare Lautstärke.
pub fn percent_to_volume(percent: f32) -> f32 {
    (percent.max(0.0) / 100.0).powi(3)
}

#[cfg(test)]
mod volume_tests {
    use super::*;

    #[test]
    fn percent_scale_is_cubic_and_invertible() {
        assert!((percent_to_volume(100.0) - 1.0).abs() < 1e-6);
        assert!((percent_to_volume(50.0) - 0.125).abs() < 1e-6);
        for p in [0.0, 12.5, 50.0, 73.0, 100.0] {
            assert!((volume_to_percent(percent_to_volume(p)) - p).abs() < 1e-3, "{p}");
        }
    }
}

#[derive(Debug, Clone)]
pub struct Limiter {
    pub threshold_db: f32,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct BusState {
    pub id: String,
    pub label: String,

    /// Zugeordnetes PipeWire-Ausgabegerät.
    pub target_hw_key: Option<String>,
    /// Zuletzt bekannter Gerätename, solange das Gerät fehlt (aus dem Profil).
    pub target_label: Option<String>,

    pub online: bool,
    pub output_connected: bool,

    pub gain_db: f32,
    pub limiter: Limiter,
    pub mute: bool,

    /// Korrektur der Gerätelatenz in ms (für SYNC).
    pub extra_delay_ms: f32,
    /// Von PipeWire gemeldete Latenz des Ausgabegeräts in ms.
    pub device_latency_ms: Option<f32>,

    /// Kanalformat (Formatknopf im Kopf).
    pub format: Format,
    /// Upmix (UPMIX-Knopf, Fenster).
    pub upmix: lm_protocol::UpmixParams,
    /// NET-Knopf, solange der Bus Netzwerk-Sender hat (docs/PlanNetzwerkAudio.md).
    pub net: Option<NetBadge>,
}

/// Netzwerk-Sender eines Busses, für den NET-Knopf.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NetBadge {
    /// Mindestens ein Sender des Busses ist eingeschaltet.
    pub enabled: bool,
    /// Mindestens einer sendet gerade (Modul läuft).
    pub active: bool,
    /// Ziele, eines pro Zeile ("LM-A1 → 192.168.1.20:6980").
    pub targets: Vec<String>,
    /// Netzwerk-Audio ist im Einstellungsdialog ausgeschaltet.
    pub master_off: bool,
}

/// Kompatibilität mit den vorhandenen Komponenten.
pub type Bus = BusState;
pub type StripState = Strip;
pub type DeviceInfo = Device;
