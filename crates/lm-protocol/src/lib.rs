//! Shared types between the audio engine and the GUI (`crates/gui2`).
//! Serialization is camelCase; the saved profiles (TOML) use the same keys, so
//! renaming a field or its serde attributes breaks existing profiles.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod midi;
pub use midi::{ControlValue, MidiBinding, MidiConfig, MidiControl, MidiKind, MidiMode, MidiSource, MidiTarget};

/// Kind of output bus: A = hardware output, B = virtual microphone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BusKind {
    A,
    B,
}

/// Most buses a profile can have (A and B together). The RT side keeps
/// fixed per-bus arrays of this size, and routes are a bitmask.
pub const MAX_BUSES: usize = 8;

/// A bus: kind plus number, written "A1", "B3" (serde, profiles, GUI).
/// Ordered A before B, then by number — the order buses are shown and the
/// engine node's ports are created in.
/// `Debug` prints the plain name ("A1") like `Display`: node port names
/// (`bus.a1.FL`) and logs are built from it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId {
    pub kind: BusKind,
    pub n: u8,
}

impl BusId {
    pub const A1: BusId = BusId::new(BusKind::A, 1);
    pub const A2: BusId = BusId::new(BusKind::A, 2);
    pub const B1: BusId = BusId::new(BusKind::B, 1);
    pub const B2: BusId = BusId::new(BusKind::B, 2);
    /// The buses of a new profile.
    pub const DEFAULTS: [BusId; 4] = [BusId::A1, BusId::A2, BusId::B1, BusId::B2];

    pub const fn new(kind: BusKind, n: u8) -> Self {
        Self { kind, n }
    }

    /// A bus (hardware output)?
    pub fn is_a(&self) -> bool {
        self.kind == BusKind::A
    }

    /// "A1", "B3".
    pub fn name(&self) -> String {
        self.to_string()
    }

    /// Parses "A1" … "B99" (also lowercase); `None` for anything else.
    pub fn parse(s: &str) -> Option<BusId> {
        let mut chars = s.chars();
        let kind = match chars.next()?.to_ascii_uppercase() {
            'A' => BusKind::A,
            'B' => BusKind::B,
            _ => return None,
        };
        let digits = chars.as_str();
        if digits.is_empty() || digits.len() > 2 || !digits.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let n: u8 = digits.parse().ok()?;
        (n >= 1).then_some(BusId { kind, n })
    }

    /// Lowercase node-name fragment: `lm.bus.a1`.
    pub fn node_base(&self) -> String {
        format!("lm.bus.{}", self.name().to_lowercase())
    }
}

impl std::fmt::Display for BusId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}{}", self.kind, self.n)
    }
}

impl std::fmt::Debug for BusId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

impl Serialize for BusId {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.name())
    }
}

impl<'de> Deserialize<'de> for BusId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        BusId::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("invalid bus id {s:?}")))
    }
}

pub type StripId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StripKind {
    /// Appears as an Audio/Sink other apps can play into.
    Virtual,
    /// Captures from a hardware (or any existing) source node.
    Hardware,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GateParams {
    pub enabled: bool,
    pub threshold_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub hold_ms: f32,
    /// How far the closed gate lowers the signal (dB, ≤ 0).
    /// [`GATE_RANGE_MIN_DB`] means closed = silent. `default` keeps older
    /// profiles at the −24 dB they always had.
    #[serde(default = "default_gate_range")]
    pub range_db: f32,
}

/// Ducking (BUG-047): while this strip is louder than `threshold_db`, the
/// strips in `targets` are lowered by `depth_db`, gliding in with `attack_ms`
/// and back with `release_ms`. Measured after the strip's effects, before its
/// fader; a muted strip lowers nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuckParams {
    pub enabled: bool,
    pub threshold_db: f32,
    /// How far the targets are lowered (dB, ≤ 0).
    pub depth_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    /// Strips to lower (never the strip itself).
    #[serde(default)]
    pub targets: Vec<StripId>,
}

impl Default for DuckParams {
    fn default() -> Self {
        Self { enabled: false, threshold_db: -30.0, depth_db: -12.0, attack_ms: 20.0, release_ms: 400.0, targets: Vec::new() }
    }
}

/// Gate range by default and of profiles written before the range existed.
pub const GATE_RANGE_DEFAULT_DB: f32 = -24.0;
/// Deepest gate range; at this setting the closed gate is treated as silent.
pub const GATE_RANGE_MIN_DB: f32 = -90.0;

/// serde default `true` (fields added later whose old behaviour was "on").
fn yes() -> bool {
    true
}

fn default_gate_range() -> f32 {
    GATE_RANGE_DEFAULT_DB
}

impl Default for GateParams {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold_db: -40.0,
            attack_ms: 20.0,
            release_ms: 100.0,
            hold_ms: 50.0,
            range_db: GATE_RANGE_DEFAULT_DB,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompParams {
    pub enabled: bool,
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_db: f32,
}

impl Default for CompParams {
    fn default() -> Self {
        Self { enabled: false, threshold_db: -18.0, ratio: 4.0, attack_ms: 20.0, release_ms: 100.0, makeup_db: 0.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EqBandKind {
    LowShelf,
    Peak,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqBand {
    pub kind: EqBandKind,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqParams {
    pub enabled: bool,
    pub bands: Vec<EqBand>,
    /// Gain before the EQ bands, dB. Bypassed with the EQ.
    #[serde(default)]
    pub preamp_db: f32,
}

/// Band indices shown in the EQ panel, 11 in all: 0–3 (the original four)
/// and 8–14; 4–7 belong to the color pad. Fixed so profiles stay compatible.
pub const EQ_USER_BANDS: [usize; 11] = [0, 1, 2, 3, 8, 9, 10, 11, 12, 13, 14];
/// Total bands per strip.
pub const EQ_BAND_COUNT: usize = 15;
/// Preamp range, dB.
pub const EQ_PREAMP_MIN_DB: f32 = -24.0;
pub const EQ_PREAMP_MAX_DB: f32 = 12.0;

impl EqParams {
    /// Defaults of the seven panel bands at 8–14: they fill the gaps between
    /// the four original bands (100 / 400 / 2500 / 8000 Hz), flat.
    pub fn extra_defaults() -> [EqBand; 7] {
        let peak = |freq_hz| EqBand { kind: EqBandKind::Peak, freq_hz, gain_db: 0.0, q: 1.0 };
        [peak(32.0), peak(60.0), peak(200.0), peak(700.0), peak(1300.0), peak(4500.0), peak(16000.0)]
    }

    /// Default of band index `i` (0..EQ_BAND_COUNT).
    pub fn default_band(i: usize) -> EqBand {
        Self::default().bands.get(i).copied().unwrap_or(Self::extra_defaults()[0])
    }

    /// Bands 4..8 are reserved for the voice-color pad (voice-tuned corners),
    /// independent of the four user-facing EQ-panel bands.
    pub fn color_defaults() -> [EqBand; 4] {
        [
            EqBand { kind: EqBandKind::LowShelf, freq_hz: 300.0, gain_db: 0.0, q: 0.7 },
            EqBand { kind: EqBandKind::Peak, freq_hz: 400.0, gain_db: 0.0, q: 0.8 },
            EqBand { kind: EqBandKind::Peak, freq_hz: 3000.0, gain_db: 0.0, q: 0.8 },
            EqBand { kind: EqBandKind::HighShelf, freq_hz: 3500.0, gain_db: 0.0, q: 0.7 },
        ]
    }
}

impl Default for EqParams {
    fn default() -> Self {
        let mut bands = vec![
            EqBand { kind: EqBandKind::LowShelf, freq_hz: 100.0, gain_db: 0.0, q: 0.7 },
            EqBand { kind: EqBandKind::Peak, freq_hz: 400.0, gain_db: 0.0, q: 1.0 },
            EqBand { kind: EqBandKind::Peak, freq_hz: 2500.0, gain_db: 0.0, q: 1.0 },
            EqBand { kind: EqBandKind::HighShelf, freq_hz: 8000.0, gain_db: 0.0, q: 0.7 },
        ];
        bands.extend(Self::color_defaults());
        bands.extend(Self::extra_defaults());
        Self { enabled: false, bands, preamp_db: 0.0 }
    }
}

// ---- channel layouts (surround, docs/PlanMehrkanal.md) -------------------

/// Most channels a strip or bus can have (7.2).
pub const MAX_CHANNELS: usize = 9;

/// A speaker position, named like PipeWire/SPA (`audio.channel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Channel {
    Mono,
    FL,
    FR,
    FC,
    LFE,
    RL,
    RR,
    SL,
    SR,
    LFE2,
}

impl Channel {
    /// SPA name as in port properties (`audio.channel`): "FL", "LFE", "MONO".
    pub fn spa_name(&self) -> &'static str {
        match self {
            Channel::Mono => "MONO",
            Channel::FL => "FL",
            Channel::FR => "FR",
            Channel::FC => "FC",
            Channel::LFE => "LFE",
            Channel::RL => "RL",
            Channel::RR => "RR",
            Channel::SL => "SL",
            Channel::SR => "SR",
            Channel::LFE2 => "LFE2",
        }
    }

    /// From an SPA name (`audio.channel` of a port); `None` for AUX and
    /// positions JAMMeeter has no layout for.
    pub fn from_spa(name: &str) -> Option<Channel> {
        Some(match name {
            "MONO" => Channel::Mono,
            "FL" => Channel::FL,
            "FR" => Channel::FR,
            "FC" => Channel::FC,
            "LFE" => Channel::LFE,
            "RL" => Channel::RL,
            "RR" => Channel::RR,
            "SL" => Channel::SL,
            "SR" => Channel::SR,
            "LFE2" => Channel::LFE2,
            _ => return None,
        })
    }

    /// Low-frequency effects channel (LFE, LFE2)?
    pub fn is_lfe(&self) -> bool {
        matches!(self, Channel::LFE | Channel::LFE2)
    }
}

/// Channel format of a strip or bus. Positions in PipeWire's default order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ChannelLayout {
    #[serde(rename = "1.0")]
    Mono,
    #[default]
    #[serde(rename = "2.0")]
    Stereo,
    #[serde(rename = "2.1")]
    S2_1,
    #[serde(rename = "4.0")]
    Quad,
    #[serde(rename = "4.1")]
    S4_1,
    #[serde(rename = "5.1")]
    S5_1,
    /// 5.1 with side instead of rear surrounds.
    #[serde(rename = "5.1-side")]
    S5_1Side,
    #[serde(rename = "7.1")]
    S7_1,
    #[serde(rename = "7.2")]
    S7_2,
}

impl ChannelLayout {
    pub const ALL: [ChannelLayout; 9] = [
        ChannelLayout::Mono,
        ChannelLayout::Stereo,
        ChannelLayout::S2_1,
        ChannelLayout::Quad,
        ChannelLayout::S4_1,
        ChannelLayout::S5_1,
        ChannelLayout::S5_1Side,
        ChannelLayout::S7_1,
        ChannelLayout::S7_2,
    ];

    pub fn positions(&self) -> &'static [Channel] {
        use Channel::*;
        match self {
            ChannelLayout::Mono => &[Mono],
            ChannelLayout::Stereo => &[FL, FR],
            ChannelLayout::S2_1 => &[FL, FR, LFE],
            ChannelLayout::Quad => &[FL, FR, RL, RR],
            ChannelLayout::S4_1 => &[FL, FR, LFE, RL, RR],
            ChannelLayout::S5_1 => &[FL, FR, FC, LFE, RL, RR],
            ChannelLayout::S5_1Side => &[FL, FR, FC, LFE, SL, SR],
            ChannelLayout::S7_1 => &[FL, FR, FC, LFE, RL, RR, SL, SR],
            ChannelLayout::S7_2 => &[FL, FR, FC, LFE, RL, RR, SL, SR, LFE2],
        }
    }

    pub fn channels(&self) -> usize {
        self.positions().len()
    }

    /// Index of `ch` in [`Self::positions`].
    pub fn index_of(&self, ch: Channel) -> Option<usize> {
        self.positions().iter().position(|c| *c == ch)
    }

    /// The layout of a device from its ports' `audio.channel` names: the
    /// layout with exactly these positions (any order); a "Pro Audio" device
    /// (`AUX0`, `AUX1`, …) by channel count, its channels then taken in
    /// order. `None` when nothing fits (unknown positions, still `UNK`).
    pub fn from_channels(names: &[&str]) -> Option<ChannelLayout> {
        if names.is_empty() {
            return None;
        }
        if names.iter().all(|n| n.starts_with("AUX")) {
            return match names.len() {
                1 => Some(ChannelLayout::Mono),
                2 => Some(ChannelLayout::Stereo),
                3 => Some(ChannelLayout::S2_1),
                4 => Some(ChannelLayout::Quad),
                5 => Some(ChannelLayout::S4_1),
                6 => Some(ChannelLayout::S5_1),
                8 => Some(ChannelLayout::S7_1),
                9 => Some(ChannelLayout::S7_2),
                _ => None,
            };
        }
        let mut chans: Vec<Channel> = names.iter().map(|n| Channel::from_spa(n)).collect::<Option<_>>()?;
        chans.sort_by_key(|c| *c as u8);
        chans.dedup();
        if chans.len() != names.len() {
            return None;
        }
        ChannelLayout::ALL.into_iter().find(|l| {
            let mut p = l.positions().to_vec();
            p.sort_by_key(|c| *c as u8);
            p == chans
        })
    }

    /// Display name: "Mono", "Stereo", "5.1", "5.1 (Side)" (serialized names stay "1.0"/"2.0").
    pub fn label(&self) -> &'static str {
        match self {
            ChannelLayout::Mono => "Mono",
            ChannelLayout::Stereo => "Stereo",
            ChannelLayout::S2_1 => "2.1",
            ChannelLayout::Quad => "4.0",
            ChannelLayout::S4_1 => "4.1",
            ChannelLayout::S5_1 => "5.1",
            ChannelLayout::S5_1Side => "5.1 (Side)",
            ChannelLayout::S7_1 => "7.1",
            ChannelLayout::S7_2 => "7.2",
        }
    }
}

/// How a bus spreads sources with fewer channels over its own (upmix).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UpmixMethod {
    /// Front left/right only (the behaviour before surround support).
    #[default]
    Off,
    /// Surrounds get copies of left/right.
    Copy,
    /// Like PipeWire's `simple`: centre from L+R, LFE low-passed, surrounds copied.
    Simple,
    /// Passive surround decoding, like PipeWire's `psd`: centre from L+R,
    /// surrounds from L−R (low-passed, delayed), LFE low-passed.
    Psd,
}

