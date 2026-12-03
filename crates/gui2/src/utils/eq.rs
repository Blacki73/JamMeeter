//! EQ-Frequenzgang für die Anzeige und die Umrechnung Frequenz ↔ x.
//! Die Kurve selbst rechnet `lm_dsp::eq` (dort auch der Filter).

use lm_protocol::EqBand;

const FS: f32 = 48000.0;

pub const EQ_FMIN: f32 = 20.0;
pub const EQ_FMAX: f32 = 20000.0;

pub fn freq_to_x(f: f32, width: f32) -> f32 {
    (f / EQ_FMIN).log10() / (EQ_FMAX / EQ_FMIN).log10() * width
}

pub fn x_to_freq(x: f32, width: f32) -> f32 {
    EQ_FMIN * (EQ_FMAX / EQ_FMIN).powf(x / width)
}

/// Summierte Antwort aller Bänder: dieselbe Rechnung, die der eingebaute EQ
/// erfüllt (`lm_dsp::eq`, dort gegen die gemessene Wirkung getestet).
pub fn response_curve(bands: &[EqBand], points: usize) -> Vec<(f32, f32)> {
    (0..points)
        .map(|i| {
            let f = EQ_FMIN * (EQ_FMAX / EQ_FMIN).powf(i as f32 / (points - 1) as f32);
            (f, lm_dsp::eq::response_db(bands, f, FS))
        })
        .collect()
}
