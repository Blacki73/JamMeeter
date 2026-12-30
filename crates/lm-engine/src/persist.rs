//! Profile persistence: TOML under `$XDG_CONFIG_HOME/jammeeter/`.
//!
//! `config.toml` holds app-level settings (currently the last profile name);
//! `profiles/<name>.toml` holds everything needed to rebuild the mixer.
//! Identity is by `node.name` — never transient PipeWire ids.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::PathBuf;

use lm_protocol::{BusState, NetworkConfig, StripId, StripKind, StripState};
use serde::{Deserialize, Serialize};
use lm_i18n::tr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub take_default_output: bool,
    pub strips: Vec<StripState>,
    pub buses: Vec<BusState>,
    /// Which virtual strip each application was moved to (application name
    /// as in the strip's app list → strip id). New streams of these
    /// applications are moved there again, also after a restart.
    #[serde(default)]
    pub app_strips: BTreeMap<String, StripId>,
    /// Single streams (browser tabs) moved out of their application's
    /// group, by application and last title (`stream_rules`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stream_rules: Vec<crate::stream_rules::SavedRule>,
    /// Network audio senders and receivers (docs/PlanNetzwerkAudio.md). The
    /// main switch is global: `Config::network_enabled`.
    #[serde(default)]
    pub network: NetworkConfig,
    /// MIDI bindings (docs/PlanMidiLearn.md). The main switch is global:
    /// `Config::midi_enabled`.
    #[serde(default)]
    pub midi: lm_protocol::MidiConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub last_profile: String,
    /// Network audio (VBAN) on, for every profile. Off by default: nothing
    /// is loaded and no port opened until the user switches it on.
    #[serde(default)]
    pub network_enabled: bool,
    /// MIDI control on, for every profile. Off by default: no `lm.midi`
    /// node and no links to controllers until the user switches it on.
    #[serde(default)]
    pub midi_enabled: bool,
    /// Plugin formats whose host is loaded (docs/PlanClapPlugins.md). LV2
    /// only by default; CLAP (and later VST3) when the user switches it on.
    #[serde(default = "lm_protocol::default_plugin_formats")]
    pub plugin_formats: Vec<lm_protocol::PluginFormat>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            last_profile: "Default".into(),
            network_enabled: false,
            midi_enabled: false,
            plugin_formats: lm_protocol::default_plugin_formats(),
        }
    }
}

/// Name of the config folder under `$XDG_CONFIG_HOME` (`~/.config/jammeeter`).
pub const APP_DIR: &str = "jammeeter";
/// The folder's name before the rename to JAMMeeter (2026-12-05); taken over
/// once by [`migrate_old_config_dir`].
pub const OLD_APP_DIR: &str = "linuxmeeter";

/// `$XDG_CONFIG_HOME`, else `~/.config`.
pub fn config_home() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").expect("HOME not set")).join(".config"))
}

pub fn config_dir() -> PathBuf {
    config_home().join(APP_DIR)
}

/// Rename `~/.config/linuxmeeter` to `~/.config/jammeeter` (profiles, themes,
/// window and audio settings, the plugin marker) if only the old folder
/// exists. Call before anything reads the config. `Ok(true)` = moved.
pub fn migrate_old_config_dir() -> std::io::Result<bool> {
    migrate_config_in(&config_home())
}

fn migrate_config_in(home: &std::path::Path) -> std::io::Result<bool> {
    let (old, new) = (home.join(OLD_APP_DIR), home.join(APP_DIR));
    if new.exists() || !old.is_dir() {
        return Ok(false);
    }
    std::fs::rename(&old, &new)?;
    Ok(true)
}

/// Exists while user plugins are loaded (docs/PlanEigenePlugins.md, step 5).
/// Still there at start = the last run ended without a clean shutdown, maybe
/// because of a plugin: the engine then starts with all of them switched off.
pub fn plugins_marker() -> PathBuf {
    config_dir().join("plugins-running")
}

/// Create (`on`) or remove the marker. Errors are logged, never fatal.
pub fn set_plugins_marker(on: bool) {
    let path = plugins_marker();
    let res = if on {
        fs::create_dir_all(config_dir()).and_then(|_| fs::write(&path, format!("{}\n", std::process::id())))
    } else {
        match fs::remove_file(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    };
    if let Err(e) = res {
        tracing::warn!("{}: {e}", path.display());
    }
}

pub fn load_config() -> Config {
    let path = config_dir().join("config.toml");
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| toml::from_str(&s).map_err(|e| tracing::warn!("bad config.toml: {e}")).ok())
        .unwrap_or_default()
}