/// Upmix (and downmix) settings of a bus. Defaults follow PipeWire's
/// `channelmix.*` (lfe-cutoff 150 Hz, fc-cutoff 12 kHz, rear-delay 12 ms).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UpmixParams {
    pub method: UpmixMethod,
    /// Level of the centre derived from L+R (dB).
    pub center_db: f32,
    /// Level of the surrounds (dB).
    pub surround_db: f32,
    /// Level of the LFE derived from L+R (dB).
    pub lfe_db: f32,
    pub lfe_cutoff_hz: f32,
    /// Upper limit of the derived centre (Hz).
    pub fc_cutoff_hz: f32,
    /// Delay of the surrounds in [`UpmixMethod::Psd`] (ms, ≤ [`UPMIX_MAX_REAR_DELAY_MS`]).
    pub rear_delay_ms: f32,
    /// Downmix: mix the LFE of a source into the fronts (−10 dB) when the bus
    /// has no LFE. Off = dropped, as ITU-R BS.775 does.
    pub downmix_lfe: bool,
}

/// Longest surround delay of the upmix.
pub const UPMIX_MAX_REAR_DELAY_MS: f32 = 50.0;

impl Default for UpmixParams {
    fn default() -> Self {
        Self {
            method: UpmixMethod::Off,
            center_db: -3.0,
            surround_db: -3.0,
            lfe_db: 0.0,
            lfe_cutoff_hz: 150.0,
            fc_cutoff_hz: 12_000.0,
            rear_delay_ms: 12.0,
            downmix_lfe: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LimiterParams {
    pub enabled: bool,
    pub threshold_db: f32,
    pub release_ms: f32,
}

impl Default for LimiterParams {
    fn default() -> Self {
        Self { enabled: true, threshold_db: -1.0, release_ms: 50.0 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StripState {
    pub id: StripId,
    pub kind: StripKind,
    pub label: String,
    /// Stable PipeWire identity (`node.name`) of the hardware source, for Hardware strips.
    pub hw_key: Option<String>,
    /// Last known description of `hw_key` ("JBL Grip"), kept in the profile
    /// so the strip can name the device while it is switched off.
    #[serde(default)]
    pub hw_label: Option<String>,
    pub online: bool,
    pub gain_db: f32,
    pub mute: bool,
    pub solo: bool,
    pub routes: BTreeMap<BusId, bool>,
    pub gate: GateParams,
    pub comp: CompParams,
    /// Ducking of other strips (BUG-047); `default` for older profiles.
    #[serde(default)]
    pub duck: DuckParams,
    /// `default` so profiles written before the EQ existed still load.
    #[serde(default)]
    pub eq: EqParams,
    /// Output sync: delay this strip's sends to the faster A buses so it
    /// sounds at the same time on all of them (single-node engine).
    #[serde(default)]
    pub sync: bool,
    /// Send delay the engine applies right now for output sync, per bus (ms,
    /// only buses with a delay > 0). Runtime information, not a setting.
    #[serde(default)]
    pub sync_delay_ms: BTreeMap<BusId, f32>,
    /// Applications currently playing into this (virtual) strip, grouped by
    /// application. Runtime information, not a setting.
    #[serde(default)]
    pub apps: Vec<StripApp>,
    /// User LV2 plugins after the EQ, before the fader, in processing order.
    #[serde(default)]
    pub plugins: Vec<PluginSlot>,
    /// The whole user plugin chain bypassed (FX button).
    #[serde(default)]
    pub fx_bypass: bool,
    /// Order of the strip's effects: the built-in gate, compressor and EQ
    /// and the slots of `plugins`, before the fader (docs/PlanSendReturn.md,
    /// part 3). Empty in older profiles = gate → comp → EQ → plugins; see
    /// [`normalize_chain`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chain: Vec<ChainItem>,
    /// FX preset last loaded into or saved from this strip (shown in the FX
    /// panel; the chain may have been changed since).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fx_preset: Option<String>,
    /// Runtime: latency of the running user plugins (sum of those switched
    /// on, 0 while the chain is bypassed), in ms. SYNC compensates it.
    #[serde(default)]
    pub plugin_latency_ms: f32,
    /// Channel format of the strip (surround, `docs/PlanMehrkanal.md`).
    /// Default 2.0, so older profiles load unchanged.
    #[serde(default)]
    pub layout: ChannelLayout,
    /// Hardware strips: `layout` follows the capture device ("Auto").
    #[serde(default)]
    pub layout_auto: bool,
}

/// One link of a strip's effect chain ([`StripState::chain`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChainItem {
    Gate,
    Comp,
    Eq,
    /// A [`PluginSlot`] by its `slot_id`.
    Slot(u32),
}

impl ChainItem {
    pub const BUILT_IN: [ChainItem; 3] = [ChainItem::Gate, ChainItem::Comp, ChainItem::Eq];

    pub fn is_built_in(self) -> bool {
        !matches!(self, ChainItem::Slot(_))
    }
}

/// `chain` made complete and valid for `plugins`: every built-in effect and
/// every slot exactly once, unknown slots dropped. A missing built-in goes
/// before the next built-in that is there (gate → comp → EQ), else after the
/// last one, else to the front; missing slots go to the end in `plugins`
/// order. An empty chain becomes gate → comp → EQ → plugins.
pub fn normalize_chain(chain: &[ChainItem], plugins: &[PluginSlot]) -> Vec<ChainItem> {
    let mut out: Vec<ChainItem> = Vec::with_capacity(plugins.len() + 3);
    for &item in chain {
        let known = match item {
            ChainItem::Slot(id) => plugins.iter().any(|p| p.slot_id == id),
            _ => true,
        };
        if known && !out.contains(&item) {
            out.push(item);
        }
    }
    for (k, b) in ChainItem::BUILT_IN.into_iter().enumerate() {
        if out.contains(&b) {
            continue;
        }
        let later = ChainItem::BUILT_IN[k + 1..].iter().find_map(|l| out.iter().position(|i| i == l));
        let earlier = ChainItem::BUILT_IN[..k].iter().rev().find_map(|e| out.iter().position(|i| i == e));
        let at = later.or(earlier.map(|e| e + 1)).unwrap_or(0);
        out.insert(at, b);
    }
    for p in plugins {
        if !out.contains(&ChainItem::Slot(p.slot_id)) {
            out.push(ChainItem::Slot(p.slot_id));
        }
    }
    out
}

/// A saved plugin chain (`<config>/fx-presets/<name>.toml`), loadable into
/// any strip of any profile.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FxPreset {
    #[serde(default)]
    pub plugins: Vec<PluginSlot>,
    /// Places of gate/comp/EQ among `plugins` (their slot ids).
    #[serde(default)]
    pub chain: Vec<ChainItem>,
    /// Not offered in gui2's effect switcher (still in the FX window).
    /// Missing in older files = shown; written only when hidden.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub switcher_hidden: bool,
}

/// One user plugin in a strip's chain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSlot {
    /// Stable within the strip (survives reordering and restarts).
    pub slot_id: u32,
    pub uri: String,
    /// Remembered for display while the plugin is not installed.
    pub name: String,
    pub enabled: bool,
    /// Control values the user set (LV2 symbol → value); every other control
    /// stays at the plugin's default.
    #[serde(default)]
    pub params: BTreeMap<String, f32>,
    /// Runtime: the plugin is not installed or failed to load; the slot
    /// passes audio through and stays in the profile.
    #[serde(default)]
    pub missing: bool,
    /// The plugin's internal LV2 state (Turtle, without port values: those
    /// are `params`), e.g. a loaded impulse response file. Taken from the
    /// running plugin, restored when it is instantiated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Set for an external insert ([`EXTERNAL_INSERT_URI`]): the slot sends
    /// to another program (a plugin host) and takes its return.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external: Option<ExternalInsert>,
}

/// `PluginSlot::uri` of an external insert (docs/PlanSendReturn.md): no
/// plugin of ours, the slot's audio leaves the mixer on the engine ports
/// `insert.<strip>.send.*` and comes back on `insert.<strip>.return.*`.
pub const EXTERNAL_INSERT_URI: &str = "jammeeter:external-insert";

impl PluginSlot {
    /// An external insert (send/return to another program).
    pub fn is_external(&self) -> bool {
        self.uri == EXTERNAL_INSERT_URI
    }

    /// A new external insert slot.
    pub fn external(slot_id: u32, name: &str) -> Self {
        Self {
            slot_id,
            uri: EXTERNAL_INSERT_URI.to_string(),
            name: name.to_string(),
            enabled: true,
            params: BTreeMap::new(),
            missing: false,
            state: None,
            external: Some(ExternalInsert::default()),
        }
    }
}

/// Where an external insert sends to and returns from.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalInsert {
    /// Node whose inputs get the send (a `DeviceInfo::program` with class
    /// `Audio/Sink`); `None` = connected by hand (patchbay).
    #[serde(default)]
    pub send_to: Option<String>,
    /// Node whose outputs come back; `None` = connected by hand.
    #[serde(default)]
    pub return_from: Option<String>,
    /// Round trip (ms), measured or entered: counts as the slot's latency
    /// for SYNC.
    #[serde(default)]
    pub latency_ms: f32,
    /// Runtime: something is linked to the return ports. Without, the slot
    /// passes its input on (no silence).
    #[serde(default, skip_serializing)]
    pub connected: bool,
}

/// One application playing into a virtual strip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StripApp {
    /// `application.name`, else the stream's description / node name.
    pub name: String,
    /// PipeWire global ids of its playback streams on this strip (transient:
    /// only for `MoveStreams` right away, never persisted).
    pub streams: Vec<u32>,
    /// Current linear volume of its streams (the loudest one; they differ
    /// once set one by one), `None` while unknown.
    #[serde(default)]
    pub volume: Option<f32>,
    /// Each stream on its own, in `streams` order (shown when the group is
    /// opened: title, own volume, moved alone).
    #[serde(default)]
    pub details: Vec<AppStream>,
}

/// One playback stream of an application (e.g. one Firefox tab).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStream {
    /// PipeWire global id (transient).
    pub id: u32,
    /// `media.name` (Firefox: the page title), `None` while unknown.
    #[serde(default)]
    pub title: Option<String>,
    /// Linear volume, `None` while unknown.
    #[serde(default)]
    pub volume: Option<f32>,
}

