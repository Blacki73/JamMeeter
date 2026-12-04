//! EQ-Presets für das EQ-Fenster: feste Pegel der 11 Panel-Bänder an ihren
//! Werksfrequenzen. Ein Preset setzt Frequenz, Art, Güte und Pegel aller
//! Panel-Bänder (Preamp und Color-Pad bleiben unberührt); welches Preset
//! gerade gilt, wird aus den Bändern abgeleitet – passt keines: „Manual“.

use lm_protocol::EqParams;

/// Panel-Bandindizes nach Werksfrequenz sortiert:
/// 32, 60, 100 (LOW), 200, 400, 700, 1.3k, 2.5k, 4.5k, 8k (HIGH), 16k Hz.
pub const BANDS_BY_FREQ: [usize; 11] = [8, 9, 0, 10, 1, 11, 12, 2, 13, 3, 14];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqPreset {
    Normal,
    Classical,
    Dance,
    HeavyMetal,
    HipHop,
    Jazz,
    Pop,
    Rock,
    Acoustic,
    VocalBoost,
    BassBoost,
    TrebleBoost,
    RnB,
    Reggae,
    Country,
    KPop,
    /// Eigene Einstellung (keinem Preset gleich); nur Anzeige.
    Manual,
}

impl EqPreset {
    /// Reihenfolge im Dropdown.
    pub const ALL: [EqPreset; 17] = [
        EqPreset::Normal,
        EqPreset::Classical,
        EqPreset::Dance,
        EqPreset::HeavyMetal,
        EqPreset::HipHop,
        EqPreset::Jazz,
        EqPreset::Pop,
        EqPreset::Rock,
        EqPreset::Acoustic,
        EqPreset::VocalBoost,
        EqPreset::BassBoost,
        EqPreset::TrebleBoost,
        EqPreset::RnB,
        EqPreset::Reggae,
        EqPreset::Country,
        EqPreset::KPop,
        EqPreset::Manual,
    ];

    /// Pegel in dB an 32, 60, 100, 200, 400, 700, 1.3k, 2.5k, 4.5k, 8k, 16k Hz
    /// (100 Hz und 8 kHz sind Kuhschwanzfilter und heben alles darunter bzw.
    /// darüber mit an). `None` für Manual.
    pub fn gains(self) -> Option<[f32; 11]> {
        Some(match self {
            EqPreset::Normal => [0.0; 11],
            EqPreset::Classical => [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -2.0, -3.0, -4.0, -2.0],
            EqPreset::Dance => [3.0, 4.0, 2.0, 0.0, -1.0, -2.0, -1.0, 0.0, 2.0, 2.0, 1.0],
            EqPreset::HeavyMetal => [2.0, 3.0, 2.0, 0.0, -2.0, -2.0, 0.0, 2.0, 4.0, 2.0, 1.0],
            EqPreset::HipHop => [4.0, 4.0, 2.0, 1.0, -1.0, -1.0, 0.0, 1.0, 0.0, 1.0, 1.0],
            EqPreset::Jazz => [1.0, 2.0, 1.0, 1.0, -1.0, -1.0, 0.0, 1.0, 2.0, 2.0, 1.0],
            EqPreset::Pop => [-1.0, -1.0, 0.0, 1.0, 3.0, 3.0, 2.0, 1.0, 0.0, -1.0, 0.0],
            EqPreset::Rock => [3.0, 3.0, 2.0, 1.0, -1.0, -2.0, 0.0, 2.0, 3.0, 2.0, 1.0],
            EqPreset::Acoustic => [2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 3.0, 1.0, 1.0],
            EqPreset::VocalBoost => [-2.0, -2.0, -1.0, 0.0, 2.0, 3.0, 4.0, 3.0, 2.0, 0.0, -1.0],
            EqPreset::BassBoost => [4.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            EqPreset::TrebleBoost => [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 3.0],
            EqPreset::RnB => [3.0, 4.0, 3.0, 1.0, -2.0, -1.0, 1.0, 2.0, 2.0, 1.0, 1.0],
            EqPreset::Reggae => [2.0, 3.0, 2.0, 0.0, -2.0, 0.0, 2.0, 2.0, 1.0, 0.0, 0.0],
            EqPreset::Country => [1.0, 1.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0, 2.0, 1.0, 0.0],
            EqPreset::KPop => [2.0, 3.0, 2.0, 0.0, -1.0, 0.0, 1.0, 2.0, 3.0, 2.0, 1.0],
            EqPreset::Manual => return None,
        })
    }

    /// Preset auf die Panel-Bänder anwenden (Werksfrequenz/-art/-güte +
    /// Pegel). Manual ändert nichts.
    pub fn apply(self, eq: &mut EqParams) {
        let Some(gains) = self.gains() else { return };
        for (pos, &i) in BANDS_BY_FREQ.iter().enumerate() {
            if let Some(b) = eq.bands.get_mut(i) {
                *b = EqParams::default_band(i);
                b.gain_db = gains[pos];
            }
        }
    }

    /// Welches Preset die Panel-Bänder gerade darstellen (sonst Manual).
    pub fn detect(eq: &EqParams) -> EqPreset {
        Self::ALL
            .into_iter()
            .find(|p| {
                p.gains().is_some_and(|gains| {
                    BANDS_BY_FREQ.iter().enumerate().all(|(pos, &i)| {
                        let (Some(b), d) = (eq.bands.get(i), EqParams::default_band(i)) else { return false };
                        b.kind == d.kind
                            && (b.freq_hz - d.freq_hz).abs() < 0.5
                            && (b.q - d.q).abs() < 0.005
                            && (b.gain_db - gains[pos]).abs() < 0.05
                    })
                })
            })
            .unwrap_or(EqPreset::Manual)
    }
}

impl std::fmt::Display for EqPreset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            EqPreset::Normal => "Normal",
            EqPreset::Classical => "Classical",
            EqPreset::Dance => "Dance",
            EqPreset::HeavyMetal => "Heavy Metal",
            EqPreset::HipHop => "Hip Hop",
            EqPreset::Jazz => "Jazz",
            EqPreset::Pop => "Pop",
            EqPreset::Rock => "Rock",
            EqPreset::Acoustic => "Acoustic",
            EqPreset::VocalBoost => "Vocal Boost",
            EqPreset::BassBoost => "Bass Boost",
            EqPreset::TrebleBoost => "Treble Boost",
            EqPreset::RnB => "R&B",
            EqPreset::Reggae => "Reggae",
            EqPreset::Country => "Country",
            EqPreset::KPop => "K-Pop",
            EqPreset::Manual => "Manual",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lm_protocol::EQ_USER_BANDS;

