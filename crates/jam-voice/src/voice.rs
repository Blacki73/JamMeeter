//! The voices: one recipe per entry of [`VOICES`], run by [`VoiceChanger`].
//!
//! Signal path (each stage off when its recipe value says so):
//! high-pass 70 Hz → pitch shift (+ vibrato, + sub voice) → ring modulator →
//! comb → band limits and tone filters → drive → crusher → compressor →
//! noises (hiss, squelch, crackle, hum) → echo, reverb → trim → wet/dry mix
//! (dry delayed by the same latency) → output gain.
//!
//! The latency is the pitch shifter's, the same for every voice, so a host
//! never sees it change.

use crate::dsp::*;

/// What a voice does. Zero / one / `None` = stage off.
#[derive(Clone, Copy, Debug)]
pub struct Recipe {
    /// English name, shown by hosts (CLAP enum text).
    pub name: &'static str,
    pub pitch: f32,
    /// A second voice mixed in: its shift in semitones and its level.
    pub second: Option<(f32, f32)>,
    /// Monotone: the voice is held at this pitch (Hz; 0 = off), like an old
    /// speech computer. `pitch` is then ignored, the Pitch control moves it.
    pub monotone: f32,
    /// Vibrato rate (Hz) and depth (cents).
    pub vibrato: (f32, f32),
    /// Ring modulator frequency (Hz) and mix.
    pub ring: (f32, f32),
    /// The ring frequency wanders: LFO rate (Hz) and depth (Hz).
    pub ring_sweep: (f32, f32),
    /// Modulated delay: base (ms), depth (ms), rate (Hz), feedback, mix —
    /// tape wow, chorus or flanger.
    pub modulation: Option<(f32, f32, f32, f32, f32)>,
    /// Rasp: noise following the voice's level (hoarse, gravelly).
    pub rasp: f32,
    /// Comb: delay (ms), feedback, damping.
    pub comb: Option<(f32, f32, f32)>,
    /// Band limits (Hz); `steep` cascades a second filter each.
    pub highpass: f32,
    pub lowpass: f32,
    pub steep: bool,
    /// Peaks: (Hz, Q, dB).
    pub peaks: [(f32, f32, f32); 2],
    /// Shelves: (Hz, dB).
    pub low_shelf: (f32, f32),
    pub high_shelf: (f32, f32),
    pub drive: f32,
    /// Crusher: bits (0 = off), sample-rate ratio.
    pub crush: (u32, f32),
    /// Compressor: threshold dB, ratio, makeup dB.
    pub comp: Option<(f32, f32, f32)>,
    /// Hiss level (linear) all the time / only while someone speaks.
    pub hiss: f32,
    pub hiss_voiced: f32,
    /// Noise burst when speech stops (walkie-talkie squelch): level.
    pub squelch: f32,
    /// Crackle clicks per second, all the time / only while someone speaks.
    pub crackle: f32,
    pub sparks: f32,
    /// Beep when speech stops (police radio), before the squelch: level.
    pub beep: f32,
    /// Mains hum level (50 Hz + harmonics).
    pub hum: f32,
    /// Echo: delay (ms), feedback, mix.
    pub echo: Option<(f32, f32, f32)>,
    /// Reverb: size, mix.
    pub reverb: Option<(f32, f32)>,
    /// Level correction so every voice is about as loud as the input.
    pub trim_db: f32,
}

const FLAT: Recipe = Recipe {
    name: "",
    pitch: 0.0,
    second: None,
    monotone: 0.0,
    vibrato: (0.0, 0.0),
    ring: (0.0, 0.0),
    ring_sweep: (0.0, 0.0),
    modulation: None,
    rasp: 0.0,
    comb: None,
    highpass: 0.0,
    lowpass: 0.0,
    steep: false,
    peaks: [(1000.0, 1.0, 0.0); 2],
    low_shelf: (200.0, 0.0),
    high_shelf: (4000.0, 0.0),
    drive: 1.0,
    crush: (0, 1.0),
    comp: None,
    hiss: 0.0,
    hiss_voiced: 0.0,
    squelch: 0.0,
    crackle: 0.0,
    sparks: 0.0,
    beep: 0.0,
    hum: 0.0,
    echo: None,
    reverb: None,
    trim_db: 0.0,
};