impl StripState {
    /// Base node name; virtual strips' sink node carries this name directly.
    pub fn node_base(&self) -> String {
        format!("lm.strip.{}", self.id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BusState {
    pub id: BusId,
    pub label: String,
    /// `node.name` of the hardware sink this bus feeds (A buses). None = virtual source (B buses).
    pub target_hw_key: Option<String>,
    /// Last known description of `target_hw_key`, kept in the profile so the
    /// bus can name the device while it is switched off.
    #[serde(default)]
    pub target_label: Option<String>,
    pub online: bool,
    pub gain_db: f32,
    pub mute: bool,
    pub limiter: LimiterParams,
    /// Extra delay of this output (ms) for strips with output sync, on top of
    /// the automatic alignment: "the speakers are still early → +30". May be
    /// negative (less than automatic); the applied delay never drops below 0.
    /// (Replaces `latencyOffsetMs`, which meant a device latency correction;
    /// old values are deliberately dropped, their meaning was inverted.)
    #[serde(default)]
    pub extra_delay_ms: f32,
    /// Latency the output device reports through PipeWire (ms). Runtime
    /// information from the engine; not meaningful in a saved profile.
    #[serde(default)]
    pub device_latency_ms: Option<f32>,
    /// Channel format of the bus. Default 2.0.
    #[serde(default)]
    pub layout: ChannelLayout,
    /// A buses: `layout` follows the output device ("Auto").
    #[serde(default)]
    pub layout_auto: bool,
    /// How sources with fewer channels (mono, stereo) are spread over a
    /// surround bus, and the downmix's LFE option.
    #[serde(default)]
    pub upmix: UpmixParams,
}

impl BusState {
    pub fn node_base(&self) -> String {
        self.id.node_base()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub node_name: String,
    pub description: String,
    pub media_class: String,
    pub serial: u64,
    pub channels: u32,
    /// Layout of the device from its ports (`ChannelLayout::from_channels`).
    #[serde(default)]
    pub layout: Option<ChannelLayout>,
    /// Another program (a plugin host such as Carla, a JACK client, a
    /// virtual device of another program), no hardware. Listed once per
    /// direction: `Audio/Sink` for its inputs, `Audio/Source` for its outputs.
    #[serde(default)]
    pub program: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub strips: Vec<StripState>,
    pub buses: Vec<BusState>,
    pub devices: Vec<DeviceInfo>,
    pub profile_name: String,
    /// True while jammeeter's System strip is the system default output.
    pub take_default_output: bool,
    /// Whether [`EngineCommand::AddStrip`] / [`EngineCommand::RemoveStrip`] are
    /// supported. Always true since the single-node engine is the only one;
    /// kept so the GUI contract does not change.
    #[serde(default)]
    pub can_edit_strips: bool,
    /// JAMMeeter did not shut down cleanly while user plugins ran: they
    /// were all switched off (and are loaded only when switched on again).
    /// Shown until [`EngineCommand::DismissPluginsSafeMode`].
    #[serde(default)]
    pub plugins_safe_mode: bool,
    /// Names of all saved profiles (sorted); `profile_name` is the active one.
    #[serde(default)]
    pub profiles: Vec<String>,
    /// Names of all saved FX presets (sorted), for every strip and profile.
    #[serde(default)]
    pub fx_presets: Vec<String>,
    /// The presets of `fx_presets` not shown in the effect switcher
    /// (`FxPreset::switcher_hidden`).
    #[serde(default)]
    pub fx_presets_hidden: Vec<String>,
    /// Network audio (VBAN) switched on: the main switch, global for all
    /// profiles (`config.toml`). Off = no module loaded, no port open.
    #[serde(default)]
    pub network_enabled: bool,
    /// The active profile's network senders and receivers (kept while
    /// `network_enabled` is off, but then not loaded).
    #[serde(default)]
    pub network: NetworkConfig,
    /// What of `network` actually runs (runtime, from the engine).
    #[serde(default)]
    pub network_status: NetworkStatus,
    /// MIDI control switched on: the main switch, global for all profiles
    /// (`config.toml`, default on; docs/PlanMidiLearn.md).
    #[serde(default)]
    pub midi_enabled: bool,
    /// The active profile's MIDI bindings and options.
    #[serde(default)]
    pub midi: MidiConfig,
    /// Connected MIDI devices (controller ports `lm.midi` listens to), by
    /// name as bindings keep it. Runtime, from the engine.
    #[serde(default)]
    pub midi_devices: Vec<String>,
    /// Plugin formats whose host is switched on (global, `config.toml`;
    /// default LV2 only). Slots of other formats stay in the profile but do
    /// not run.
    #[serde(default = "default_plugin_formats")]
    pub plugin_formats: Vec<PluginFormat>,
    /// Formats whose plugin scan is still running (runtime).
    #[serde(default)]
    pub plugin_scanning: Vec<PluginFormat>,
    /// Plugin files that crashed JAMMeeter while being scanned; skipped
    /// until they change or [`EngineCommand::RescanPlugins`] (runtime).
    #[serde(default)]
    pub plugin_blocked: Vec<String>,
}

/// LV2 on, everything else off.
pub fn default_plugin_formats() -> Vec<PluginFormat> {
    vec![PluginFormat::Lv2]
}

/// Runtime state of network audio.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkStatus {
    /// Ids of the senders whose module runs.
    pub active_sends: Vec<u32>,
    /// Ids of the receivers whose module runs.
    pub active_receivers: Vec<u32>,
    /// Another program's VBAN receiver is in the graph: one of them may get
    /// the packets meant for the other (two receivers on one port load
    /// without an error).
    pub foreign_receiver: bool,
}

// ---- network audio (VBAN, docs/PlanNetzwerkAudio.md) --------------------------

/// The usual VBAN UDP port.
pub const VBAN_PORT: u16 = 6980;
/// Longest VBAN stream name (the protocol's fixed 16-byte field).
pub const VBAN_NAME_MAX: usize = 16;
/// Receive buffer bounds (ms): below ~5 ms packets arrive too unevenly,
/// above a second it is no longer live audio.
pub const VBAN_LATENCY_MIN_MS: u32 = 5;
pub const VBAN_LATENCY_MAX_MS: u32 = 1000;

/// Sample format a sender puts on the wire. Receivers take whatever arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VbanFormat {
    /// 16 bit integer: half the data rate, plenty for listening.
    #[default]
    S16,
    S24,
    F32,
}

/// A bus that additionally sends its output over the network.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VbanSend {
    /// Stable within a profile (node name `lm.vban.send.<id>`).
    pub id: u32,
    pub bus: BusId,
    /// VBAN stream name the receiver selects (ASCII, at most [`VBAN_NAME_MAX`]).
    pub stream_name: String,
    /// Destination IP address (unicast or broadcast); empty = not set yet,
    /// nothing is sent.
    #[serde(default)]
    pub host: String,
    #[serde(default = "vban_port")]
    pub port: u16,
    #[serde(default)]
    pub format: VbanFormat,
    #[serde(default = "yes")]
    pub enabled: bool,
}

/// Listens on one UDP port; every stream arriving there becomes a device
/// (`DeviceInfo` with `hw_key` [`vban_hw_key`]) a hardware strip can pick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VbanReceiver {
    /// Stable within a profile.
    pub id: u32,
    #[serde(default = "vban_port")]
    pub port: u16,
    /// Network buffer (ms): the receive latency (docs/PlanNetzwerkAudio.md,
    /// phase 0: arrives this late, ±1 ms).
    #[serde(default = "vban_latency")]
    pub latency_ms: u32,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Catch format changes: the engine takes the UDP port itself, reads
    /// every packet's format and restarts a stream's PipeWire receiver when
    /// it changes (PipeWire's `vban-recv` keeps a stream's first format and
    /// plays noise after a change). Off = the module listens directly.
    #[serde(default)]
    pub format_guard: bool,
}

