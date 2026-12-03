//! EQ-Frequenzgang-Mathematik (RBJ-Audio-EQ-Cookbook-Biquads).
//! Port aus src/lib/utils/eq.ts —曲线 für die Anzeige; die Filterung passiert im Plugin.

use lm_protocol::{EqBand, EqBandKind};

const FS: f32 = 48000.0;

pub const EQ_FMIN: f32 = 20.0;
pub const EQ_FMAX: f32 = 20000.0;

struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a0: f32,
    a1: f32,
    a2: f32,
}

fn coeffs(band: &EqBand) -> Biquad {
    let a = 10f32.powf(band.gain_db / 40.0);
    let w0 = (2.0 * std::f32::consts::PI * band.freq_hz.min(FS / 2.0 - 1.0)) / FS;
    let cos = w0.cos();
    let sin = w0.sin();
    let q = band.q.max(0.1);
    let alpha = sin / (2.0 * q);
    let sq_a = a.sqrt();

    match band.kind {
        EqBandKind::Peak => Biquad {
            b0: 1.0 + alpha * a,
            b1: -2.0 * cos,
            b2: 1.0 - alpha * a,
            a0: 1.0 + alpha / a,
            a1: -2.0 * cos,
            a2: 1.0 - alpha / a,
        },
        EqBandKind::LowShelf => Biquad {
            b0: a * (a + 1.0 - (a - 1.0) * cos + 2.0 * sq_a * alpha),
            b1: 2.0 * a * (a - 1.0 - (a + 1.0) * cos),
            b2: a * (a + 1.0 - (a - 1.0) * cos - 2.0 * sq_a * alpha),
            a0: a + 1.0 + (a - 1.0) * cos + 2.0 * sq_a * alpha,
            a1: -2.0 * (a - 1.0 + (a + 1.0) * cos),
            a2: a + 1.0 + (a - 1.0) * cos - 2.0 * sq_a * alpha,
        },
        EqBandKind::HighShelf => Biquad {
            b0: a * (a + 1.0 + (a - 1.0) * cos + 2.0 * sq_a * alpha),
            b1: -2.0 * a * (a - 1.0 + (a + 1.0) * cos),
            b2: a * (a + 1.0 + (a - 1.0) * cos - 2.0 * sq_a * alpha),
            a0: a + 1.0 - (a - 1.0) * cos + 2.0 * sq_a * alpha,
            a1: 2.0 * (a - 1.0 - (a + 1.0) * cos),
            a2: a + 1.0 - (a - 1.0) * cos - 2.0 * sq_a * alpha,
        },
    }
}

/// |H(e^jw)| in dB für ein Biquad bei Frequenz f.
fn mag_db(c: &Biquad, f: f32) -> f32 {
    let w = (2.0 * std::f32::consts::PI * f) / FS;
    let cw = w.cos();
    let c2w = (2.0 * w).cos();
    let sw = w.sin();
    let s2w = (2.0 * w).sin();
    let nr = c.b0 + c.b1 * cw + c.b2 * c2w;
    let ni = -(c.b1 * sw + c.b2 * s2w);
    let dr = c.a0 + c.a1 * cw + c.a2 * c2w;
    let di = -(c.a1 * sw + c.a2 * s2w);
    let mag = ((nr * nr + ni * ni) / (dr * dr + di * di)).sqrt();
    20.0 * (mag.max(1e-6).log10())
}

pub fn freq_to_x(f: f32, width: f32) -> f32 {
    (f / EQ_FMIN).log10() / (EQ_FMAX / EQ_FMIN).log10() * width
}

pub fn x_to_freq(x: f32, width: f32) -> f32 {
    EQ_FMIN * (EQ_FMAX / EQ_FMIN).powf(x / width)
}

/// Summierte Antwort aller Bänder (Bänder mit Gain 0 tragen ~nichts bei).
pub fn response_curve(bands: &[EqBand], points: usize) -> Vec<(f32, f32)> {
    let cs: Vec<Biquad> = bands.iter().map(coeffs).collect();
    let mut out = Vec::with_capacity(points);
    for i in 0..points {
        let f = EQ_FMIN * (EQ_FMAX / EQ_FMIN).powf(i as f32 / (points - 1) as f32);
        let mut db = 0.0;
        for c in &cs {
            db += mag_db(c, f);
        }
        out.push((f, db));
    }
    out
}