/// The voices, in the order of the Voice parameter. Names are neutral on
/// purpose (no characters, brands or real people). New voices go at the
/// end: profiles store the index.
pub const VOICES: [Recipe; 24] = [
    // Small cartoon animal: high, thin, a bit nasal.
    Recipe {
        name: "Mouse",
        pitch: 8.0,
        highpass: 220.0,
        peaks: [(1300.0, 1.2, 3.0), (3500.0, 1.0, 2.0)],
        comp: Some((-20.0, 3.0, 4.0)),
        trim_db: 0.0,
        ..FLAT
    },
    // Big villain behind a mask: low, chesty, helmet resonance, a little room.
    Recipe {
        name: "Dark Lord",
        pitch: -4.0,
        comb: Some((2.8, 0.45, 0.35)),
        highpass: 60.0,
        lowpass: 7000.0,
        low_shelf: (180.0, 4.0),
        peaks: [(900.0, 1.4, -3.0), (2200.0, 1.5, 2.0)],
        drive: 1.6,
        comp: Some((-22.0, 4.0, 5.0)),
        reverb: Some((0.3, 0.12)),
        trim_db: -2.3,
        ..FLAT
    },
    // Demon: far lower, an octave below mixed in, growl, distortion, big hall.
    Recipe {
        name: "Hell Lord",
        pitch: -6.0,
        second: Some((-12.0, 0.7)),
        ring: (35.0, 0.18),
        highpass: 40.0,
        lowpass: 6000.0,
        low_shelf: (150.0, 5.0),
        drive: 3.0,
        comp: Some((-24.0, 4.0, 5.0)),
        reverb: Some((0.85, 0.28)),
        trim_db: -1.8,
        ..FLAT
    },
    // Robot / cyborg: metallic, ring-modulated, coarser.
    Recipe {
        name: "Cyborg",
        pitch: -2.0,
        ring: (80.0, 0.4),
        comb: Some((1.2, 0.6, 0.1)),
        highpass: 120.0,
        lowpass: 9000.0,
        peaks: [(2500.0, 2.0, 3.0), (1000.0, 1.0, 0.0)],
        crush: (10, 0.5),
        comp: Some((-20.0, 4.0, 4.0)),
        trim_db: 1.4,
        ..FLAT
    },
    // Cartoon sea sponge: high, nasal, wobbly.
    Recipe {
        name: "Sponge",
        pitch: 5.0,
        vibrato: (7.0, 30.0),
        highpass: 200.0,
        peaks: [(1800.0, 2.0, 6.0), (600.0, 1.0, -3.0)],
        comp: Some((-20.0, 3.0, 4.0)),
        trim_db: 0.7,
        ..FLAT
    },
    // Fairground announcer: horn loudspeaker, squashed, echo over the square.
    Recipe {
        name: "Fairground Announcer",
        highpass: 450.0,
        lowpass: 4000.0,
        steep: true,
        peaks: [(1800.0, 1.5, 7.0), (900.0, 1.0, 2.0)],
        drive: 2.5,
        comp: Some((-28.0, 6.0, 12.0)),
        echo: Some((170.0, 0.35, 0.3)),
        reverb: Some((0.6, 0.15)),
        trim_db: -1.5,
        ..FLAT
    },
    // Walkie-talkie: narrow, crushed, hiss while talking, squelch at the end.
    Recipe {
        name: "Walkie-Talkie",
        highpass: 400.0,
        lowpass: 2800.0,
        steep: true,
        peaks: [(1500.0, 1.0, 4.0), (1000.0, 1.0, 0.0)],
        drive: 4.0,
        crush: (8, 0.3),
        comp: Some((-26.0, 6.0, 10.0)),
        hiss_voiced: 0.03,
        squelch: 0.12,
        trim_db: -0.8,
        ..FLAT
    },
    // Old AM radio: midrange only, slight distortion, hiss, crackle, hum.
    Recipe {
        name: "Radio",
        highpass: 250.0,
        lowpass: 4500.0,
        steep: true,
        peaks: [(1000.0, 1.0, 3.0), (2500.0, 1.5, 2.0)],
        drive: 1.8,
        comp: Some((-22.0, 3.0, 5.0)),
        hiss: 0.004,
        crackle: 6.0,
        hum: 0.003,
        trim_db: -0.3,
        ..FLAT
    },
    // Police radio: narrow, hard, hiss while talking, beep and squelch at the end.
    Recipe {
        name: "Police Radio",
        highpass: 500.0,
        lowpass: 3000.0,
        steep: true,
        peaks: [(1800.0, 1.2, 5.0), (1000.0, 1.0, 0.0)],
        drive: 3.0,
        comp: Some((-28.0, 6.0, 10.0)),
        hiss_voiced: 0.02,
        beep: 0.12,
        squelch: 0.1,
        trim_db: 1.7,
        ..FLAT
    },
    // Chipmunk: an octave up, bright, slightly doubled.
    Recipe {
        name: "Chipmunk",
        pitch: 11.8,
        second: Some((12.0, 0.4)),
        highpass: 250.0,
        peaks: [(2500.0, 1.0, 3.0), (1000.0, 1.0, 0.0)],
        comp: Some((-20.0, 3.0, 4.0)),
        trim_db: -0.4,
        ..FLAT
    },
    // Masked hero: lower, gravelly, pressed, very close.
    Recipe {
        name: "Masked Hero",
        pitch: -3.0,
        rasp: 0.35,
        highpass: 70.0,
        low_shelf: (150.0, 3.0),
        peaks: [(2500.0, 1.2, 3.0), (600.0, 1.0, -2.0)],
        drive: 2.0,
        comp: Some((-26.0, 5.0, 8.0)),
        trim_db: -1.8,
        ..FLAT
    },
    // Brute: much lower, growling, distorted, huge.
    Recipe {
        name: "Brute",
        pitch: -7.0,
        second: Some((-12.0, 0.4)),
        ring: (30.0, 0.2),
        highpass: 40.0,
        lowpass: 5000.0,
        low_shelf: (150.0, 5.0),
        drive: 3.5,
        comp: Some((-24.0, 4.0, 5.0)),
        reverb: Some((0.4, 0.1)),
        trim_db: -2.9,
        ..FLAT
    },
    // Alien: wobbling pitch, wandering ring modulator, flanger, space.
    Recipe {
        name: "Alien",
        pitch: 3.0,
        vibrato: (0.8, 150.0),
        ring: (300.0, 0.5),
        ring_sweep: (0.3, 200.0),
        modulation: Some((2.0, 1.5, 0.25, 0.6, 0.5)),
        highpass: 150.0,
        comp: Some((-20.0, 3.0, 4.0)),
        reverb: Some((0.5, 0.2)),
        trim_db: 1.9,
        ..FLAT
    },
    // Action hero: a bit lower, raspy, close, present.
    Recipe {
        name: "Action Hero",
        pitch: -1.5,
        rasp: 0.15,
        highpass: 60.0,
        low_shelf: (120.0, 3.0),
        peaks: [(3000.0, 1.0, 2.5), (1000.0, 1.0, 0.0)],
        drive: 1.5,
        comp: Some((-24.0, 4.0, 6.0)),
        trim_db: -0.7,
        ..FLAT
    },
    // Nasal villager: through the nose, hollow, a little higher.
    Recipe {
        name: "Nasal Villager",
        pitch: 2.0,
        highpass: 300.0,
        lowpass: 5000.0,
        peaks: [(1200.0, 2.5, 9.0), (400.0, 1.0, -6.0)],
        comp: Some((-20.0, 3.0, 4.0)),
        trim_db: 1.9,
        ..FLAT
    },
    // Big robot: lower, metallic, doubled by a chorus, a short hall.
    Recipe {
        name: "Big Robot",
        pitch: -5.0,
        ring: (60.0, 0.15),
        comb: Some((1.6, 0.55, 0.15)),
        modulation: Some((12.0, 3.0, 0.8, 0.0, 0.5)),
        highpass: 60.0,
        low_shelf: (150.0, 4.0),
        peaks: [(2000.0, 1.5, 2.0), (1000.0, 1.0, 0.0)],
        crush: (12, 1.0),
        comp: Some((-22.0, 4.0, 5.0)),
        reverb: Some((0.4, 0.12)),
        trim_db: 5.2,
        ..FLAT
    },
    // Cartoon dad: a bit lower, dull, from the belly.
    Recipe {
        name: "Cartoon Dad",
        pitch: -2.0,
        highpass: 60.0,
        lowpass: 3500.0,
        low_shelf: (200.0, 5.0),
        peaks: [(800.0, 1.0, 3.0), (1000.0, 1.0, 0.0)],
        comp: Some((-22.0, 3.0, 5.0)),
        trim_db: -1.6,
        ..FLAT
    },
    // Raspy mom: a bit higher, hoarse, nasal.
    Recipe {
        name: "Raspy Mom",
        pitch: 2.0,
        rasp: 0.4,
        highpass: 200.0,
        peaks: [(1500.0, 2.0, 5.0), (1000.0, 1.0, 0.0)],
        drive: 1.8,
        comp: Some((-22.0, 4.0, 5.0)),
        trim_db: -1.7,
        ..FLAT
    },
    // Megaphone: horn, heavily distorted, no echo.
    Recipe {
        name: "Megaphone",
        highpass: 600.0,
        lowpass: 3500.0,
        steep: true,
        peaks: [(1500.0, 1.5, 8.0), (1000.0, 1.0, 0.0)],
        drive: 5.0,
        comp: Some((-28.0, 6.0, 12.0)),
        trim_db: -1.3,
        ..FLAT
    },
    // Storm: electric, crackling, crushed, flanged.
    Recipe {
        name: "Storm",
        pitch: -1.0,
        ring: (110.0, 0.3),
        ring_sweep: (6.0, 60.0),
        modulation: Some((1.0, 0.8, 3.0, 0.5, 0.4)),
        highpass: 100.0,
        crush: (7, 0.4),
        lowpass: 8000.0,
        drive: 2.0,
        comp: Some((-22.0, 4.0, 5.0)),
        sparks: 40.0,
        reverb: Some((0.5, 0.12)),
        trim_db: 2.4,
        ..FLAT
    },
    // Puppet master: low, distorted, like a voice disguiser, dark.
    Recipe {
        name: "Puppet Master",
        pitch: -6.0,
        comb: Some((3.5, 0.3, 0.4)),
        highpass: 90.0,
        lowpass: 6000.0,
        peaks: [(300.0, 1.0, 3.0), (2000.0, 1.2, 3.0)],
        drive: 2.2,
        comp: Some((-24.0, 4.0, 6.0)),
        reverb: Some((0.35, 0.1)),
        trim_db: 0.0,
        ..FLAT
    },
    // Vintage broadcast: a 1960s speech on radio and TV — narrow, tape wow,
    // hiss, hum, a hall.
    Recipe {
        name: "Vintage Broadcast",
        highpass: 200.0,
        lowpass: 5000.0,
        steep: true,
        peaks: [(1200.0, 1.0, 3.0), (1000.0, 1.0, 0.0)],
        modulation: Some((4.0, 1.2, 0.6, 0.0, 1.0)),
        drive: 1.4,
        comp: Some((-22.0, 3.0, 5.0)),
        hiss: 0.003,
        hum: 0.002,
        reverb: Some((0.5, 0.18)),
        trim_db: -1.1,
        ..FLAT
    },
    // Symbiote beast: low voice plus an even lower one, growling, rough.
    Recipe {
        name: "Symbiote Beast",
        pitch: -5.0,
        second: Some((-12.0, 0.8)),
        ring: (45.0, 0.25),
        rasp: 0.2,
        highpass: 40.0,
        lowpass: 6000.0,
        low_shelf: (150.0, 5.0),
        drive: 3.0,
        comp: Some((-24.0, 4.0, 5.0)),
        reverb: Some((0.3, 0.08)),
        trim_db: -2.5,
        ..FLAT
    },
    // Speech computer: an 1980s text-to-speech sound — one fixed pitch,
    // coarse, narrow.
    Recipe {
        name: "Speech Computer",
        monotone: 110.0,
        highpass: 150.0,
        lowpass: 5000.0,
        peaks: [(2000.0, 1.2, 3.0), (1000.0, 1.0, 0.0)],
        crush: (10, 0.22),
        comp: Some((-22.0, 4.0, 5.0)),
        trim_db: 1.3,
        ..FLAT
    },
];