impl Default for VbanReceiver {
    fn default() -> Self {
        Self { id: 1, port: VBAN_PORT, latency_ms: vban_latency(), enabled: true, format_guard: false }
    }
}

/// A profile's network senders and receivers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkConfig {
    #[serde(default)]
    pub sends: Vec<VbanSend>,
    /// Default: one receiver on [`VBAN_PORT`], so switching network audio on
    /// is enough to receive.
    #[serde(default = "default_receivers")]
    pub receivers: Vec<VbanReceiver>,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self { sends: Vec::new(), receivers: default_receivers() }
    }
}

fn vban_port() -> u16 {
    VBAN_PORT
}

fn vban_latency() -> u32 {
    50
}

fn default_receivers() -> Vec<VbanReceiver> {
    vec![VbanReceiver::default()]
}

/// `hw_key` of a received stream: its VBAN stream name and sender address.
/// The PipeWire node name carries the sender's (random) source port and
/// changes whenever the sender restarts; this does not.
pub fn vban_hw_key(stream_name: &str, ip: &str) -> String {
    format!("vban:{stream_name}@{ip}")
}

/// A usable VBAN stream name: trimmed, 1–16 characters of printable ASCII.
/// The error is for the user (German, like the GUI).
pub fn clean_vban_name(name: &str) -> Result<String, &'static str> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Der Streamname ist leer.");
    }
    if !name.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
        return Err("Der Streamname darf nur ASCII-Zeichen enthalten (keine Umlaute).");
    }
    if name.len() > VBAN_NAME_MAX {
        return Err("Der Streamname ist zu lang (höchstens 16 Zeichen).");
    }
    Ok(name.to_string())
}

/// A usable destination address: an IPv4 or IPv6 address (no host names:
/// the module takes addresses only). Error for the user, German.
pub fn clean_vban_host(host: &str) -> Result<String, &'static str> {
    let host = host.trim();
    match host.parse::<std::net::IpAddr>() {
        Ok(ip) if ip.is_unspecified() => Err("0.0.0.0 ist kein Ziel."),
        Ok(ip) => Ok(ip.to_string()),
        Err(_) => Err("Keine gültige IP-Adresse (z. B. 192.168.1.20)."),
    }
}

impl VbanSend {
    /// Complete enough to be loaded: a valid address, name and port.
    pub fn is_ready(&self) -> bool {
        self.port != 0 && clean_vban_host(&self.host).is_ok() && clean_vban_name(&self.stream_name).is_ok()
    }
}

impl NetworkConfig {
    /// Repair what a hand-edited or older profile may contain: senders on
    /// buses that no longer exist go, ids become unique, names and
    /// addresses are cleaned (invalid ones stay, but the entry is not
    /// ready), receivers keep one entry per port and a sane buffer.
    pub fn sanitize(&mut self, buses: &[BusId]) {
        self.sends.retain(|s| buses.contains(&s.bus));
        let mut seen = std::collections::BTreeSet::new();
        let mut next = self.sends.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        for s in &mut self.sends {
            if !seen.insert(s.id) {
                s.id = next;
                next += 1;
            }
            if let Ok(n) = clean_vban_name(&s.stream_name) {
                s.stream_name = n;
            }
            if let Ok(h) = clean_vban_host(&s.host) {
                s.host = h;
            }
        }
        let mut ports = std::collections::BTreeSet::new();
        self.receivers.retain(|r| r.port != 0 && ports.insert(r.port));
        let mut seen = std::collections::BTreeSet::new();
        let mut next = self.receivers.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        for r in &mut self.receivers {
            if !seen.insert(r.id) {
                r.id = next;
                next += 1;
            }
            r.latency_ms = r.latency_ms.clamp(VBAN_LATENCY_MIN_MS, VBAN_LATENCY_MAX_MS);
        }
    }

    /// A new sender for `bus` (not ready until the user sets an address):
    /// next free id, stream name from the bus ("JAM-A1").
    pub fn new_send(&self, bus: BusId) -> VbanSend {
        VbanSend {
            id: self.sends.iter().map(|s| s.id).max().unwrap_or(0) + 1,
            bus,
            stream_name: format!("JAM-{bus}"),
            host: String::new(),
            port: VBAN_PORT,
            format: VbanFormat::default(),
            enabled: true,
        }
    }

    /// A new receiver on the next port not in use (6980, 6981, …).
    pub fn new_receiver(&self) -> VbanReceiver {
        let mut port = VBAN_PORT;
        while self.receivers.iter().any(|r| r.port == port) {
            port = port.wrapping_add(1).max(1);
        }
        VbanReceiver {
            id: self.receivers.iter().map(|r| r.id).max().unwrap_or(0) + 1,
            port,
            ..VbanReceiver::default()
        }
    }
}

// ---- user plugins (LV2) -----------------------------------------------------

/// How a plugin parameter is shown and edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ParamKind {
    /// Continuous, linear scale.
    Float,
    /// Continuous, logarithmic scale (frequencies, linear gains).
    Log,
    /// Whole numbers.
    Int,
    /// On/off (0 or 1).
    Toggle,
    /// One of [`ParamInfo::choices`].
    Enum,
}

/// A named value of an [`ParamKind::Enum`] parameter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParamChoice {
    pub value: f32,
    pub label: String,
}

/// One control input of an LV2 plugin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParamInfo {
    /// The parameter's stable identity in profiles: the LV2 port symbol, or
    /// a CLAP parameter's numeric id as text.
    pub symbol: String,
    pub name: String,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub kind: ParamKind,
    /// Named values (enumerations; empty otherwise).
    #[serde(default)]
    pub choices: Vec<ParamChoice>,
    /// Short unit for display ("dB", "Hz", "ms", "%"), when the plugin says.
    #[serde(default)]
    pub unit: Option<String>,
}

/// Plugin format of a user plugin. Each format has its own host, switched
/// on in the settings (`AppState::plugin_formats`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginFormat {
    #[default]
    Lv2,
    Clap,
}

impl PluginFormat {
    /// Every format, in the order the GUI lists them.
    pub const ALL: [PluginFormat; 2] = [PluginFormat::Lv2, PluginFormat::Clap];

    /// Prefix of a CLAP plugin's key (`clap:<plugin id>`).
    pub const CLAP_PREFIX: &'static str = "clap:";

    /// The format of a plugin key (`PluginInfo::uri`, `PluginSlot::uri`):
    /// `clap:<id>` is CLAP, anything else an LV2 URI.
    pub fn of_uri(uri: &str) -> Self {
        if uri.starts_with(Self::CLAP_PREFIX) { PluginFormat::Clap } else { PluginFormat::Lv2 }
    }

    /// Short name shown in the GUI.
    pub fn label(self) -> &'static str {
        match self {
            PluginFormat::Lv2 => "LV2",
            PluginFormat::Clap => "CLAP",
        }
    }
}

/// One installed plugin as the catalog lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    /// Stable key: the LV2 URI, or `clap:<plugin id>`.
    pub uri: String,
    pub name: String,
    #[serde(default)]
    pub author: Option<String>,
    /// Most specific LV2 class ("Reverb Plugin", "Dynamics Plugin" …).
    pub class: String,
    /// Whether it can be inserted into a strip.
    pub compatible: bool,
    /// Why not, when `compatible` is false.
    #[serde(default)]
    pub reason: Option<String>,
    /// Control inputs shown in the parameter view.
    pub params: Vec<ParamInfo>,
    /// The plugin reports its latency (lookahead) through a control output.
    #[serde(default)]
    pub reports_latency: bool,
    /// The plugin has its own window (an X11 LV2 UI) that `OpenPluginUi` can show.
    #[serde(default)]
    pub ui: bool,
    /// Mono plugin (1 → 1): runs as two instances in a strip, one per channel.
    #[serde(default)]
    pub mono: bool,
    #[serde(default)]
    pub format: PluginFormat,
}

/// One batched meter update, ~30/s. Channel layout: [peakL, peakR, rmsL, rmsR]
/// in dBFS; entries follow `AppState.strips` / `AppState.buses` order.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeterFrame {
    pub seq: u32,
    /// Per strip `[peak FL, peak FR, rms FL, rms FR]` in dBFS (the first two
    /// channels of its layout; a mono strip shows its channel on both).
    pub strips: Vec<[f32; 4]>,
    pub buses: Vec<[f32; 4]>,
    /// Channels beyond the first two, `[peak, rms]` each, in layout order
    /// (index as in `strips`; empty for mono and stereo).
    #[serde(default)]
    pub strip_extra: Vec<Vec<[f32; 2]>>,
    #[serde(default)]
    pub bus_extra: Vec<Vec<[f32; 2]>>,
}

/// A strip or a bus, as sent by the frontend: `{"strip": 3}` or `{"bus": "A1"}`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Target {
    Strip { strip: StripId },
    Bus { bus: BusId },
}

