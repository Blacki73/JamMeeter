//! Dynamics-Presets für das DYN-Fenster: komplette Einstellung von Gate und
//! Compressor (Werte und an/aus). Welches Preset gerade gilt, wird aus den
//! Parametern abgeleitet – passt keines: „Manual“.

use lm_protocol::{CompParams, GateParams};

use crate::components::dynpanel::{COMP_DEFAULTS, GATE_DEFAULTS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynPreset {
    /// Beide Stufen aus, Werkswerte.
    Normal,
    Voice,
    Podcast,
    Streaming,
    GamingChat,
    Vocals,
    NoiseGate,
    Gentle,
    Broadcast,
    Music,
    Brickwall,
    /// Eigene Einstellung (keinem Preset gleich); nur Anzeige.
    Manual,
}

/// Gate an: Schwelle, Attack, Release, Hold.
const fn gate(threshold_db: f32, attack_ms: f32, release_ms: f32, hold_ms: f32) -> GateParams {
    GateParams { enabled: true, threshold_db, attack_ms, release_ms, hold_ms, range_db: lm_protocol::GATE_RANGE_DEFAULT_DB }
}

/// Compressor an: Schwelle, Ratio, Attack, Release, Makeup.
const fn comp(threshold_db: f32, ratio: f32, attack_ms: f32, release_ms: f32, makeup_db: f32) -> CompParams {
    CompParams { enabled: true, threshold_db, ratio, attack_ms, release_ms, makeup_db }
}

const GATE_OFF: GateParams = GATE_DEFAULTS;
const COMP_OFF: CompParams = COMP_DEFAULTS;

impl DynPreset {
    /// Reihenfolge im Dropdown.
    pub const ALL: [DynPreset; 12] = [
        DynPreset::Normal,
        DynPreset::Voice,
        DynPreset::Podcast,
        DynPreset::Streaming,
        DynPreset::GamingChat,
        DynPreset::Vocals,
        DynPreset::NoiseGate,
        DynPreset::Gentle,
        DynPreset::Broadcast,
        DynPreset::Music,
        DynPreset::Brickwall,
        DynPreset::Manual,
    ];

    /// Gate und Compressor des Presets; `None` für Manual.
    pub fn params(self) -> Option<(GateParams, CompParams)> {
        Some(match self {
            DynPreset::Normal => (GATE_OFF, COMP_OFF),
            // Sprache: Raumgeräusche weg, gleichmäßige Lautstärke.
            DynPreset::Voice => (gate(-45.0, 1.0, 150.0, 100.0), comp(-20.0, 3.0, 10.0, 120.0, 4.0)),
            DynPreset::Podcast => (gate(-50.0, 2.0, 200.0, 150.0), comp(-18.0, 4.0, 5.0, 100.0, 6.0)),
            DynPreset::Streaming => (gate(-40.0, 1.0, 120.0, 80.0), comp(-22.0, 4.0, 8.0, 150.0, 6.0)),
            // Headset im Spiel: Tastatur/Lüfter weg, schnell wieder offen.
            DynPreset::GamingChat => (gate(-38.0, 1.0, 100.0, 60.0), comp(-20.0, 3.0, 10.0, 100.0, 4.0)),
            // Gesang: kein Gate (leise Ausklänge bleiben), sanfter Compressor.
            DynPreset::Vocals => (GATE_OFF, comp(-16.0, 3.0, 15.0, 150.0, 3.0)),
            // Störgeräusche ganz weg: tiefere Absenkung als die übrigen (−24).
            DynPreset::NoiseGate => (GateParams { range_db: -60.0, ..gate(-35.0, 1.0, 80.0, 50.0) }, COMP_OFF),
            DynPreset::Gentle => (GATE_OFF, comp(-24.0, 2.0, 30.0, 200.0, 2.0)),
            // Radio-Stimme: stark verdichtet und laut.
            DynPreset::Broadcast => (gate(-45.0, 1.0, 150.0, 120.0), comp(-28.0, 8.0, 3.0, 80.0, 8.0)),
            DynPreset::Music => (GATE_OFF, comp(-20.0, 2.5, 25.0, 250.0, 2.0)),
            // Spitzen hart begrenzen, sonst nichts.
            DynPreset::Brickwall => (GATE_OFF, comp(-6.0, 20.0, 0.5, 50.0, 0.0)),
            DynPreset::Manual => return None,
        })
    }

    /// Preset auf Gate und Compressor anwenden. Manual ändert nichts.
    pub fn apply(self, gate: &mut GateParams, comp: &mut CompParams) {
        if let Some((g, c)) = self.params() {
            *gate = g;
            *comp = c;
        }
    }

    /// Welches Preset Gate und Compressor gerade darstellen (sonst Manual).
    pub fn detect(gate: &GateParams, comp: &CompParams) -> DynPreset {
        Self::ALL
            .into_iter()
            .find(|p| p.params().is_some_and(|(g, c)| same_gate(gate, &g) && same_comp(comp, &c)))
            .unwrap_or(DynPreset::Manual)
    }
}

/// Zeiten relativ (Knöpfe mit Log-Kennlinie), Pegel und Ratio absolut.
fn near_ms(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.005 * b.abs().max(1.0)
}

fn same_gate(a: &GateParams, b: &GateParams) -> bool {
    a.enabled == b.enabled
        && (a.threshold_db - b.threshold_db).abs() < 0.05
        && near_ms(a.attack_ms, b.attack_ms)
        && near_ms(a.release_ms, b.release_ms)
        && near_ms(a.hold_ms, b.hold_ms)
        && (a.range_db - b.range_db).abs() < 0.05
}

fn same_comp(a: &CompParams, b: &CompParams) -> bool {
    a.enabled == b.enabled
        && (a.threshold_db - b.threshold_db).abs() < 0.05
        && (a.ratio - b.ratio).abs() < 0.01
        && near_ms(a.attack_ms, b.attack_ms)
        && near_ms(a.release_ms, b.release_ms)
        && (a.makeup_db - b.makeup_db).abs() < 0.05
}

impl std::fmt::Display for DynPreset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            DynPreset::Normal => "Normal",
            DynPreset::Voice => "Voice",
            DynPreset::Podcast => "Podcast",
            DynPreset::Streaming => "Streaming",
            DynPreset::GamingChat => "Gaming Chat",
            DynPreset::Vocals => "Vocals",
            DynPreset::NoiseGate => "Noise Gate",
            DynPreset::Gentle => "Gentle",
            DynPreset::Broadcast => "Broadcast",
            DynPreset::Music => "Music",
            DynPreset::Brickwall => "Brickwall",
            DynPreset::Manual => "Manual",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_is_recognised_after_applying_it() {
        for p in DynPreset::ALL.into_iter().filter(|p| *p != DynPreset::Manual) {
            let (mut g, mut c) = (GateParams::default(), CompParams::default());
            p.apply(&mut g, &mut c);
            assert_eq!(DynPreset::detect(&g, &c), p, "{p}");
        }
    }

    #[test]
    fn presets_are_distinct_and_normal_is_the_factory_setting() {
        let all: Vec<_> = DynPreset::ALL.iter().filter_map(|p| p.params()).collect();
        for (i, (g, c)) in all.iter().enumerate() {
            assert!(
                all[i + 1..].iter().all(|(g2, c2)| !(same_gate(g, g2) && same_comp(c, c2))),
                "preset {i} is a duplicate"
            );
        }
        assert_eq!(DynPreset::detect(&GATE_DEFAULTS, &COMP_DEFAULTS), DynPreset::Normal);
        assert_eq!(DynPreset::detect(&GateParams::default(), &CompParams::default()), DynPreset::Normal);
    }

    #[test]
    fn presets_stay_inside_the_knob_ranges() {
        for (g, c) in DynPreset::ALL.iter().filter_map(|p| p.params()) {
            assert!((-70.0..=0.0).contains(&g.threshold_db));
            assert!((0.1..=500.0).contains(&g.attack_ms) && (10.0..=2000.0).contains(&g.release_ms));
            assert!((1.0..=1000.0).contains(&g.hold_ms));
            assert!((lm_protocol::GATE_RANGE_MIN_DB..=0.0).contains(&g.range_db));
            assert!((-60.0..=0.0).contains(&c.threshold_db) && (1.0..=20.0).contains(&c.ratio));
            assert!((0.1..=500.0).contains(&c.attack_ms) && (10.0..=2000.0).contains(&c.release_ms));
            assert!((-12.0..=24.0).contains(&c.makeup_db));
        }
    }

    #[test]
    fn any_own_change_is_manual() {
        let (mut g, mut c) = (GateParams::default(), CompParams::default());
        DynPreset::Podcast.apply(&mut g, &mut c);
        c.ratio = 5.0;
        assert_eq!(DynPreset::detect(&g, &c), DynPreset::Manual);
        DynPreset::Podcast.apply(&mut g, &mut c);
        g.enabled = false;
        assert_eq!(DynPreset::detect(&g, &c), DynPreset::Manual, "switching a stage off leaves the preset");
        let before = (g, c);
        DynPreset::Manual.apply(&mut g, &mut c);
        assert_eq!((g, c), before, "choosing Manual changes nothing");
    }
}