/// Speech present? Envelope with hysteresis and a hold time.
struct VoiceGate {
    env: Envelope,
    open: bool,
    hold: usize,
    held: usize,
}

impl VoiceGate {
    fn new(sr: f32) -> Self {
        Self {
            env: Envelope::new(sr, 0.002, 0.03),
            open: false,
            hold: (0.25 * sr) as usize,
            held: 0,
        }
    }

    /// Returns (open, just closed).
    #[inline]
    fn process(&mut self, x: f32) -> (bool, bool) {
        let e = self.env.process(x);
        if e > db_to_gain(-40.0) {
            self.open = true;
            self.held = 0;
            return (true, false);
        }
        if self.open && e < db_to_gain(-48.0) {
            self.held += 1;
            if self.held > self.hold {
                self.open = false;
                return (false, true);
            }
        }
        (self.open, false)
    }
}

/// The voice changer, mono. Allocates in `new` only.
pub struct VoiceChanger {
    sr: f32,
    recipe: Recipe,
    voice: usize,
    // Requested values, set from outside.
    want_voice: usize,
    pub amount: f32,
    pub pitch: f32,
    pub output_db: f32,
    // Smoothed values.
    amount_s: f32,
    out_s: f32,
    /// Wet gain for switching voices: falls to 0, the recipe changes, rises.
    switch_gain: f32,
    pre_hp: Biquad,
    shifter: PitchShifter,
    second: PitchShifter,
    tracker: PitchTracker,
    mono_ratio: f32,
    ring_lfo: Osc,
    mod_delay: ModDelay,
    rasp_env: Envelope,
    rasp_hp: Biquad,
    beep_left: usize,
    beep_osc: Osc,
    dry: Delay,
    vib: Osc,
    ring: Osc,
    comb: Comb,
    filters: [Biquad; 8],
    post_lp: Biquad,
    crusher: Crusher,
    comp: Compressor,
    noise: Noise,
    noise_lp: Biquad,
    gate: VoiceGate,
    squelch_left: usize,
    crackle_env: f32,
    hum: Osc,
    echo: Echo,
    reverb: Reverb,
}