/// Commands into the engine thread.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EngineCommand {
    SetGain { target: Target, db: f32 },
    SetMute { target: Target, mute: bool },
    SetSolo { strip: StripId, solo: bool },
    /// Ducking of a strip: parameters and the strips it lowers (BUG-047).
    SetDuckParams { strip: StripId, params: DuckParams },
    SetRoute { strip: StripId, bus: BusId, on: bool },
    SetGateParams { strip: StripId, params: GateParams },
    SetCompParams { strip: StripId, params: CompParams },
    SetEqParams { strip: StripId, params: EqParams },
    SetLimiterParams { bus: BusId, params: LimiterParams },
    /// Point a hardware strip at a different capture device (module reload).
    SetStripDevice { strip: StripId, hw_key: String },
    /// Point an A-bus at a different output device (module reload).
    SetBusTarget { bus: BusId, hw_key: String },
    /// Append a new input strip of `kind`. Hardware strips start without a
    /// capture device; virtual strips get their own virtual sink. Single-node
    /// engine only (see `AppState::can_edit_strips`).
    AddStrip { kind: StripKind },
    /// Add a bus of this kind with the next free number (at most
    /// [`MAX_BUSES`]). A: outputs to a hardware sink (the default output
    /// until one is chosen); B: gets its own virtual microphone.
    AddBus { kind: BusKind },
    /// Remove a bus, its routes and (B) its virtual microphone. The last bus
    /// is never removed.
    RemoveBus { bus: BusId },
    /// Remove an input strip, its routes and (virtual) its sink.
    RemoveStrip { strip: StripId },
    /// Rename a strip. For a virtual strip the system device ("JAM <label>")
    /// follows immediately when nothing plays into it, otherwise at next start.
    SetStripLabel { strip: StripId, label: String },
    /// Rename a bus. For a B bus the virtual microphone ("JAM <label>")
    /// follows immediately when nothing records from it, otherwise at next
    /// start; A buses only change the label.
    SetBusLabel { bus: BusId, label: String },
    /// Channel format of a strip; `None` = Auto (hardware strips: as the
    /// capture device). Recreates the engine node, and for a virtual strip
    /// its device; the streams playing into it are moved back.
    SetStripLayout { strip: StripId, layout: Option<ChannelLayout> },
    /// Channel format of a bus; `None` = Auto (A buses: as the output
    /// device). Recreates the engine node, and for a B bus its virtual
    /// microphone.
    SetBusLayout { bus: BusId, layout: Option<ChannelLayout> },
    /// Upmix/downmix settings of a bus. Like gains, answered with no `State`.
    SetBusUpmix { bus: BusId, params: UpmixParams },
    /// Move playback streams (global ids from `StripApp::streams`) into a
    /// virtual strip, like `pactl move-sink-input`. `remember`: the strip
    /// becomes the application's place (its later streams, restarts); false
    /// for one stream moved out of its group.
    MoveStreams {
        streams: Vec<u32>,
        strip: StripId,
        #[serde(default = "yes")]
        remember: bool,
    },
    /// Linear volume of playback streams (an application's volume, like
    /// pavucontrol); 1.0 = unchanged.
    SetStreamVolume { streams: Vec<u32>, volume: f32 },
    /// Live spectrum analysis (single-node engine) for one strip, or off.
    SetAnalyzer { strip: Option<StripId> },
    /// Output sync on/off for a strip (single-node engine).
    SetStripSync { strip: StripId, on: bool },
    /// Extra delay of a bus in ms for output-sync strips.
    SetBusExtraDelay { bus: BusId, ms: f32 },
    /// Make the System strip the system-wide default output (VoiceMeeter
    /// style: all desktop audio flows through the mixer), or restore the
    /// previous hardware default.
    SetDefaultOutput { on: bool },
    /// Start/stop the 30 Hz meter drain. Every frame costs a script evaluation
    /// in the webview, so a mixer sitting in the tray stops paying for meters
    /// nobody can see. Audio is unaffected either way.
    SetMetersEnabled { on: bool },
    /// Ask for the plugin catalog (answered with `EngineEvent::PluginCatalog`
    /// once the LV2 scan is done).
    ListPlugins,
    /// Insert an LV2 plugin into a strip's chain at `index` (`None`: append).
    AddPlugin { strip: StripId, uri: String, index: Option<usize> },
    RemovePlugin { strip: StripId, slot: u32 },
    /// Move a plugin to position `index` of its chain.
    MovePlugin { strip: StripId, slot: u32, index: usize },
    /// Move a link of the whole effect chain (built-in or plugin) to
    /// position `index` of `StripState::chain`.
    MoveChainItem { strip: StripId, item: ChainItem, index: usize },
    SetPluginEnabled { strip: StripId, slot: u32, enabled: bool },
    /// One control value. Like gains, answered with no `State` event.
    SetPluginParam { strip: StripId, slot: u32, symbol: String, value: f32 },
    /// Every control of the plugin back to its default.
    ResetPlugin { strip: StripId, slot: u32 },
    /// Bypass a strip's whole user plugin chain.
    SetFxBypass { strip: StripId, bypass: bool },
    /// Insert an external insert (send/return to another program) at
    /// `index` (`None`: append). One per strip; recreates the engine node.
    AddExternalInsert { strip: StripId, index: Option<usize> },
    /// Where an external insert sends to and returns from (`None` = by hand).
    SetExternalInsert { strip: StripId, slot: u32, send_to: Option<String>, return_from: Option<String> },
    /// The external insert's round trip for SYNC, entered by hand.
    SetExternalLatency { strip: StripId, slot: u32, latency_ms: f32 },
    /// Send a click through the external insert and time its return
    /// (answered with `EngineEvent::ExternalLatency`).
    MeasureExternalLatency { strip: StripId, slot: u32 },
    /// Show / close the plugin's own window (`PluginInfo::ui`).
    OpenPluginUi { strip: StripId, slot: u32 },
    /// The user read the safe-mode notice (`AppState::plugins_safe_mode`).
    DismissPluginsSafeMode,
    /// Switch a plugin format's host on or off (global, saved in
    /// `config.toml`). Answered with `State` and, once its scan is done,
    /// `PluginCatalog`.
    SetPluginFormat { format: PluginFormat, on: bool },
    /// Scan a format's plugins again from scratch (CLAP: forget the cache
    /// and the blocked files).
    RescanPlugins { format: PluginFormat },
    /// Switch to a saved profile. The current one is saved first.
    SwitchProfile { name: String },
    /// Create a profile from the factory configuration (as on first start)
    /// and switch to it.
    NewProfile { name: String },
    /// Copy profile `from` (the active one: as it is now) to `to` and switch to it.
    CopyProfile { from: String, to: String },
    RenameProfile { from: String, to: String },
    /// Delete a profile. Deleting the active one switches to another first;
    /// the last profile cannot be deleted.
    DeleteProfile { name: String },
    /// Save the strip's plugin chain (plugins with values and state, the
    /// external insert, the places of gate/comp/EQ) as FX preset `name`;
    /// an existing preset of that name is overwritten.
    SaveFxPreset { strip: StripId, name: String },
    /// Replace the strip's plugin chain by FX preset `name`.
    LoadFxPreset { strip: StripId, name: String },
    /// Rename an FX preset; fails if `to` exists.
    RenameFxPreset { from: String, to: String },
    DeleteFxPreset { name: String },
    /// Show FX preset `name` in gui2's effect switcher or not (saved in
    /// the preset file).
    SetFxPresetInSwitcher { name: String, shown: bool },
    ClosePluginUi { strip: StripId, slot: u32 },
    /// Network audio (VBAN) on or off, for all profiles. Off unloads every
    /// sender and receiver; the entries stay.
    SetNetworkEnabled { on: bool },
    /// Add a sender for `bus` (`NetworkConfig::new_send`; sends nothing
    /// until it has an address).
    AddVbanSend { bus: BusId },
    /// Replace the sender with `send.id`. Invalid names or addresses are
    /// refused with `NetworkError`.
    UpdateVbanSend { send: VbanSend },
    RemoveVbanSend { id: u32 },
    /// Add a receiver on the next free port (`NetworkConfig::new_receiver`).
    AddVbanReceiver,
    /// Replace the receiver with `receiver.id`. A port another receiver
    /// uses is refused with `NetworkError`.
    UpdateVbanReceiver { receiver: VbanReceiver },
    RemoveVbanReceiver { id: u32 },
    /// MIDI control on or off, for all profiles (docs/PlanMidiLearn.md).
    /// Off removes `lm.midi`; the bindings stay.
    SetMidiEnabled { on: bool },
    /// Learn: the next control change or key press of any MIDI device is
    /// bound to `target` (`EngineEvent::MidiLearned`). `None` stops waiting.
    MidiLearn { target: Option<MidiTarget> },
    /// Soft takeover on or off for the active profile.
    SetMidiSoftTakeover { on: bool },
    /// Replace binding `index` of the active profile (mode, device).
    UpdateMidiBinding { index: usize, binding: MidiBinding },
    RemoveMidiBinding { index: usize },
    /// Remove every binding of one control, or all (`None`).
    ClearMidiBindings { target: Option<MidiTarget> },
    Shutdown,
}

/// Events out of the engine thread.
// `State` is large, but events cross a channel a few dozen times a second,
// moved, never stored in bulk: boxing it would only add an allocation.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EngineEvent {
    /// Full snapshot; sent on startup and after any state-affecting change.
    State(AppState),
    Meters(MeterFrame),
    /// Live spectrum of the strip whose analyzer is on (see `SetAnalyzer`).
    Spectrum(SpectrumFrame),
    /// Levels around the dynamics of the analysed strip, every meter tick
    /// (see `SetAnalyzer`).
    Dynamics(DynamicsFrame),
    /// Installed LV2 plugins, once the background scan is done and on
    /// `ListPlugins`.
    PluginCatalog(Vec<PluginInfo>),
    /// A plugin could not be inserted or was switched off by the engine.
    PluginError { strip: StripId, slot: Option<u32>, message: String },
    /// Result of `MeasureExternalLatency`: the round trip in ms, `None` when
    /// no click came back (not connected, switched off, silent host).
    ExternalLatency { strip: StripId, slot: u32, latency_ms: Option<f32> },
    /// A control was moved in the plugin's own window (already applied and
    /// stored; the FX panel follows).
    PluginParam { strip: StripId, slot: u32, symbol: String, value: f32 },
    /// The plugin's own window opened / closed (by the user or the engine).
    PluginUi { strip: StripId, slot: u32, open: bool },
    /// Processing load of every running user plugin, ~3 times a second.
    PluginLoad(Vec<PluginLoad>),
    /// A profile command failed (name taken, invalid …); message for the user.
    ProfileError { message: String },
    /// An FX preset command failed; message for the user.
    FxPresetError { message: String },
    /// A network command was refused or a VBAN module could not be loaded;
    /// message for the user.
    NetworkError { message: String },
    /// A MIDI binding was learned (`MidiLearn`) and is in the profile; a
    /// `State` follows.
    MidiLearned { binding: MidiBinding },
    /// MIDI moved a control (already applied in the engine). Gains and
    /// effect knobs send no `State`, so the GUI follows from this.
    MidiControl { target: MidiTarget, value: ControlValue },
    /// The MIDI input could not be created; message for the user.
    MidiError { message: String },
}