pub fn save_config(config: &Config) -> io::Result<()> {
    let toml = toml::to_string_pretty(config).map_err(io::Error::other)?;
    atomic_write(&config_dir().join("config.toml"), &toml)
}

fn profile_path(name: &str) -> PathBuf {
    config_dir().join("profiles").join(format!("{name}.toml"))
}

/// Longest profile name (characters).
pub const PROFILE_NAME_MAX: usize = 40;

/// A usable profile name: trimmed, 1–40 characters, usable as a file name
/// (no path separators, no leading dot, no control characters). The error
/// is for the user (in the GUI's language).
pub fn clean_profile_name(name: &str) -> Result<String, &'static str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(tr!("The name is empty."));
    }
    if name.chars().count() > PROFILE_NAME_MAX {
        return Err(tr!("The name is too long (at most 40 characters)."));
    }
    if name.starts_with('.') || name.chars().any(|c| c == '/' || c == '\\' || c.is_control()) {
        return Err(tr!("The name must not start with a dot or contain / or \\."));
    }
    Ok(name.to_string())
}

/// Names of all saved profiles, sorted case-insensitively.
pub fn list_profiles() -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(config_dir().join("profiles"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let stem = name.strip_suffix(".toml")?;
            (!stem.is_empty() && clean_profile_name(stem).is_ok()).then(|| stem.to_string())
        })
        .collect();
    v.sort_by_key(|n| n.to_lowercase());
    v
}

pub fn profile_exists(name: &str) -> bool {
    profile_path(name).is_file()
}

pub fn delete_profile(name: &str) -> io::Result<()> {
    fs::remove_file(profile_path(name))
}

/// Rename a profile file; fails if `to` exists already.
pub fn rename_profile(from: &str, to: &str) -> io::Result<()> {
    if profile_exists(to) {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{to} exists")));
    }
    fs::rename(profile_path(from), profile_path(to))
}

pub fn load_profile(name: &str) -> Option<Profile> {
    let path = profile_path(name);
    let text = fs::read_to_string(&path).ok()?;
    match toml::from_str::<Profile>(&text) {
        Ok(mut p) => {
            sanitize(&mut p);
            tracing::info!("loaded profile {name} ({})", path.display());
            Some(p)
        }
        Err(e) => {
            tracing::warn!("profile {name} unreadable, using defaults: {e}");
            None
        }
    }
}

pub fn save_profile(name: &str, profile: &Profile) -> io::Result<()> {
    let toml = toml::to_string_pretty(profile).map_err(io::Error::other)?;
    atomic_write(&profile_path(name), &toml)
}

/// Reset transient runtime state that should never survive a restart.
fn sanitize(p: &mut Profile) {
    // Ducking-Ziele (BUG-047): nur vorhandene Kanäle, nie der Kanal selbst.
    let ids: Vec<lm_protocol::StripId> = p.strips.iter().map(|s| s.id).collect();
    for s in &mut p.strips {
        let me = s.id;
        s.duck.targets.retain(|t| *t != me && ids.contains(t));
    }
    for s in &mut p.strips {
        s.solo = false;
        s.sync_delay_ms.clear(); // runtime value, recomputed by the engine
        s.apps.clear(); // runtime value
        s.plugin_latency_ms = 0.0; // runtime value, measured from the running plugins
        for slot in &mut s.plugins {
            slot.missing = false; // re-checked against the plugin catalog
        }
        // `online` is recomputed against the live registry at build time.
        s.online = s.kind == StripKind::Virtual;
        // Migrate pre-color-pad profiles (4 bands) to 8 bands, then 8-band
        // profiles to the 11-band panel (bands 8–14, flat).
        while s.eq.bands.len() < lm_protocol::EQ_BAND_COUNT {
            let i = s.eq.bands.len();
            s.eq.bands.push(lm_protocol::EqParams::default_band(i));
        }
    }
    // Assignments to strips that no longer exist or are not virtual.
    let virtual_ids: Vec<StripId> = p.strips.iter().filter(|s| s.kind == StripKind::Virtual).map(|s| s.id).collect();
    p.app_strips.retain(|_, id| virtual_ids.contains(id));
    p.stream_rules.retain(|r| virtual_ids.contains(&r.strip));
    // Buses: sorted (A before B, then number — the order of the engine
    // node's ports), unique, at most MAX_BUSES; a B bus has no target.
    // Routes and sync delays only to buses that exist.
    p.buses.sort_by_key(|b| b.id);
    p.buses.dedup_by_key(|b| b.id);
    p.buses.truncate(lm_protocol::MAX_BUSES);
    let bus_ids: Vec<lm_protocol::BusId> = p.buses.iter().map(|b| b.id).collect();
    for s in &mut p.strips {
        s.routes.retain(|b, _| bus_ids.contains(b));
    }
    for b in &mut p.buses {
        if !b.id.is_a() {
            b.target_hw_key = None;
        }
        b.online = true;
        // Runtime value from the engine, re-measured every start.
        b.device_latency_ms = None;
    }
    p.network.sanitize(&bus_ids);
    let strip_ids: Vec<StripId> = p.strips.iter().map(|s| s.id).collect();
    let dropped = p.midi.sanitize(&strip_ids, &bus_ids);
    if dropped > 0 {
        tracing::warn!("profile: dropped {dropped} MIDI binding(s) to missing strips or buses");
    }
}