impl VoiceChanger {
    pub fn new(sr: f32) -> Self {
        let shifter = PitchShifter::new(sr);
        let latency = shifter.latency() as usize;
        let mut v = Self {
            sr,
            recipe: VOICES[0],
            voice: 0,
            want_voice: 0,
            amount: 1.0,
            pitch: 0.0,
            output_db: 0.0,
            amount_s: 1.0,
            out_s: 1.0,
            switch_gain: 1.0,
            pre_hp: Biquad::highpass(sr, 70.0, BUTTERWORTH),
            shifter,
            second: PitchShifter::new(sr),
            tracker: PitchTracker::new(sr, latency as f32),
            mono_ratio: 1.0,
            ring_lfo: Osc::default(),
            mod_delay: ModDelay::new(sr),
            rasp_env: Envelope::new(sr, 0.005, 0.05),
            rasp_hp: Biquad::highpass(sr, 1500.0, BUTTERWORTH),
            beep_left: 0,
            beep_osc: Osc::default(),
            dry: Delay::new(latency + 4),
            vib: Osc::default(),
            ring: Osc::default(),
            comb: Comb::new((0.01 * sr) as usize),
            filters: [Biquad::flat(); 8],
            post_lp: Biquad::flat(),
            crusher: Crusher::new(),
            comp: Compressor::new(sr),
            noise: Noise::new(0x1234_5678),
            noise_lp: Biquad::lowpass(sr, 5000.0, BUTTERWORTH),
            gate: VoiceGate::new(sr),
            squelch_left: 0,
            crackle_env: 0.0,
            hum: Osc::default(),
            echo: Echo::new((0.5 * sr) as usize),
            reverb: Reverb::new(sr),
        };
        v.configure(0);
        v
    }

