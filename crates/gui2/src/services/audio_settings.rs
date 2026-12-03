//! PipeWire-Einstellungen für den Settings-Dialog (BUG-006).
//!
//! Liest und setzt die Session-Overrides im PipeWire-Metadatum `settings`
//! (`clock.force-rate`, `clock.force-quantum`) über das CLI-Tool `pw-metadata`
//! und fragt den Status der User-Dienste über `systemctl --user` ab.
//! Die Overrides gelten nur bis zum Neustart von PipeWire; „beim Start anwenden“
//! wird deshalb in `~/.config/linuxmeeter/audio-settings.json` gespeichert.
//!
//! Alle Funktionen blockieren kurz (Prozessaufruf) und werden aus
//! `Task::perform` heraus aufgerufen.

use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::components::audio_settings::{AudioEnv, AudioServicesStatus};

/// Wert 0 bei force-rate/force-quantum heißt in PipeWire: kein Override.
pub const FOLLOW: u32 = 0;

/// Gespeicherte Overrides, die beim Start angewendet werden.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSettings {
    pub apply_on_startup: bool,
    pub force_rate: u32,
    pub force_quantum: u32,
}

/// Liest das `settings`-Metadatum. Fehler (pw-metadata fehlt, kein Daemon)
/// kommen als Text zurück und werden im Dialog angezeigt.
pub fn read_env() -> Result<AudioEnv, String> {
    let output = Command::new("pw-metadata")
        .args(["-n", "settings"])
        .output()
        .map_err(|e| format!("pw-metadata konnte nicht gestartet werden: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "pw-metadata fehlgeschlagen: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let mut env = parse_metadata(&String::from_utf8_lossy(&output.stdout));
    let saved = load_saved();
    env.apply_on_startup = saved.apply_on_startup;
    Ok(env)
}

/// Setzt beide Overrides (0 = PipeWire folgen).
pub fn apply(rate: u32, quantum: u32) -> Result<(), String> {
    set_key("clock.force-rate", rate)?;
    set_key("clock.force-quantum", quantum)?;
    Ok(())
}

fn set_key(key: &str, value: u32) -> Result<(), String> {
    let output = Command::new("pw-metadata")
        .args(["-n", "settings", "0", key, &value.to_string()])
        .output()
        .map_err(|e| format!("pw-metadata konnte nicht gestartet werden: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{key} setzen fehlgeschlagen: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Status von pipewire und wireplumber als User-Dienste.
pub fn services_status() -> AudioServicesStatus {
    AudioServicesStatus {
        pipewire: unit_state("pipewire.service"),
        wireplumber: unit_state("wireplumber.service"),
    }
}

fn unit_state(unit: &str) -> String {
    match Command::new("systemctl")
        .args(["--user", "is-active", unit])
        .output()
    {
        // is-active liefert auch bei "inactive"/"failed" Text auf stdout,
        // dann aber mit Exit-Code != 0 – der Text ist trotzdem die Antwort.
        Ok(out) => {
            let state = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if state.is_empty() {
                "unbekannt".to_string()
            } else {
                state
            }
        }
        Err(_) => "unbekannt (systemctl nicht verfügbar)".to_string(),
    }
}

fn saved_path() -> PathBuf {
    let config = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config"));
    config.join("linuxmeeter").join("audio-settings.json")
}

pub fn load_saved() -> SavedSettings {
    std::fs::read_to_string(saved_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(settings: &SavedSettings) -> Result<(), String> {
    let path = saved_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| format!("{}: {e}", path.display()))
}

/// Beim Programmstart: gespeicherte Overrides anwenden, falls gewünscht.
pub fn apply_saved_on_startup() {
    let saved = load_saved();
    if saved.apply_on_startup {
        if let Err(e) = apply(saved.force_rate, saved.force_quantum) {
            tracing::warn!("Audio-Overrides beim Start nicht angewendet: {e}");
        }
    }
}

/// Wertet die Ausgabe von `pw-metadata -n settings` aus, z. B.
/// `update: id:0 key:'clock.rate' value:'48000' type:''`.
pub fn parse_metadata(text: &str) -> AudioEnv {
    let mut env = AudioEnv {
        settings_available: true,
        ..AudioEnv::default()
    };
    let mut quantum = None;

    for line in text.lines() {
        let (Some(key), Some(value)) = (field(line, "key:'"), field(line, "value:'")) else {
            continue;
        };
        match key {
            "clock.rate" => env.default_rate = value.parse().ok(),
            "clock.quantum" => quantum = value.parse().ok(),
            "clock.force-rate" => env.force_rate = value.parse().unwrap_or(FOLLOW),
            "clock.force-quantum" => env.force_quantum = value.parse().unwrap_or(FOLLOW),
            "clock.allowed-rates" => {
                env.allowed_rates = value
                    .trim_matches(|c| c == '[' || c == ']')
                    .split([',', ' '])
                    .filter_map(|v| v.trim().parse().ok())
                    .collect();
            }
            _ => {}
        }
    }

    // Wirksame Werte: Override, sonst Standard.
    env.sample_rate = match env.force_rate {
        FOLLOW => env.default_rate,
        rate => Some(rate),
    };
    env.quantum = match env.force_quantum {
        FOLLOW => quantum,
        q => Some(q),
    };
    env
}

/// Inhalt zwischen `prefix` und dem nächsten `'`.
fn field<'a>(line: &'a str, prefix: &str) -> Option<&'a str> {
    let start = line.find(prefix)? + prefix.len();
    let rest = &line[start..];
    Some(&rest[..rest.find('\'')?])
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Found \"settings\" metadata 32\n\
update: id:0 key:'log.level' value:'2' type:''\n\
update: id:0 key:'clock.rate' value:'48000' type:''\n\
update: id:0 key:'clock.allowed-rates' value:'[ 44100, 48000 ]' type:''\n\
update: id:0 key:'clock.quantum' value:'1024' type:''\n\
update: id:0 key:'clock.min-quantum' value:'32' type:''\n\
update: id:0 key:'clock.force-quantum' value:'0' type:''\n\
update: id:0 key:'clock.force-rate' value:'0' type:''\n";

    #[test]
    fn parses_defaults_without_overrides() {
        let env = parse_metadata(SAMPLE);
        assert!(env.settings_available);
        assert_eq!(env.default_rate, Some(48000));
        assert_eq!(env.allowed_rates, vec![44100, 48000]);
        assert_eq!(env.force_rate, 0);
        assert_eq!(env.force_quantum, 0);
        assert_eq!(env.sample_rate, Some(48000));
        assert_eq!(env.quantum, Some(1024));
    }

    #[test]
    fn overrides_win_over_defaults() {
        let text = SAMPLE
            .replace("clock.force-rate' value:'0'", "clock.force-rate' value:'44100'")
            .replace("clock.force-quantum' value:'0'", "clock.force-quantum' value:'256'");
        let env = parse_metadata(&text);
        assert_eq!(env.force_rate, 44100);
        assert_eq!(env.force_quantum, 256);
        assert_eq!(env.sample_rate, Some(44100));
        assert_eq!(env.quantum, Some(256));
    }

    #[test]
    fn empty_output_gives_no_values() {
        let env = parse_metadata("");
        assert_eq!(env.sample_rate, None);
        assert_eq!(env.quantum, None);
        assert!(env.allowed_rates.is_empty());
    }

    #[test]
    fn saved_settings_roundtrip() {
        let s = SavedSettings { apply_on_startup: true, force_rate: 48000, force_quantum: 512 };
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<SavedSettings>(&json).unwrap(), s);
    }
}