// ---- FX presets (`<config>/fx-presets/<name>.toml`) -------------------------
//
// Names follow the profile rules (`clean_profile_name`).

fn fx_preset_path(name: &str) -> PathBuf {
    config_dir().join("fx-presets").join(format!("{name}.toml"))
}

/// Names of all saved FX presets, sorted case-insensitively.
pub fn list_fx_presets() -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(config_dir().join("fx-presets"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let stem = name.strip_suffix(".toml")?;
            (!stem.is_empty() && clean_profile_name(stem).is_ok()).then(|| stem.to_string())
        })
        .collect();
    v.sort_by_key(|n| n.to_lowercase());
    v
}

pub fn fx_preset_exists(name: &str) -> bool {
    fx_preset_path(name).is_file()
}

pub fn load_fx_preset(name: &str) -> io::Result<lm_protocol::FxPreset> {
    let text = fs::read_to_string(fx_preset_path(name))?;
    toml::from_str(&text).map_err(io::Error::other)
}

/// The presets of `names` hidden from the effect switcher. A file that does
/// not read counts as shown.
pub fn fx_presets_hidden(names: &[String]) -> Vec<String> {
    names.iter().filter(|n| load_fx_preset(n).is_ok_and(|p| p.switcher_hidden)).cloned().collect()
}

pub fn save_fx_preset(name: &str, preset: &lm_protocol::FxPreset) -> io::Result<()> {
    let toml = toml::to_string_pretty(preset).map_err(io::Error::other)?;
    atomic_write(&fx_preset_path(name), &toml)
}

/// Rename a preset file; fails if `to` exists already.
pub fn rename_fx_preset(from: &str, to: &str) -> io::Result<()> {
    if fx_preset_exists(to) {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{to} exists")));
    }
    fs::rename(fx_preset_path(from), fx_preset_path(to))
}

pub fn delete_fx_preset(name: &str) -> io::Result<()> {
    fs::remove_file(fx_preset_path(name))
}