    /// Latency in samples (constant).
    pub fn latency(&self) -> u32 {
        self.shifter.latency() as u32
    }

    /// Chooses a voice; the switch fades the wet signal out and in (10 ms each).
    pub fn set_voice(&mut self, voice: usize) {
        self.want_voice = voice.min(VOICES.len() - 1);
    }

    fn configure(&mut self, voice: usize) {
        let sr = self.sr;
        let r = VOICES[voice];
        self.voice = voice;
        self.recipe = r;
        if let Some((ms, fb, damp)) = r.comb {
            self.comb.set(ms * 0.001 * sr, fb, damp);
        }
        let hp = |f: f32| {
            if f > 0.0 {
                Biquad::highpass(sr, f, BUTTERWORTH)
            } else {
                Biquad::flat()
            }
        };
        let lp = |f: f32| {
            if f > 0.0 {
                Biquad::lowpass(sr, f, BUTTERWORTH)
            } else {
                Biquad::flat()
            }
        };
        let pk = |(f, q, db): (f32, f32, f32)| {
            if db != 0.0 {
                Biquad::peak(sr, f, q, db)
            } else {
                Biquad::flat()
            }
        };
        self.filters = [
            hp(r.highpass),
            if r.steep {
                hp(r.highpass)
            } else {
                Biquad::flat()
            },
            lp(r.lowpass),
            if r.steep {
                lp(r.lowpass)
            } else {
                Biquad::flat()
            },
            pk(r.peaks[0]),
            pk(r.peaks[1]),
            if r.low_shelf.1 != 0.0 {
                Biquad::low_shelf(sr, r.low_shelf.0, r.low_shelf.1)
            } else {
                Biquad::flat()
            },
            if r.high_shelf.1 != 0.0 {
                Biquad::high_shelf(sr, r.high_shelf.0, r.high_shelf.1)
            } else {
                Biquad::flat()
            },
        ];
        // Drive and crusher add harmonics above the band: filter again.
        self.post_lp = if r.lowpass > 0.0 && (r.drive > 1.0 || r.crush.0 > 0) {
            lp(r.lowpass)
        } else {
            Biquad::flat()
        };
        self.crusher.set(r.crush.0, r.crush.1);
        if let Some((t, ratio, m)) = r.comp {
            self.comp.set(t, ratio, m);
        }
        if let Some((ms, fb, _)) = r.echo {
            self.echo.set(ms * 0.001 * sr, fb);
        }
        if let Some((size, _)) = r.reverb {
            self.reverb.set(size);
        }
        if let Some((base, depth, rate, fb, mix)) = r.modulation {
            self.mod_delay.set(base, depth, rate, fb, mix);
        }
        // The wet path starts from silence (the old voice's tails go).
        self.comb.reset();
        self.post_lp.reset();
        self.crusher.reset();
        self.comp.reset();
        self.echo.reset();
        self.reverb.reset();
        self.mod_delay.reset();
        self.squelch_left = 0;
        self.beep_left = 0;
        self.mono_ratio = 1.0;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let sr = self.sr;
        // Smoothing (≈ 10 ms).
        let k = 1.0 - (-1.0 / (0.01 * sr)).exp();
        self.amount_s += (self.amount.clamp(0.0, 1.0) - self.amount_s) * k;
        self.out_s += (db_to_gain(self.output_db) - self.out_s) * k;
        let step = 1.0 / (0.01 * sr);
        if self.want_voice != self.voice {
            self.switch_gain -= step;
            if self.switch_gain <= 0.0 {
                self.switch_gain = 0.0;
                self.configure(self.want_voice);
            }
        } else if self.switch_gain < 1.0 {
            self.switch_gain = (self.switch_gain + step).min(1.0);
        }

        self.dry.push(x);
        let dry = self.dry.tap(self.shifter.latency() as usize);
        let r = self.recipe;
        let s = self.pre_hp.process(x);
        let (open, closed) = self.gate.process(x);

        // Pitch, vibrato, second voice.
        let mut cents = (r.pitch + self.pitch) * 100.0;
        if r.vibrato.1 > 0.0 {
            cents += r.vibrato.1 * self.vib.next(sr, r.vibrato.0);
        }
        let mut ratio = semitones(cents / 100.0);
        if r.monotone > 0.0 {
            // Held at one pitch: the ratio follows the tracked pitch (log
            // smoothing, 15 ms); unvoiced parts keep the last ratio.
            let f0 = self.tracker.process(s);
            if f0 > 0.0 {
                let want = (r.monotone * semitones(self.pitch) / f0).clamp(0.5, 2.0);
                let k = 1.0 - (-1.0 / (0.015 * sr)).exp();
                self.mono_ratio *= (want / self.mono_ratio).powf(k);
            }
            ratio = self.mono_ratio;
        }
        let mut y = self.shifter.process(s, ratio);
        if let Some((st, level)) = r.second {
            y += level * self.second.process(s, semitones(st + self.pitch));
        }
        if r.ring.1 > 0.0 {
            let mut f = r.ring.0;
            if r.ring_sweep.1 > 0.0 {
                f += r.ring_sweep.1 * self.ring_lfo.next(sr, r.ring_sweep.0);
            }
            let m = self.ring.next(sr, f.max(1.0));
            y = y * (1.0 - r.ring.1) + y * m * r.ring.1 * 2.0;
        }
        if r.rasp > 0.0 {
            let e = self.rasp_env.process(y);
            y += r.rasp * 2.0 * e * self.rasp_hp.process(self.noise.sample());
        }
        if r.comb.is_some() {
            y = 0.5 * (y + self.comb.process(y));
        }
        for f in &mut self.filters {
            y = f.process(y);
        }
        y = drive(y, r.drive);
        y = self.crusher.process(y);
        y = self.post_lp.process(y);
        if r.comp.is_some() {
            y = self.comp.process(y);
        }
        if r.modulation.is_some() {
            y = self.mod_delay.process(y);
        }

        // Noises.
        let n = self.noise_lp.process(self.noise.sample());
        let mut noise = r.hiss;
        if open {
            noise += r.hiss_voiced;
        }
        let beep_len = (0.12 * sr) as usize;
        if closed && r.beep > 0.0 {
            self.beep_left = beep_len;
        } else if closed && r.squelch > 0.0 {
            self.squelch_left = (0.18 * sr) as usize;
        }
        if self.beep_left > 0 {
            self.beep_left -= 1;
            // 5 ms fades at both ends.
            let fade =
                ((beep_len - self.beep_left).min(self.beep_left) as f32 / (0.005 * sr)).min(1.0);
            y += r.beep * fade * self.beep_osc.next(sr, 1000.0);
            if self.beep_left == 0 && r.squelch > 0.0 {
                self.squelch_left = (0.18 * sr) as usize;
            }
        }
        if self.squelch_left > 0 {
            self.squelch_left -= 1;
            noise += r.squelch * (self.squelch_left as f32 / (0.18 * sr)).min(1.0);
        }
        y += noise * n;
        let crackle = r.crackle + if open { r.sparks } else { 0.0 };
        if crackle > 0.0 || self.crackle_env > 1e-6 {
            if self.noise.sample().abs() < crackle / sr {
                self.crackle_env = 0.15 * (0.3 + 0.7 * self.noise.sample().abs());
            }
            y += self.crackle_env * self.noise.sample();
            self.crackle_env *= 0.9;
        }
        if r.hum > 0.0 {
            let h = self.hum.next(sr, 50.0);
            y += r.hum * (h + 0.5 * (h * h * 2.0 - 1.0));
        }

        if let Some((_, _, mix)) = r.echo {
            y += mix * self.echo.process(y);
        }
        if let Some((_, mix)) = r.reverb {
            y += mix * self.reverb.process(y);
        }
        y *= db_to_gain(r.trim_db);

        let wet = y * self.switch_gain;
        let out = (dry * (1.0 - self.amount_s) + wet * self.amount_s) * self.out_s;
        if out.is_finite() {
            out
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::tests::{pitch, rms, SR};
    use std::f32::consts::PI;

    /// Voice-like test signal: 140 Hz with falling harmonics, a syllable
    /// envelope (4 per second), level about −18 dBFS RMS.
    fn speech(n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| {
                let t = i as f32 / SR;
                let env = (0.5 - 0.5 * (2.0 * PI * 4.0 * t).cos()).powf(0.5);
                let tone: f32 = (1..20)
                    .map(|h| (2.0 * PI * 140.0 * h as f32 * t).sin() / h as f32)
                    .sum();
                0.12 * env * tone
            })
            .collect()
    }

    fn run(v: &mut VoiceChanger, x: &[f32]) -> Vec<f32> {
        x.iter().map(|&s| v.process(s)).collect()
    }

    fn db(x: f32) -> f32 {
        20.0 * x.max(1e-12).log10()
    }

    #[test]
    fn every_voice_is_about_as_loud_as_the_input_and_stays_finite() {
        let input = speech(3 * 48000);
        let loud: Vec<f32> = input.iter().map(|s| (s * 8.0).clamp(-1.0, 1.0)).collect();
        let mut off = Vec::new();
        for (i, r) in VOICES.iter().enumerate() {
            let mut v = VoiceChanger::new(SR);
            v.set_voice(i);
            let out = run(&mut v, &input);
            let diff = db(rms(&out[24000..])) - db(rms(&input[24000..]));
            println!("{:22} {diff:+.1} dB", r.name);
            off.push((r.name, diff));
            // Clipped full-scale input: no blow-up.
            let mut v = VoiceChanger::new(SR);
            v.set_voice(i);
            let out = run(&mut v, &loud);
            let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(
                out.iter().all(|s| s.is_finite()) && peak < 4.0,
                "{}: peak {peak}",
                r.name
            );
        }
        assert!(off.iter().all(|(_, d)| d.abs() < 2.0), "{off:?}");
    }

    #[test]
    fn the_latency_is_the_same_for_every_voice_and_the_dry_path_matches_it() {
        let mut v = VoiceChanger::new(SR);
        let latency = v.latency();
        v.amount = 0.0;
        v.amount_s = 0.0;
        let mut impulse = vec![0.0f32; 4000];
        impulse[0] = 1.0;
        let out = run(&mut v, &impulse);
        assert_eq!(
            out.iter().position(|s| s.abs() > 0.5),
            Some(latency as usize)
        );
        for i in 0..VOICES.len() {
            let mut w = VoiceChanger::new(SR);
            w.set_voice(i);
            assert_eq!(w.latency(), latency);
        }
        assert!((latency as f32 / SR) < 0.03);
    }

    #[test]
    fn high_and_low_voices_move_the_pitch() {
        let input: Vec<f32> = (0..48000)
            .map(|i| {
                (1..10)
                    .map(|h| 0.1 / h as f32 * (2.0 * PI * 150.0 * h as f32 * i as f32 / SR).sin())
                    .sum()
            })
            .collect();
        for (voice, st) in [(0, 8.0f32), (1, -4.0)] {
            let mut v = VoiceChanger::new(SR);
            v.set_voice(voice);
            let out = run(&mut v, &input);
            let f = pitch(&out[12000..]);
            let want = 150.0 * semitones(st);
            assert!(
                (f - want).abs() < want * 0.02,
                "{}: {f} Hz, want {want}",
                VOICES[voice].name
            );
        }
        // The Pitch parameter adds to the voice's own shift.
        let mut v = VoiceChanger::new(SR);
        v.set_voice(0);
        v.pitch = -3.0;
        let f = pitch(&run(&mut v, &input)[12000..]);
        let want = 150.0 * semitones(5.0);
        assert!((f - want).abs() < want * 0.02, "{f} Hz, want {want}");
    }

    #[test]
    fn switching_voices_does_not_click() {
        let input = speech(2 * 48000);
        let mut v = VoiceChanger::new(SR);
        let mut out = Vec::new();
        for (i, &s) in input.iter().enumerate() {
            if i % 9000 == 4500 {
                v.set_voice((i / 9000 + 1) % VOICES.len());
            }
            out.push(v.process(s));
        }
        // Largest jump: compared with the busiest voice running alone.
        let jump = |x: &[f32]| {
            x.windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f32::max)
        };
        let mut alone = 0.0f32;
        for i in 0..VOICES.len() {
            let mut w = VoiceChanger::new(SR);
            w.set_voice(i);
            alone = alone.max(jump(&run(&mut w, &input)));
        }
        assert!(
            jump(&out) <= alone * 1.2,
            "switching {} vs {}",
            jump(&out),
            alone
        );
    }