/// How much of the audio's duration a user plugin took to process it, at
/// most, over the last ~0.3 s (1.0 = as long as the audio itself lasts).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginLoad {
    pub strip: StripId,
    pub slot: u32,
    pub load: f32,
    /// Latency the plugin reports (ms); 0 when it reports none.
    #[serde(default)]
    pub latency_ms: f32,
}

/// Peak level (dBFS, louder channel, over one ~33 ms meter tick) of a strip
/// before its gate, after the gate (= compressor input) and after gate +
/// compressor (before the EQ). Feeds the level histories and live operating
/// points of the dynamics panel's gate and compressor graphs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamicsFrame {
    pub strip: StripId,
    pub input_db: f32,
    pub gate_db: f32,
    pub output_db: f32,
    /// At the compressor's input (= `gate_db` while it follows the gate).
    #[serde(default)]
    pub comp_in_db: f32,
}

/// Points per spectrum, log-spaced from [`SPECTRUM_FMIN`] to [`SPECTRUM_FMAX`].
pub const SPECTRUM_POINTS: usize = 160;
pub const SPECTRUM_FMIN: f32 = 20.0;
pub const SPECTRUM_FMAX: f32 = 20_000.0;

/// Frequency of spectrum point `i`.
pub fn spectrum_freq(i: usize) -> f32 {
    SPECTRUM_FMIN * (SPECTRUM_FMAX / SPECTRUM_FMIN).powf(i as f32 / (SPECTRUM_POINTS - 1) as f32)
}

/// Spectrum before and after a strip's EQ, dBFS per point (a full-scale sine
/// reads 0 dB), [`SPECTRUM_POINTS`] each.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpectrumFrame {
    pub strip: StripId,
    pub pre: Vec<f32>,
    pub post: Vec<f32>,
}

#[cfg(test)]
mod tests {
    use super::ChainItem::{Comp, Eq as EqI, Gate, Slot};

    fn slots(ids: &[u32]) -> Vec<super::PluginSlot> {
        ids.iter().map(|&id| super::PluginSlot::external(id, "x")).collect()
    }