fn atomic_write(path: &std::path::Path, contents: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("toml.tmp");
    fs::write(&tmp, contents)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Older preset files have no `switcherHidden`: shown. It is written
    /// only when hidden.
    #[test]
    fn the_switcher_flag_of_a_preset_defaults_to_shown() {
        let old: lm_protocol::FxPreset = toml::from_str("plugins = []\nchain = []\n").unwrap();
        assert!(!old.switcher_hidden);
        assert!(!toml::to_string(&old).unwrap().contains("switcherHidden"));
        let hidden = lm_protocol::FxPreset { switcher_hidden: true, ..old };
        let text = toml::to_string(&hidden).unwrap();
        assert!(text.contains("switcherHidden = true"), "{text}");
        assert_eq!(toml::from_str::<lm_protocol::FxPreset>(&text).unwrap(), hidden);
    }

    #[test]
    fn profile_names_must_be_usable_file_names() {
        assert_eq!(clean_profile_name("  Streaming "), Ok("Streaming".to_string()));
        assert_eq!(clean_profile_name("Spiel & Chat (Abend)"), Ok("Spiel & Chat (Abend)".to_string()));
        assert!(clean_profile_name("").is_err());
        assert!(clean_profile_name("   ").is_err());
        assert!(clean_profile_name("a/b").is_err());
        assert!(clean_profile_name("a\\b").is_err());
        assert!(clean_profile_name(".hidden").is_err());
        assert!(clean_profile_name("zeile\num").is_err());
        assert!(clean_profile_name(&"x".repeat(40)).is_ok());
        assert!(clean_profile_name(&"ä".repeat(41)).is_err(), "characters, not bytes");
    }
    use lm_protocol::{BusId, BusState, EqBand, EqBandKind, EqParams, GateParams, LimiterParams, StripState};
    use std::collections::BTreeMap;

    fn routes(on: &[BusId]) -> BTreeMap<BusId, bool> {
        BusId::DEFAULTS.iter().map(|b| (*b, on.contains(b))).collect()
    }

    fn strip(id: u32, kind: StripKind) -> StripState {
        StripState {
            id,
            kind,
            label: "Test".into(),
            hw_key: (kind == StripKind::Hardware).then(|| "alsa_input.usb-foo".to_string()),
            hw_label: None,
            online: true,
            gain_db: -6.0,
            mute: false,
            solo: false,
            routes: routes(&[BusId::A1]),
            gate: GateParams::default(),
            comp: Default::default(),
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
            layout: Default::default(),
            layout_auto: false,
        }
    }

    fn profile(strips: Vec<StripState>) -> Profile {
        Profile {
            take_default_output: false,
            strips,
            buses: vec![BusState {
                id: BusId::A1,
                label: "Speakers".into(),
                target_hw_key: Some("alsa_output.hdmi".into()),
                target_label: None,
                online: false,
                gain_db: 0.0,
                mute: false,
                limiter: LimiterParams::default(),
                extra_delay_ms: 0.0,
                device_latency_ms: None,
                layout: Default::default(),
                layout_auto: false,
                upmix: Default::default(),
            }],
            app_strips: BTreeMap::new(),
            stream_rules: Vec::new(),
            network: NetworkConfig::default(),
            midi: Default::default(),
        }
    }

    /// Tab assignments survive the file; ones to a strip that is gone or
    /// not virtual are dropped; an old profile without them loads.
    #[test]
    fn stream_rules_round_trip_and_are_sanitized() {
        use crate::stream_rules::SavedRule;
        let mut p = profile(vec![strip(1, StripKind::Hardware), strip(2, StripKind::Virtual)]);
        let rule = |strip| SavedRule { app: "Firefox".into(), title: "Soul With Me - \"YouTube\" 🎵".into(), strip };
        p.stream_rules = vec![rule(2), rule(1), rule(9)];
        let text = toml::to_string(&p).expect("serialize");
        let mut back: Profile = toml::from_str(&text).expect("parse");
        sanitize(&mut back);
        assert_eq!(back.stream_rules, [rule(2)]);
        p.stream_rules.clear();
        let text = toml::to_string(&p).unwrap();
        assert!(!text.contains("stream_rules"), "nothing saved, no key");
        assert!(toml::from_str::<Profile>(&text).unwrap().stream_rules.is_empty());
    }

    /// Solo is a live performance state. Restoring it would leave the user
    /// silently muted on every other strip after a restart.
    /// User plugin chains survive save/load in order, with the values the
    /// user set; old profiles without them load with empty chains.
    #[test]
    fn plugin_chain_round_trips_through_toml() {
        let mut s = strip(1, StripKind::Hardware);
        s.fx_bypass = true;
        for (id, uri) in [(4, "urn:a"), (2, "urn:b")] {
            s.plugins.push(lm_protocol::PluginSlot {
                slot_id: id,
                uri: uri.into(),
                name: format!("P{id}"),
                enabled: id == 4,
                params: [("gt".to_string(), 0.25), ("mode".to_string(), 2.0)].into(),
                missing: true,
                // Turtle as lilv writes it: several lines, quotes, angle brackets.
                state: (id == 4).then(|| {
                    "<urn:linuxmeeter:plugin-state>\n\ta pset:Preset ;\n\tstate:state [\n\t\t<urn:a/ports#ifn0> \"/home/x/IR \\\"Hall\\\".wav\"\n\t] .\n".to_string()
                }),
                external: None,
            });
        }
        {
            use lm_protocol::ChainItem::{Comp, Eq, Gate, Slot};
            s.chain = vec![Slot(4), Gate, Comp, Eq, Slot(2)];
        }
        let mut p = profile(vec![s, strip(2, StripKind::Virtual)]);
        let text = toml::to_string(&p).expect("serialize");
        let mut back: Profile = toml::from_str(&text).expect("parse");
        sanitize(&mut back);
        sanitize(&mut p);
        assert_eq!(back.strips[0].plugins, p.strips[0].plugins);
        assert_eq!(back.strips[0].plugins.iter().map(|x| x.slot_id).collect::<Vec<_>>(), [4, 2]);
        assert!(back.strips[0].fx_bypass);
        assert_eq!(back.strips[0].chain, p.strips[0].chain, "effect order: {text}");
        assert!(back.strips[1].chain.is_empty() && !text.contains("chain = []"), "old order: nothing saved");
        assert!(!back.strips[0].plugins[0].missing, "missing is runtime state");
        assert!(back.strips[1].plugins.is_empty());
        assert!(back.strips[0].plugins[0].state.as_deref().is_some_and(|s| s.contains("IR \\\"Hall")));
        assert!(!text.contains("state = \"\"") && back.strips[0].plugins[1].state.is_none(), "no state, no key");
    }

    #[test]
    fn sanitize_orders_buses_and_drops_routes_to_missing_ones() {
        use lm_protocol::BusKind;
        let a3 = BusId::new(BusKind::A, 3);
        let b3 = BusId::new(BusKind::B, 3);
        let mut s = strip(1, StripKind::Virtual);
        s.routes.insert(a3, true);
        s.routes.insert(b3, true); // its bus is not in the profile
        let mut p = profile(vec![s]);
        let mut extra = p.buses[0].clone();
        extra.id = a3;
        let mut b = p.buses[0].clone();
        b.id = BusId::B1; // a B bus never has a hardware target
        p.buses = vec![b, extra.clone(), p.buses[0].clone(), extra];
        sanitize(&mut p);
        let ids: Vec<BusId> = p.buses.iter().map(|b| b.id).collect();
        assert_eq!(ids, [BusId::A1, a3, BusId::B1], "sorted, duplicates dropped");
        assert_eq!(p.buses[2].target_hw_key, None);
        assert_eq!(p.strips[0].routes.get(&a3), Some(&true));
        assert!(!p.strips[0].routes.contains_key(&b3));
        assert!(!p.strips[0].routes.contains_key(&BusId::A2), "A2 is not in this profile");
        // Extra buses survive the profile file (routes keyed "A3").
        let text = toml::to_string(&p).unwrap();
        assert!(text.contains("A3 = true"), "{text}");
        let back: Profile = toml::from_str(&text).unwrap();
        assert_eq!(back.buses.iter().map(|b| b.id).collect::<Vec<_>>(), ids);
        assert_eq!(back.strips[0].routes.get(&a3), Some(&true));
    }

    /// Surround settings survive the profile file; profiles written before
    /// them load as stereo with the upmix off.
    #[test]
    fn layouts_and_upmix_round_trip_and_default_to_stereo() {
        use lm_protocol::{ChannelLayout, UpmixMethod};
        let mut s = strip(1, StripKind::Virtual);
        s.layout = ChannelLayout::S5_1;
        let mut p = profile(vec![s]);
        p.buses[0].layout = ChannelLayout::S7_1;
        p.buses[0].upmix.method = UpmixMethod::Psd;
        p.buses[0].upmix.rear_delay_ms = 18.0;
        let text = toml::to_string(&p).unwrap();
        assert!(text.contains("layout = \"5.1\""), "{text}");
        let back: Profile = toml::from_str(&text).unwrap();
        assert_eq!(back.strips[0].layout, ChannelLayout::S5_1);
        assert_eq!(back.buses[0].layout, ChannelLayout::S7_1);
        assert_eq!(back.buses[0].upmix, p.buses[0].upmix);

        let mut old: toml::Value = toml::from_str(&text).unwrap();
        for list in ["strips", "buses"] {
            for t in old[list].as_array_mut().unwrap() {
                let t = t.as_table_mut().unwrap();
                t.remove("layout");
                t.remove("upmix");
            }
        }
        let old: Profile = old.try_into().unwrap();
        assert_eq!(old.strips[0].layout, ChannelLayout::Stereo);
        assert_eq!(old.buses[0].layout, ChannelLayout::Stereo);
        assert_eq!(old.buses[0].upmix.method, UpmixMethod::Off);
    }

    #[test]
    fn sanitize_drops_duck_targets_that_do_not_exist() {
        let mut a = strip(1, StripKind::Virtual);
        a.duck.targets = vec![1, 2, 9];
        let mut p = profile(vec![a, strip(2, StripKind::Virtual)]);
        sanitize(&mut p);
        assert_eq!(p.strips[0].duck.targets, vec![2]);
    }

    #[test]
    fn sanitize_clears_solo() {
        let mut s = strip(1, StripKind::Virtual);
        s.solo = true;
        let mut p = profile(vec![s]);
        sanitize(&mut p);
        assert!(!p.strips[0].solo);
    }

    /// A hardware strip is only online if its device is present, which is
    /// recomputed against the live registry — never trusted from disk.
    #[test]
    fn sanitize_resets_hardware_online_but_trusts_virtual() {
        let mut p = profile(vec![strip(1, StripKind::Hardware), strip(2, StripKind::Virtual)]);
        sanitize(&mut p);
        assert!(!p.strips[0].online, "hardware strips start offline until seen");
        assert!(p.strips[1].online, "virtual strips always exist");
        assert!(p.buses[0].online);
    }

    /// Profiles written before the color pad existed have only the four
    /// EQ-panel bands; bands 4..7 must be filled with the voice-tuned corners
    /// or the pad would drive whatever indices happen to exist.
    #[test]
    fn sanitize_migrates_pre_color_pad_profiles_to_eight_bands() {
        let mut s = strip(1, StripKind::Virtual);
        s.eq.bands.truncate(4);
        let mut p = profile(vec![s]);
        sanitize(&mut p);

        let bands = &p.strips[0].eq.bands;
        assert_eq!(bands.len(), lm_protocol::EQ_BAND_COUNT);
        assert_eq!(&bands[4..8], &EqParams::color_defaults()[..], "color bands must be the voice-tuned defaults");
    }

    /// 8-band profiles (before the 11-band panel) get the seven extra panel
    /// bands, flat, and keep everything they had.
    #[test]
    fn sanitize_migrates_eight_band_profiles_to_the_eleven_band_panel() {
        let mut s = strip(1, StripKind::Virtual);
        s.eq.bands.truncate(8);
        s.eq.bands[5].gain_db = 3.0;
        let mut p = profile(vec![s]);
        sanitize(&mut p);
        let bands = &p.strips[0].eq.bands;
        assert_eq!(bands.len(), 15);
        assert_eq!(bands[5].gain_db, 3.0);
        assert_eq!(&bands[8..], &EqParams::extra_defaults()[..]);
        assert!(bands[8..].iter().all(|b| b.gain_db == 0.0));
        assert_eq!(p.strips[0].eq.preamp_db, 0.0);
    }

    #[test]
    fn sanitize_preserves_user_eq_bands_while_migrating() {
        let mut s = strip(1, StripKind::Virtual);
        s.eq.bands.truncate(4);
        s.eq.bands[1] = EqBand { kind: EqBandKind::Peak, freq_hz: 900.0, gain_db: -4.5, q: 2.0 };
        let mut p = profile(vec![s]);
        sanitize(&mut p);
        assert_eq!(p.strips[0].eq.bands[1].freq_hz, 900.0);
        assert_eq!(p.strips[0].eq.bands[1].gain_db, -4.5);
    }

    #[test]
    fn sanitize_leaves_current_profiles_untouched() {
        let mut p = profile(vec![strip(1, StripKind::Virtual)]);
        let before = p.strips[0].eq.bands.clone();
        sanitize(&mut p);
        assert_eq!(p.strips[0].eq.bands, before);
    }

    /// Profiles are advertised as hand-editable, so the TOML has to survive a
    /// full round trip with everything the mixer needs to rebuild itself.
    #[test]
    fn profile_survives_a_toml_round_trip() {
        let mut p = profile(vec![strip(1, StripKind::Hardware), strip(2, StripKind::Virtual)]);
        p.take_default_output = true;
        p.strips[0].gain_db = -13.5;
        p.strips[0].routes.insert(BusId::B1, true);
        p.strips[0].gate.enabled = true;
        p.strips[0].gate.threshold_db = -33.0;

        let text = toml::to_string_pretty(&p).expect("serialize");
        let back: Profile = toml::from_str(&text).expect("deserialize");

        assert!(back.take_default_output);
        assert_eq!(back.strips[0].gain_db, -13.5);
        assert!(back.strips[0].routes[&BusId::B1]);
        assert_eq!(back.strips[0].gate.threshold_db, -33.0);
        assert_eq!(back.strips[0].hw_key.as_deref(), Some("alsa_input.usb-foo"));
        assert_eq!(back.buses[0].target_hw_key.as_deref(), Some("alsa_output.hdmi"));
        assert_eq!(back.strips[1].kind, StripKind::Virtual);
    }

    /// A profile written before the EQ existed has no `eq` key at all. It must
    /// load with defaults rather than being rejected, which would silently
    /// reset the user's whole mixer.
    #[test]
    fn profile_predating_the_eq_still_loads() {
        const OLD: &str = r#"
take_default_output = false

[[strips]]
id = 1
kind = "virtual"
label = "System"
online = true
gainDb = -6.0
mute = false
solo = false

[strips.routes]
A1 = true
A2 = false
B1 = false
B2 = false

[strips.gate]
enabled = false
thresholdDb = -40.0
attackMs = 20.0
releaseMs = 100.0
holdMs = 50.0

[strips.comp]
enabled = false
thresholdDb = -18.0
ratio = 4.0
attackMs = 20.0
releaseMs = 100.0
makeupDb = 0.0

[[buses]]
id = "A1"
label = "Speakers"
targetHwKey = "alsa_output.hdmi"
online = true
gainDb = 0.0
mute = false

[buses.limiter]
enabled = true
thresholdDb = -1.0
releaseMs = 50.0
"#;
        let mut back: Profile = toml::from_str(OLD).expect("eq must be #[serde(default)]");
        assert_eq!(back.strips[0].label, "System");
        assert_eq!(back.strips[0].gain_db, -6.0);
        sanitize(&mut back);
        assert_eq!(back.strips[0].eq.bands.len(), lm_protocol::EQ_BAND_COUNT, "defaults then migration give a full band set");
    }

    #[test]
    fn config_defaults_to_the_default_profile() {
        assert_eq!(Config::default().last_profile, "Default");
        assert!(!Config::default().network_enabled);
        // A config.toml from before network audio: switched off.
        let old: Config = toml::from_str("last_profile = \"Studio\"\n").unwrap();
        assert_eq!((old.last_profile.as_str(), old.network_enabled), ("Studio", false));
        let back: Config = toml::from_str(
            &toml::to_string(&Config {
                last_profile: "X".into(),
                network_enabled: true,
                midi_enabled: true,
                plugin_formats: vec![lm_protocol::PluginFormat::Lv2, lm_protocol::PluginFormat::Clap],
            })
            .unwrap(),
        )
        .unwrap();
        assert!(back.network_enabled);
        // MIDI is off by default, also for a config.toml from before MIDI;
        // switched on it stays on.
        assert!(!Config::default().midi_enabled);
        assert!(!old.midi_enabled);
        assert!(back.midi_enabled);
        // Plugin hosts: LV2 only, also for an older config.toml; CLAP once on.
        assert_eq!(Config::default().plugin_formats, vec![lm_protocol::PluginFormat::Lv2]);
        assert_eq!(old.plugin_formats, vec![lm_protocol::PluginFormat::Lv2]);
        assert!(back.plugin_formats.contains(&lm_protocol::PluginFormat::Clap));
    }

    /// MIDI bindings survive the TOML file (flat keys, see lm_protocol::midi)
    /// and lose what points to a missing strip or bus; an older profile has
    /// none and soft takeover on.
    #[test]
    fn midi_bindings_round_trip_and_follow_strips_and_buses() {
        use lm_protocol::{MidiBinding, MidiControl, MidiKind, MidiMode, MidiSource, MidiTarget};
        let src = |number| MidiSource { kind: MidiKind::Cc, channel: 0, number };
        let mut p = profile(vec![strip(1, StripKind::Virtual)]);
        p.midi.soft_takeover = false;
        p.midi.bindings = vec![
            MidiBinding {
                device: Some("Oxygen Pro 49: USB MIDI".into()),
                source: src(7),
                target: MidiTarget::strip(MidiControl::Gain, 1),
                mode: MidiMode::Absolute,
            },
            MidiBinding {
                device: None,
                source: MidiSource { kind: MidiKind::Note, channel: 9, number: 36 },
                target: MidiTarget::route(1, BusId::A1),
                mode: MidiMode::Momentary,
            },
            MidiBinding { device: None, source: src(9), target: MidiTarget::strip(MidiControl::Mute, 5), mode: MidiMode::Toggle },
        ];
        let text = toml::to_string(&p).unwrap();
        assert!(text.contains("[[midi.bindings]]"), "{text}");
        assert!(text.contains("control = \"gain\""), "{text}");
        let mut back: Profile = toml::from_str(&text).unwrap();
        assert_eq!(back.midi, p.midi);
        sanitize(&mut back);
        assert_eq!(back.midi.bindings.len(), 2, "strip 5 does not exist");
        assert!(!back.midi.soft_takeover);

        let mut old = profile(vec![strip(1, StripKind::Virtual)]);
        old.midi = Default::default();
        let text = toml::to_string(&old).unwrap().replace("[midi]\nbindings = []\nsoftTakeover = true\n", "");
        assert!(!text.contains("midi"), "{text}");
        let back: Profile = toml::from_str(&text).unwrap();
        assert!(back.midi.bindings.is_empty() && back.midi.soft_takeover);
    }

    /// Senders and receivers survive the file and are sanitized; a profile
    /// without them gets the default (one receiver on 6980, no senders).
    #[test]
    fn network_round_trips_and_follows_the_buses() {
        use lm_protocol::{VbanFormat, VbanSend};
        let mut p = profile(vec![strip(1, StripKind::Virtual)]);
        let text_old = toml::to_string_pretty(&p).unwrap();
        let text_old: String = text_old.lines().take_while(|l| !l.starts_with("[network")).collect::<Vec<_>>().join("\n");
        let mut old: Profile = toml::from_str(&text_old).unwrap();
        sanitize(&mut old);
        assert_eq!(old.network, NetworkConfig::default());

        p.network.sends.push(VbanSend { host: "192.168.1.20".into(), format: VbanFormat::S24, ..p.network.new_send(BusId::A1) });
        p.network.sends.push(VbanSend { host: "192.168.1.21".into(), ..p.network.new_send(BusId::B1) });
        let text = toml::to_string_pretty(&p).unwrap();
        let mut back: Profile = toml::from_str(&text).unwrap();
        sanitize(&mut back);
        assert_eq!(back.network.sends.len(), 1, "the profile has no B1: its sender is dropped\n{text}");
        assert_eq!(back.network.sends[0], p.network.sends[0]);
        assert_eq!(back.network.receivers, p.network.receivers);
    }

    #[test]
    fn config_dir_lives_under_xdg_config_home() {
        // Uses whatever the environment says; assert the shape, not the value.
        let dir = config_dir();
        assert!(dir.ends_with("jammeeter"), "got {}", dir.display());
    }

    /// The old folder moves once; an existing new folder is never touched.
    #[test]
    fn old_config_dir_is_taken_over_once() {
        let home = std::env::temp_dir().join(format!("lm-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(OLD_APP_DIR).join("profiles")).unwrap();
        std::fs::write(home.join(OLD_APP_DIR).join("config.toml"), "x").unwrap();

        assert!(migrate_config_in(&home).unwrap());
        assert!(!home.join(OLD_APP_DIR).exists());
        assert_eq!(std::fs::read_to_string(home.join(APP_DIR).join("config.toml")).unwrap(), "x");
        assert!(home.join(APP_DIR).join("profiles").is_dir());

        // Both exist: nothing happens.
        std::fs::create_dir_all(home.join(OLD_APP_DIR)).unwrap();
        assert!(!migrate_config_in(&home).unwrap());
        assert!(home.join(OLD_APP_DIR).exists());

        // Neither exists: nothing happens.
        let empty = home.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert!(!migrate_config_in(&empty).unwrap());
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// Remembered application assignments survive a save/load round trip;
    /// those pointing at a removed or hardware strip are dropped.
    #[test]
    fn app_assignments_round_trip_and_drop_dead_strips() {
        let mut p = profile(vec![strip(1, StripKind::Hardware), strip(2, StripKind::Virtual)]);
        p.app_strips.insert("Firefox".into(), 2);
        p.app_strips.insert("Gone".into(), 7);
        p.app_strips.insert("Mic?".into(), 1);
        let text = toml::to_string_pretty(&p).unwrap();
        let mut back: Profile = toml::from_str(&text).unwrap();
        sanitize(&mut back);
        assert_eq!(back.app_strips, BTreeMap::from([("Firefox".to_string(), 2)]));

        // Older profiles without the table still load.
        let old = text.lines().take_while(|l| !l.starts_with("[app_strips]")).collect::<Vec<_>>().join("\n");
        assert!(toml::from_str::<Profile>(&old).unwrap().app_strips.is_empty());
    }
}