    #[test]
    fn silence_stays_quiet_except_for_the_intended_hiss() {
        let input = vec![0.0f32; 48000];
        for (i, r) in VOICES.iter().enumerate() {
            let mut v = VoiceChanger::new(SR);
            v.set_voice(i);
            let level = db(rms(&run(&mut v, &input)[24000..]));
            // Radio and Vintage Broadcast hiss and hum on purpose.
            let limit = if ["Radio", "Vintage Broadcast"].contains(&r.name) {
                -30.0
            } else {
                -90.0
            };
            assert!(level < limit, "{}: {level:.1} dBFS", r.name);
        }
    }

    #[test]
    fn the_walkie_talkie_squelches_after_speech() {
        let mut input = speech(48000);
        input.extend(std::iter::repeat_n(0.0, 48000));
        let mut v = VoiceChanger::new(SR);
        v.set_voice(6);
        let out = run(&mut v, &input);
        // 0.25 s hold after the speech ends, then the burst, then quiet.
        let at = |from: f32, to: f32| db(rms(&out[(from * SR) as usize..(to * SR) as usize]));
        let burst = (0..20)
            .map(|k| at(1.2 + k as f32 * 0.02, 1.22 + k as f32 * 0.02))
            .fold(f32::MIN, f32::max);
        assert!(burst > -40.0, "burst {burst}");
        assert!(at(1.7, 2.0) < -90.0, "after {}", at(1.7, 2.0));
    }

