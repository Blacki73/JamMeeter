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

    pub gain_db: f32,

    pub gate: Gate,
    pub comp: Compressor,
    pub eq: Eq,

    pub routes: Vec<Route>,

    pub mute: bool,
    pub solo: bool,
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

    pub online: bool,
    pub output_connected: bool,

    pub gain_db: f32,
    pub limiter: Limiter,
    pub mute: bool,
}

/// Kompatibilität mit den vorhandenen Komponenten.
pub type Bus = BusState;
pub type StripState = Strip;
pub type DeviceInfo = Device;