    #[test]
    fn chain_is_completed_and_cleaned() {
        let p = slots(&[3, 5]);
        // Old profile: the former fixed order.
        assert_eq!(super::normalize_chain(&[], &p), [Gate, Comp, EqI, Slot(3), Slot(5)]);
        // Kept as it is, duplicates and unknown slots dropped.
        assert_eq!(
            super::normalize_chain(&[Slot(5), EqI, Gate, Slot(9), Comp, Slot(3), Gate], &p),
            [Slot(5), EqI, Gate, Comp, Slot(3)]
        );
        // A missing built-in goes before the next one, a missing slot to the end.
        assert_eq!(super::normalize_chain(&[Slot(3), EqI, Gate], &p), [Slot(3), Comp, EqI, Gate, Slot(5)]);
        assert_eq!(super::normalize_chain(&[Slot(3), Gate], &p), [Slot(3), Gate, Comp, EqI, Slot(5)]);
        // Round trip through TOML-like JSON.
        let json = serde_json::to_string(&[Gate, Slot(3)]).unwrap();
        assert_eq!(json, r#"["gate",{"slot":3}]"#);
    }

    use super::*;

    fn strip(id: StripId, kind: StripKind) -> StripState {
        StripState {
            id,
            kind,
            label: "Test".into(),
            hw_key: None,
            hw_label: None,
            online: true,
            gain_db: 0.0,
            mute: false,
            solo: false,
            routes: BusId::DEFAULTS.iter().map(|b| (*b, false)).collect(),
            gate: GateParams::default(),
            comp: CompParams::default(),
            duck: Default::default(),
            eq: EqParams::default(),
            sync: false,
            sync_delay_ms: Default::default(),
            apps: Vec::new(),
            plugins: Vec::new(),
            fx_bypass: false,
            fx_preset: None,
            chain: Vec::new(),
            plugin_latency_ms: 0.0,
            layout: ChannelLayout::Stereo,
            layout_auto: false,
        }
    }

    fn bus(id: BusId, target: Option<&str>) -> BusState {
        BusState {
            id,
            label: "Test".into(),
            target_hw_key: target.map(String::from),
            target_label: None,
            online: true,
            gain_db: 0.0,
            mute: false,
            limiter: LimiterParams::default(),
            extra_delay_ms: 0.0,
            device_latency_ms: None,
            layout: ChannelLayout::Stereo,
            layout_auto: false,
            upmix: UpmixParams::default(),
        }
    }

    // ---- node naming: the identity profiles, routes, and taps all key on ----

    #[test]
    fn bus_node_names_are_lowercase() {
        assert_eq!(BusId::A1.node_base(), "lm.bus.a1");
        assert_eq!(BusId::B2.node_base(), "lm.bus.b2");
    }

    // ---- serde format (camelCase; profiles store the same keys) -------------

    /// `Target` is untagged: the frontend sends `{"strip": 3}` / `{"bus": "A1"}`.
    /// If this drifts, every command silently fails to deserialize.
    #[test]
    fn target_serializes_untagged() {
        assert_eq!(serde_json::to_string(&Target::Strip { strip: 3 }).unwrap(), r#"{"strip":3}"#);
        assert_eq!(serde_json::to_string(&Target::Bus { bus: BusId::A1 }).unwrap(), r#"{"bus":"A1"}"#);

        assert_eq!(
            serde_json::from_str::<Target>(r#"{"strip":7}"#).unwrap(),
            Target::Strip { strip: 7 }
        );
        assert_eq!(
            serde_json::from_str::<Target>(r#"{"bus":"B2"}"#).unwrap(),
            Target::Bus { bus: BusId::B2 }
        );
    }

    /// camelCase keys, as saved profiles contain them.
    #[test]
    fn app_state_uses_camel_case_keys() {
        let json = serde_json::to_value(AppState {
            strips: vec![strip(1, StripKind::Hardware)],
            buses: vec![bus(BusId::A1, Some("alsa_output.hdmi"))],
            devices: vec![DeviceInfo {
                node_name: "alsa_output.hdmi".into(),
                description: "HDMI".into(),
                media_class: "Audio/Sink".into(),
                serial: 42,
                channels: 2,
                layout: None,
                program: false,
            }],
            profile_name: "Default".into(),
            take_default_output: true,
            can_edit_strips: false,
            plugins_safe_mode: false,
            profiles: vec!["Default".into()],
            fx_presets: vec!["Voice".into()],
            fx_presets_hidden: vec!["Voice".into()],
            network_enabled: true,
            network: NetworkConfig::default(),
            network_status: NetworkStatus::default(),
            midi_enabled: true,
            midi: MidiConfig::default(),
            midi_devices: vec!["Oxygen Pro 49: USB MIDI".into()],
            plugin_formats: vec![PluginFormat::Lv2, PluginFormat::Clap],
            plugin_scanning: vec![PluginFormat::Clap],
            plugin_blocked: vec!["/usr/lib/clap/broken.clap".into()],
        })
        .expect("serialize");
        assert_eq!(json["pluginFormats"][1], "clap");
        assert_eq!(json["fxPresetsHidden"][0], "Voice");
        assert_eq!(json["pluginScanning"][0], "clap");
        assert_eq!(json["pluginBlocked"][0], "/usr/lib/clap/broken.clap");

        assert_eq!(json["midiEnabled"], true);
        assert_eq!(json["midi"]["softTakeover"], true);
        assert_eq!(json["midiDevices"][0], "Oxygen Pro 49: USB MIDI");

        assert!(json.get("profileName").is_some());
        assert_eq!(json["networkEnabled"], true);
        assert!(json["network"].get("receivers").is_some());
        assert_eq!(json["profiles"], serde_json::json!(["Default"]));
        assert!(json.get("takeDefaultOutput").is_some());
        assert!(json.get("profile_name").is_none(), "snake_case would break the frontend");

        let s = &json["strips"][0];
        for key in ["hwKey", "gainDb", "kind", "routes", "gate", "comp", "eq"] {
            assert!(s.get(key).is_some(), "strip is missing {key}");
        }
        assert!(json["buses"][0].get("targetHwKey").is_some());
        assert!(json["devices"][0].get("nodeName").is_some());
        assert!(json["devices"][0].get("mediaClass").is_some());
    }

    /// StripKind is snake_case on the wire: "virtual" | "hardware".
    #[test]
    fn strip_kind_is_lowercase_on_the_wire() {
        assert_eq!(serde_json::to_value(StripKind::Virtual).unwrap(), "virtual");
        assert_eq!(serde_json::to_value(StripKind::Hardware).unwrap(), "hardware");
    }

    #[test]
    fn eq_band_kind_matches_the_typescript_union() {
        assert_eq!(serde_json::to_value(EqBandKind::LowShelf).unwrap(), "low_shelf");
        assert_eq!(serde_json::to_value(EqBandKind::Peak).unwrap(), "peak");
        assert_eq!(serde_json::to_value(EqBandKind::HighShelf).unwrap(), "high_shelf");
    }

    #[test]
    fn dsp_params_use_camel_case_keys() {
        let gate = serde_json::to_value(GateParams::default()).unwrap();
        for key in ["enabled", "thresholdDb", "attackMs", "releaseMs", "holdMs"] {
            assert!(gate.get(key).is_some(), "gate is missing {key}");
        }
        let comp = serde_json::to_value(CompParams::default()).unwrap();
        for key in ["thresholdDb", "ratio", "attackMs", "releaseMs", "makeupDb"] {
            assert!(comp.get(key).is_some(), "comp is missing {key}");
        }
        let lim = serde_json::to_value(LimiterParams::default()).unwrap();
        for key in ["enabled", "thresholdDb", "releaseMs"] {
            assert!(lim.get(key).is_some(), "limiter is missing {key}");
        }
    }

    #[test]
    fn meter_frame_round_trips() {
        let f = MeterFrame { seq: 9, strips: vec![[-6.0, -6.5, -9.0, -9.2]], buses: vec![[0.0; 4]], strip_extra: vec![vec![]], bus_extra: vec![vec![[-3.0, -6.0]]] };
        let back: MeterFrame = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
        assert_eq!(back, f);
    }

    /// Commands are externally tagged.
    #[test]
    fn engine_commands_round_trip() {
        let cmds = vec![
            EngineCommand::SetGain { target: Target::Strip { strip: 1 }, db: -6.0 },
            EngineCommand::SetRoute { strip: 1, bus: BusId::B1, on: true },
            EngineCommand::SetEqParams { strip: 2, params: EqParams::default() },
            EngineCommand::SetDefaultOutput { on: true },
            EngineCommand::SetMetersEnabled { on: false },
            EngineCommand::SwitchProfile { name: "Streaming".into() },
            EngineCommand::CopyProfile { from: "Default".into(), to: "Kopie".into() },
            EngineCommand::DeleteProfile { name: "Alt".into() },
            EngineCommand::SetNetworkEnabled { on: true },
            EngineCommand::AddVbanSend { bus: BusId::A1 },
            EngineCommand::UpdateVbanSend { send: NetworkConfig::default().new_send(BusId::B2) },
            EngineCommand::AddVbanReceiver,
            EngineCommand::UpdateVbanReceiver { receiver: VbanReceiver::default() },
            EngineCommand::Shutdown,
        ];
        for cmd in cmds {
            let text = serde_json::to_string(&cmd).expect("serialize");
            serde_json::from_str::<EngineCommand>(&text).expect("deserialize");
        }
    }

    // ---- network (VBAN) ---------------------------------------------------

    #[test]
    fn network_config_is_camel_case_and_defaults_to_one_receiver() {
        let mut net = NetworkConfig::default();
        net.sends.push(VbanSend { host: "192.168.1.20".into(), ..net.new_send(BusId::A1) });
        let v = serde_json::to_value(&net).unwrap();
        let send = &v["sends"][0];
        for key in ["id", "bus", "streamName", "host", "port", "format", "enabled"] {
            assert!(send.get(key).is_some(), "send is missing {key}");
        }
        assert_eq!(send["bus"], "A1");
        assert_eq!(send["format"], "s16");
        assert_eq!(v["receivers"][0]["latencyMs"], 50);
        assert_eq!(v["receivers"][0]["port"], VBAN_PORT);
        assert_eq!(v["receivers"][0]["formatGuard"], false);
        let back: NetworkConfig = serde_json::from_value(v).unwrap();
        assert_eq!(back, net);
        // An AppState from before network audio: off, one receiver ready.
        let old: AppState = serde_json::from_str(r#"{"strips":[],"buses":[],"devices":[],"profileName":"Default","takeDefaultOutput":false}"#).unwrap();
        assert!(!old.network_enabled);
        assert_eq!(old.network, NetworkConfig::default());
        // Sparse entries get their defaults.
        let sparse: NetworkConfig = serde_json::from_str(r#"{"sends":[{"id":3,"bus":"B1","streamName":"Mic"}]}"#).unwrap();
        assert_eq!(sparse.sends[0].port, VBAN_PORT);
        let old_recv: VbanReceiver = serde_json::from_str(r#"{"id":2,"port":6990}"#).unwrap();
        assert!(!old_recv.format_guard, "receivers saved before the option keep the direct module");
        assert!(sparse.sends[0].enabled);
        assert!(!sparse.sends[0].is_ready(), "no address yet");
        assert_eq!(sparse.receivers, vec![VbanReceiver::default()]);
    }

    #[test]
    fn vban_names_and_hosts_are_checked() {
        assert_eq!(clean_vban_name("  Stream1 ").unwrap(), "Stream1");
        assert_eq!(clean_vban_name("ABCDEFGHIJKLMNOP").unwrap().len(), 16);
        assert!(clean_vban_name("ABCDEFGHIJKLMNOPQ").is_err(), "17 bytes");
        assert!(clean_vban_name("Bühne").is_err(), "no umlauts");
        assert!(clean_vban_name("   ").is_err());
        assert_eq!(clean_vban_host(" 192.168.1.20 ").unwrap(), "192.168.1.20");
        assert_eq!(clean_vban_host("192.168.1.255").unwrap(), "192.168.1.255", "broadcast is fine");
        assert!(clean_vban_host("fe80::1").is_ok());
        assert!(clean_vban_host("0.0.0.0").is_err());
        assert!(clean_vban_host("pc-wohnzimmer").is_err(), "no host names");
        assert!(clean_vban_host("192.168.1").is_err());
        assert_eq!(vban_hw_key("Stream1", "192.168.1.5"), "vban:Stream1@192.168.1.5");
    }

    #[test]
    fn network_sanitize_repairs_profiles() {
        let mut net = NetworkConfig {
            sends: vec![
                VbanSend { id: 1, bus: BusId::A1, stream_name: " A ".into(), host: " 10.0.0.2".into(), port: VBAN_PORT, format: VbanFormat::F32, enabled: true },
                VbanSend { id: 1, bus: BusId::B1, stream_name: "B".into(), host: String::new(), port: VBAN_PORT, format: VbanFormat::S16, enabled: true },
                VbanSend { id: 2, bus: BusId::new(BusKind::A, 3), stream_name: "gone".into(), host: "10.0.0.3".into(), port: VBAN_PORT, format: VbanFormat::S16, enabled: true },
            ],
            receivers: vec![
                VbanReceiver { id: 1, port: 6980, latency_ms: 1, enabled: true, format_guard: false },
                VbanReceiver { id: 1, port: 6980, latency_ms: 50, enabled: true, format_guard: false },
                VbanReceiver { id: 1, port: 6990, latency_ms: 50_000, enabled: false, format_guard: false },
                VbanReceiver { id: 4, port: 0, latency_ms: 50, enabled: true, format_guard: false },
            ],
        };
        net.sanitize(&[BusId::A1, BusId::B1]);
        assert_eq!(net.sends.len(), 2, "the sender on the missing A3 is dropped");
        assert_eq!((net.sends[0].id, net.sends[0].stream_name.as_str(), net.sends[0].host.as_str()), (1, "A", "10.0.0.2"));
        assert_ne!(net.sends[1].id, 1, "duplicate id renumbered");
        assert!(net.sends[0].is_ready() && !net.sends[1].is_ready());
        assert_eq!(net.receivers.iter().map(|r| r.port).collect::<Vec<_>>(), vec![6980, 6990], "one per port, port 0 dropped");
        assert_eq!(net.receivers[0].latency_ms, VBAN_LATENCY_MIN_MS);
        assert_eq!(net.receivers[1].latency_ms, VBAN_LATENCY_MAX_MS);
        assert_ne!(net.receivers[0].id, net.receivers[1].id);
    }

    #[test]
    fn new_network_entries_take_the_next_free_id_and_port() {
        let mut net = NetworkConfig::default();
        let s = net.new_send(BusId::B1);
        assert_eq!((s.id, s.stream_name.as_str(), s.host.as_str()), (1, "JAM-B1", ""));
        net.sends.push(s);
        assert_eq!(net.new_send(BusId::A1).id, 2);
        let r = net.new_receiver();
        assert_eq!((r.id, r.port), (2, VBAN_PORT + 1));
    }

    // ---- DSP defaults -----------------------------------------------------

    /// Four user-facing EQ bands plus four reserved for the color pad. The pad
    /// drives indices 4..7 by number, so the count is load-bearing.
    #[test]
    fn eq_defaults_to_fifteen_bands_panel_and_color() {
        let eq = EqParams::default();
        assert_eq!(eq.bands.len(), EQ_BAND_COUNT);
        assert_eq!(&eq.bands[4..8], &EqParams::color_defaults()[..]);
        assert!(!eq.enabled);
        assert_eq!(eq.preamp_db, 0.0);
        // The 11 panel bands are all distinct frequencies, flat.
        let mut f: Vec<f32> = EQ_USER_BANDS.iter().map(|&i| eq.bands[i].freq_hz).collect();
        f.sort_by(f32::total_cmp);
        assert!(f.windows(2).all(|w| w[0] < w[1]), "{f:?}");
        assert!(EQ_USER_BANDS.iter().all(|&i| eq.bands[i].gain_db == 0.0));
        assert!(EQ_USER_BANDS.iter().all(|i| !(4..8).contains(i)), "color bands are not panel bands");
    }

    #[test]
    fn eq_preamp_is_optional_in_old_profiles() {
        let json = r#"{"enabled":true,"bands":[]}"#;
        let eq: EqParams = serde_json::from_str(json).unwrap();
        assert_eq!(eq.preamp_db, 0.0);
        assert!(serde_json::to_string(&EqParams::default()).unwrap().contains("\"preampDb\""));
    }

    #[test]
    fn eq_panel_bands_span_the_spectrum() {
        let eq = EqParams::default();
        assert_eq!(eq.bands[0].kind, EqBandKind::LowShelf);
        assert_eq!(eq.bands[3].kind, EqBandKind::HighShelf);
        let freqs: Vec<f32> = eq.bands[..4].iter().map(|b| b.freq_hz).collect();
        assert!(freqs.windows(2).all(|w| w[0] < w[1]), "bands must ascend: {freqs:?}");
    }

    /// Profiles written before the gate range existed keep −24 dB; the field
    /// travels as `rangeDb`.
    /// Plugin catalog entries travel camelCase like everything else
    /// (`PluginInfo`); `kind` is a lowercase string.
    #[test]
    fn plugin_info_is_camel_case() {
        let p = PluginInfo {
            uri: "urn:x".into(),
            name: "X".into(),
            author: None,
            class: "Reverb Plugin".into(),
            compatible: false,
            reason: Some("Mono".into()),
            params: vec![ParamInfo {
                symbol: "mode".into(),
                name: "Mode".into(),
                min: 0.0,
                max: 1.0,
                default: 0.0,
                kind: ParamKind::Enum,
                choices: vec![ParamChoice { value: 1.0, label: "B".into() }],
                unit: Some("ms".into()),
            }],
            reports_latency: true,
            ui: true,
            mono: true,
            format: PluginFormat::Clap,
        };
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!(v["reportsLatency"], true);
        assert_eq!(v["format"], "clap");
        assert_eq!(v["params"][0]["kind"], "enum");
        assert_eq!(v["params"][0]["choices"][0]["label"], "B");
        assert_eq!(serde_json::from_value::<PluginInfo>(v).unwrap(), p);
    }

    /// Catalogs and states from before CLAP: every plugin is LV2, only LV2
    /// is switched on. A CLAP key carries its format.
    #[test]
    fn plugin_format_defaults_and_keys() {
        let old = r#"{"uri":"urn:x","name":"X","class":"Plugin","compatible":true,"params":[]}"#;
        assert_eq!(serde_json::from_str::<PluginInfo>(old).unwrap().format, PluginFormat::Lv2);
        let state: AppState = serde_json::from_str(r#"{"strips":[],"buses":[],"devices":[],"profileName":"D","takeDefaultOutput":false}"#).unwrap();
        assert_eq!(state.plugin_formats, vec![PluginFormat::Lv2]);
        assert!(state.plugin_scanning.is_empty() && state.plugin_blocked.is_empty());
        assert_eq!(PluginFormat::of_uri("clap:org.example.gain"), PluginFormat::Clap);
        assert_eq!(PluginFormat::of_uri("http://lsp-plug.in/plugins/lv2/gate_stereo"), PluginFormat::Lv2);
        let c = EngineCommand::SetPluginFormat { format: PluginFormat::Clap, on: true };
        let v = serde_json::to_value(&c).unwrap();
        assert_eq!(serde_json::from_value::<EngineCommand>(v).unwrap(), c);
    }

    #[test]
    fn gate_range_defaults_for_old_profiles() {
        let old = r#"{"enabled":true,"thresholdDb":-40.0,"attackMs":20.0,"releaseMs":100.0,"holdMs":50.0}"#;
        let g: GateParams = serde_json::from_str(old).unwrap();
        assert_eq!(g.range_db, GATE_RANGE_DEFAULT_DB);
        let v = serde_json::to_value(GateParams { range_db: -60.0, ..g }).unwrap();
        assert_eq!(v["rangeDb"], -60.0);
    }

    /// The limiter is the last thing before hardware and the virtual mic, so it
    /// defaults to on with headroom.
    #[test]
    fn limiter_defaults_to_enabled_with_headroom() {
        let l = LimiterParams::default();
        assert!(l.enabled);
        assert!(l.threshold_db < 0.0);
    }

    #[test]
    fn gate_and_comp_default_to_bypassed() {
        assert!(!GateParams::default().enabled);
        assert!(!CompParams::default().enabled);
    }

    /// Layouts carry PipeWire's channel names and order; serde names are the
    /// labels people know ("5.1"); upmix defaults are PipeWire's.
    #[test]
    fn channel_layouts_follow_pipewire() {
        let names: Vec<&str> = ChannelLayout::S7_2.positions().iter().map(Channel::spa_name).collect();
        assert_eq!(names, ["FL", "FR", "FC", "LFE", "RL", "RR", "SL", "SR", "LFE2"]);
        assert_eq!(ChannelLayout::S5_1.channels(), 6);
        assert_eq!(ChannelLayout::S5_1Side.index_of(Channel::SL), Some(4));
        assert_eq!(ChannelLayout::Stereo.index_of(Channel::FC), None);
        assert!(ChannelLayout::ALL.iter().all(|l| l.channels() <= MAX_CHANNELS));
        assert_eq!(ChannelLayout::ALL.iter().map(|l| l.channels()).max(), Some(MAX_CHANNELS));
        assert_eq!(ChannelLayout::default(), ChannelLayout::Stereo);
        assert_eq!(serde_json::to_string(&ChannelLayout::S5_1).unwrap(), r#""5.1""#);
        assert_eq!(serde_json::from_str::<ChannelLayout>(r#""5.1-side""#).unwrap(), ChannelLayout::S5_1Side);
        assert_eq!(serde_json::to_string(&Channel::LFE2).unwrap(), r#""LFE2""#);
        assert!(Channel::LFE2.is_lfe() && !Channel::FC.is_lfe());
        assert!(ChannelLayout::ALL.iter().all(|l| l.positions().iter().all(|c| Channel::from_spa(c.spa_name()) == Some(*c))));

        // Device layouts from port channels: any order; AUX by count.
        assert_eq!(ChannelLayout::from_channels(&["FR", "FL"]), Some(ChannelLayout::Stereo));
        assert_eq!(ChannelLayout::from_channels(&["FL", "FR", "FC", "LFE", "RL", "RR"]), Some(ChannelLayout::S5_1));
        assert_eq!(ChannelLayout::from_channels(&["FL", "FR", "FC", "LFE", "SL", "SR"]), Some(ChannelLayout::S5_1Side));
        assert_eq!(ChannelLayout::from_channels(&["MONO"]), Some(ChannelLayout::Mono));
        let aux: Vec<String> = (0..8).map(|n| format!("AUX{n}")).collect();
        let aux: Vec<&str> = aux.iter().map(String::as_str).collect();
        assert_eq!(ChannelLayout::from_channels(&aux), Some(ChannelLayout::S7_1));
        assert_eq!(ChannelLayout::from_channels(&aux[..7]), None);
        assert_eq!(ChannelLayout::from_channels(&["FL", "UNK"]), None);
        assert_eq!(ChannelLayout::from_channels(&["FL", "FR", "FC"]), None, "no 3.0 layout");
        assert_eq!(ChannelLayout::from_channels(&["FL", "FL"]), None);
        assert_eq!(ChannelLayout::from_channels(&[]), None);

        let u = UpmixParams::default();
        assert_eq!(u.method, UpmixMethod::Off);
        assert_eq!((u.lfe_cutoff_hz, u.fc_cutoff_hz, u.rear_delay_ms), (150.0, 12_000.0, 12.0));
        // Missing fields fall back to the defaults (older or hand-written profiles).
        let partial: UpmixParams = serde_json::from_str(r#"{"method":"psd"}"#).unwrap();
        assert_eq!(partial, UpmixParams { method: UpmixMethod::Psd, ..UpmixParams::default() });
    }

    #[test]
    fn default_buses_are_two_hardware_and_two_virtual() {
        assert_eq!(BusId::DEFAULTS, [BusId::A1, BusId::A2, BusId::B1, BusId::B2]);
        assert!(BusId::A2.is_a() && !BusId::B1.is_a());
    }

    /// Bus ids are "A1" … "B8" everywhere (profiles, GUI); old profiles with
    /// the four fixed buses read unchanged. Order: A before B, then number.
    #[test]
    fn bus_ids_are_kind_and_number() {
        let a3 = BusId::new(BusKind::A, 3);
        assert_eq!(a3.name(), "A3");
        assert_eq!(format!("{a3:?}"), "A3", "Debug names ports and logs");
        assert_eq!(a3.node_base(), "lm.bus.a3");
        assert_eq!(BusId::parse("B7"), Some(BusId::new(BusKind::B, 7)));
        assert_eq!(BusId::parse("a1"), Some(BusId::A1));
        for bad in ["", "A", "C1", "A0", "A1x", "A123", "B-1"] {
            assert_eq!(BusId::parse(bad), None, "{bad:?}");
        }
        assert_eq!(serde_json::to_string(&a3).unwrap(), r#""A3""#);
        assert_eq!(serde_json::from_str::<BusId>(r#""B2""#).unwrap(), BusId::B2);
        assert!(serde_json::from_str::<BusId>(r#""X1""#).is_err());
        let mut v = [BusId::B1, BusId::new(BusKind::A, 3), BusId::A1, BusId::new(BusKind::B, 10), BusId::new(BusKind::B, 2)];
        v.sort();
        let names: Vec<String> = v.iter().map(BusId::name).collect();
        assert_eq!(names, ["A1", "A3", "B1", "B2", "B10"]);
        // As map keys (routes) in JSON and TOML.
        let routes: BTreeMap<BusId, bool> = [(BusId::A1, true), (a3, false)].into_iter().collect();
        assert_eq!(serde_json::to_string(&routes).unwrap(), r#"{"A1":true,"A3":false}"#);
    }

    #[test]
    fn can_edit_strips_is_camel_case_and_optional() {
        let st = AppState { can_edit_strips: true, ..Default::default() };
        let json = serde_json::to_string(&st).unwrap();
        assert!(json.contains("\"canEditStrips\":true"), "{json}");
        // Older senders without the field still parse (defaults to false).
        let old = r#"{"strips":[],"buses":[],"devices":[],"profileName":"x","takeDefaultOutput":false}"#;
        assert!(!serde_json::from_str::<AppState>(old).unwrap().can_edit_strips);
    }

    #[test]
    fn strip_edit_commands_round_trip() {
        for cmd in [
            EngineCommand::AddStrip { kind: StripKind::Hardware },
            EngineCommand::RemoveStrip { strip: 7 },
            EngineCommand::SetStripLabel { strip: 2, label: "Spiele".into() },
            EngineCommand::SetBusLabel { bus: BusId::B1, label: "Stream".into() },
            EngineCommand::AddBus { kind: BusKind::A },
            EngineCommand::RemoveBus { bus: BusId::new(BusKind::B, 3) },
            EngineCommand::SetStripSync { strip: 2, on: true },
            EngineCommand::MoveStreams { streams: vec![41, 42], strip: 3, remember: true },
            EngineCommand::MoveStreams { streams: vec![41], strip: 3, remember: false },
            EngineCommand::SetAnalyzer { strip: Some(2) },
            EngineCommand::SetAnalyzer { strip: None },
            EngineCommand::SetStreamVolume { streams: vec![41], volume: 0.5 },
            EngineCommand::SetBusExtraDelay { bus: BusId::A2, ms: 120.0 },
        ] {
            let json = serde_json::to_string(&cmd).unwrap();
            let back: EngineCommand = serde_json::from_str(&json).unwrap();
            assert_eq!(format!("{cmd:?}"), format!("{back:?}"));
        }
    }

    /// `MoveStreams` from before `remember` existed keeps remembering.
    #[test]
    fn move_streams_without_remember_remembers() {
        let cmd: EngineCommand = serde_json::from_str(r#"{"MoveStreams":{"streams":[7],"strip":2}}"#).unwrap();
        assert_eq!(cmd, EngineCommand::MoveStreams { streams: vec![7], strip: 2, remember: true });
    }
}