    fn index(name: &str) -> usize {
        VOICES.iter().position(|v| v.name == name).unwrap()
    }

    /// A gliding voice (100 → 180 Hz) comes out at one pitch, 110 Hz, and
    /// the Pitch control moves that pitch.
    #[test]
    fn the_speech_computer_holds_one_pitch() {
        let mut phase = 0.0f32;
        let input: Vec<f32> = (0..96000)
            .map(|i| {
                phase += (100.0 + 80.0 * i as f32 / 96000.0) / SR;
                (1..10)
                    .map(|h| 0.1 / h as f32 * (2.0 * PI * h as f32 * phase).sin())
                    .sum()
            })
            .collect();
        for (offset, want) in [(0.0f32, 110.0f32), (5.0, 110.0 * semitones(5.0))] {
            let mut v = VoiceChanger::new(SR);
            v.set_voice(index("Speech Computer"));
            v.pitch = offset;
            let out = run(&mut v, &input);
            for part in [12000..36000, 48000..72000, 72000..96000] {
                let f = pitch(&out[part.clone()]);
                assert!(
                    (f - want).abs() < want * 0.04,
                    "{part:?}: {f} Hz, want {want}"
                );
            }
        }
    }

    /// Police radio: after the speech a 1 kHz beep, then the squelch.
    #[test]
    fn the_police_radio_beeps_after_speech() {
        let mut input = speech(48000);
        input.extend(std::iter::repeat_n(0.0, 48000));
        let mut v = VoiceChanger::new(SR);
        v.set_voice(index("Police Radio"));
        let out = run(&mut v, &input);
        // Find the beep: the 50 ms window from 1.1 s on with a clear 1 kHz tone.
        let found = (0..40).map(|k| (1.1 + k as f32 * 0.01) * SR).any(|start| {
            let part = &out[start as usize..start as usize + 2400];
            {
                // 1 kHz over 50 ms: about 100 zero crossings.
                let crossings = part
                    .windows(2)
                    .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
                    .count();
                rms(part) > 0.02 && (97..=103).contains(&crossings)
            }
        });
        assert!(found, "no 1 kHz beep after the speech");
        assert!(db(rms(&out[(1.8 * SR) as usize..])) < -90.0);
    }
}