    #[test]
    fn bands_by_freq_are_the_panel_bands_in_ascending_order() {
        let mut sorted = BANDS_BY_FREQ;
        sorted.sort_unstable();
        let mut user = EQ_USER_BANDS;
        user.sort_unstable();
        assert_eq!(sorted, user);
        let f: Vec<f32> = BANDS_BY_FREQ.iter().map(|&i| EqParams::default_band(i).freq_hz).collect();
        assert!(f.windows(2).all(|w| w[0] < w[1]), "{f:?}");
    }

    #[test]
    fn every_preset_is_recognised_after_applying_it() {
        for p in EqPreset::ALL.into_iter().filter(|p| *p != EqPreset::Manual) {
            let mut eq = EqParams::default();
            eq.bands[5].gain_db = 4.0; // Color-Pad: zählt nicht
            eq.preamp_db = -3.0; // Preamp: zählt nicht
            p.apply(&mut eq);
            assert_eq!(EqPreset::detect(&eq), p, "{p}");
            assert_eq!(eq.bands[5].gain_db, 4.0, "{p} must not touch the color pad");
            assert_eq!(eq.preamp_db, -3.0, "{p} must not touch the preamp");
        }
    }

    #[test]
    fn presets_are_distinct_and_normal_is_the_factory_eq() {
        let all: Vec<_> = EqPreset::ALL.iter().filter_map(|p| p.gains()).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|b| a != b), "duplicate gains in preset {i}");
        }
        assert_eq!(EqPreset::detect(&EqParams::default()), EqPreset::Normal);
    }

    #[test]
    fn any_own_change_is_manual() {
        let mut eq = EqParams::default();
        EqPreset::Rock.apply(&mut eq);
        eq.bands[12].gain_db += 0.5;
        assert_eq!(EqPreset::detect(&eq), EqPreset::Manual);
        EqPreset::Rock.apply(&mut eq);
        eq.bands[1].freq_hz = 450.0;
        assert_eq!(EqPreset::detect(&eq), EqPreset::Manual);
        let before = eq.clone();
        EqPreset::Manual.apply(&mut eq);
        assert_eq!(eq, before, "choosing Manual changes nothing");
    }
}
