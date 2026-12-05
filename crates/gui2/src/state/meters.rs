
use std::collections::HashMap;
use std::time::Instant;

use lm_protocol::MAX_CHANNELS;

/// Kanäle eines Meters: so viele, wie ein Format höchstens hat.
pub const CH: usize = MAX_CHANNELS;

const SILENT: f32 = -90.0;
const EPSILON_DB: f32 = 0.1;
const PEAK_FALL_DB_PER_SEC: f32 = 40.0;
const RMS_SMOOTHING: f32 = 12.0;
const HOLD_TIME_MS: u64 = 1_500;
const HOLD_FALL_DB_PER_SEC: f32 = 12.0;
const CLIP_THRESHOLD_DB: f32 = -0.3;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MeterKey {
    Strip(u32),
    Bus(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterValues {
    pub peak: [f32; CH],
    pub rms: [f32; CH],
    /// Kanäle des Formats (mindestens 2: Mono zeigt wie bisher zwei Balken).
    pub channels: usize,
}

impl MeterValues {
    /// `values`: `[peak, peak, rms, rms]` der ersten beiden Kanäle;
    /// `extra`: `[peak, rms]` jedes weiteren Kanals (Engine-`MeterFrame`).
    pub fn from_frame(values: &[f32], extra: &[[f32; 2]]) -> Self {
        let mut peak = [SILENT; CH];
        let mut rms = [SILENT; CH];
        peak[0] = values.first().copied().unwrap_or(SILENT);
        peak[1] = values.get(1).copied().unwrap_or(SILENT);
        rms[0] = values.get(2).copied().unwrap_or(SILENT);
        rms[1] = values.get(3).copied().unwrap_or(SILENT);
        for (i, [p, r]) in extra.iter().take(CH - 2).enumerate() {
            peak[i + 2] = *p;
            rms[i + 2] = *r;
        }
        Self { peak, rms, channels: (2 + extra.len()).min(CH) }
    }
}

#[derive(Debug, Clone, Default)]
pub struct MeterFrame {
    pub strips: Vec<Vec<f32>>,
    pub buses: Vec<Vec<f32>>,
    /// Weitere Kanäle (ab dem dritten) je Kanal/Bus, `[peak, rms]`.
    pub strip_extra: Vec<Vec<[f32; 2]>>,
    pub bus_extra: Vec<Vec<[f32; 2]>>,
}

#[derive(Debug, Clone)]
pub struct MeterState {
    pub target_peak: [f32; CH],
    pub target_rms: [f32; CH],
    pub peak: [f32; CH],
    pub rms: [f32; CH],
    pub hold: [f32; CH],
    pub hold_at: [Option<Instant>; CH],
    pub channels: usize,
    pub clip: bool,
    pub dirty: bool,
}

impl Default for MeterState {
    fn default() -> Self {
        Self {
            target_peak: [SILENT; CH],
            target_rms: [SILENT; CH],
            peak: [SILENT; CH],
            rms: [SILENT; CH],
            hold: [SILENT; CH],
            hold_at: [None; CH],
            channels: 2,
            clip: false,
            dirty: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterSnapshot {
    pub rms: [f32; CH],
    pub peak: [f32; CH],
    pub hold: [f32; CH],
    pub channels: usize,
    pub clip: bool,
}

impl From<&MeterState> for MeterSnapshot {
    fn from(state: &MeterState) -> Self {
        Self {
            rms: state.rms,
            peak: state.peak,
            hold: state.hold,
            channels: state.channels,
            clip: state.clip,
        }
    }
}

#[derive(Debug, Default)]
pub struct MeterManager {
    states: HashMap<MeterKey, MeterState>,
    last_tick: Option<Instant>,
}

impl MeterManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn snapshot(&self, key: &MeterKey) -> MeterSnapshot {
        self.states
            .get(key)
            .map(MeterSnapshot::from)
            .unwrap_or_else(|| MeterSnapshot::from(&MeterState::default()))
    }

    pub fn ingest_frame(
        &mut self,
        frame: &MeterFrame,
        strip_ids: &[u32],
        bus_ids: &[String],
    ) {
        // Keine eigene Zeitmarke: Der 33-ms-Tick holt die Frames direkt vor
        // `tick` ab (BUG-024). Früher wurde hier `last_tick` auf „jetzt“
        // gesetzt; dann war dt im folgenden Tick ≈ 0, Spitzen fielen nicht und
        // die RMS-Anzeige stand.
        for (index, values) in frame.strips.iter().enumerate() {
            let Some(&id) = strip_ids.get(index) else {
                continue;
            };

            let key = MeterKey::Strip(id);
            let extra = frame.strip_extra.get(index).map(Vec::as_slice).unwrap_or(&[]);
            let values = MeterValues::from_frame(values, extra);

            apply_targets(self.states.entry(key).or_default(), values);
        }

        for (index, values) in frame.buses.iter().enumerate() {
            let Some(id) = bus_ids.get(index) else {
                continue;
            };

            let key = MeterKey::Bus(id.clone());
            let extra = frame.bus_extra.get(index).map(Vec::as_slice).unwrap_or(&[]);
            let values = MeterValues::from_frame(values, extra);

            apply_targets(self.states.entry(key).or_default(), values);
        }
    }

    pub fn clear_clip(&mut self, key: &MeterKey) -> bool {
        if let Some(state) = self.states.get_mut(key) {
            if state.clip {
                state.clip = false;
                state.dirty = true;
                return true;
            }
        }

        false
    }

    pub fn clear_all_clips(&mut self) -> bool {
        let mut changed = false;

        for state in self.states.values_mut() {
            if state.clip {
                state.clip = false;
                state.dirty = true;
                changed = true;
            }
        }

        changed
    }

    /// Verarbeitet einen Animationsschritt.
    ///
    /// Rückgabe: true, wenn die GUI nach diesem Schritt neu zeichnen sollte.
    pub fn tick(&mut self, now: Instant) -> bool {
        let dt = self
            .last_tick
            .map(|last| now.duration_since(last).as_secs_f32())
            .unwrap_or(1.0 / 30.0)
            .clamp(0.0, 0.1);

        self.last_tick = Some(now);

        let mut redraw = false;

        for state in self.states.values_mut() {
            if state.dirty {
                redraw = true;
                state.dirty = false;
            }

            if advance(state, dt, now) {
                redraw = true;
            }
        }

        redraw
    }
}

fn apply_targets(
    state: &mut MeterState,
    values: MeterValues,
) -> bool {
    let mut moved = values.channels != state.channels;
    if moved {
        // Formatwechsel: weggefallene Kanäle sofort leeren.
        for ch in values.channels..CH {
            state.peak[ch] = SILENT;
            state.rms[ch] = SILENT;
            state.hold[ch] = SILENT;
            state.hold_at[ch] = None;
        }
        state.channels = values.channels;
        state.dirty = true;
    }

    for ch in 0..CH {
        if (values.peak[ch] - state.target_peak[ch]).abs() >= EPSILON_DB
            || (values.rms[ch] - state.target_rms[ch]).abs() >= EPSILON_DB
        {
            moved = true;
        }

        state.target_peak[ch] = values.peak[ch];
        state.target_rms[ch] = values.rms[ch];
    }

    moved
}


fn advance(
    state: &mut MeterState,
    dt: f32,
    now: Instant,
) -> bool {
    let mut moved = false;

    for ch in 0..CH {
        let target_peak = state.target_peak[ch];
        let target_rms = state.target_rms[ch];

        // Peak: sofortiger Attack, schneller Fall.
        let peak = if target_peak >= state.peak[ch] {
            target_peak
        } else {
            (state.peak[ch] - PEAK_FALL_DB_PER_SEC * dt).max(SILENT)
        };

        if (peak - state.peak[ch]).abs() >= EPSILON_DB {
            moved = true;
        }

        state.peak[ch] = peak;

        // RMS: geglättete Annäherung an den Zielwert.
        if (target_rms - state.rms[ch]).abs() < EPSILON_DB {
            state.rms[ch] = target_rms;
        } else {
            state.rms[ch] +=
                (target_rms - state.rms[ch]) * (dt * RMS_SMOOTHING).min(1.0);
            moved = true;
        }

        // Peak-Hold: 1,5 Sekunden halten, danach 12 dB/s Abfall.
        if state.peak[ch] >= state.hold[ch] {
            if state.peak[ch] - state.hold[ch] >= EPSILON_DB {
                moved = true;
            }

            state.hold[ch] = state.peak[ch];
            state.hold_at[ch] = Some(now);
        } else if state.hold_at[ch].is_some_and(|at| {
            now.duration_since(at).as_millis() > HOLD_TIME_MS as u128
        }) {
            let hold =
                (state.hold[ch] - HOLD_FALL_DB_PER_SEC * dt).max(SILENT);

            if (hold - state.hold[ch]).abs() >= EPSILON_DB {
                moved = true;
            }

            state.hold[ch] = hold;
        }

        // Clip-Latch.
        if state.peak[ch] >= CLIP_THRESHOLD_DB && !state.clip {
            state.clip = true;
            moved = true;
        }
    }

    if moved {
        state.dirty = true;
    }

    moved
}



#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn frame(peak: f32, rms: f32) -> MeterFrame {
        MeterFrame { strips: vec![vec![peak, peak, rms, rms]], ..MeterFrame::default() }
    }

    /// BUG-024: Der Tick holt die Frames direkt vor `tick` ab. Die Ballistik
    /// muss trotzdem mit der echten Taktzeit laufen: Spitzen fallen, RMS folgt.
    #[test]
    fn frames_ingested_right_before_the_tick_still_move_the_meter() {
        let key = MeterKey::Strip(1);
        let mut m = MeterManager::new();
        // Wie im App-Tick: Zeit des Takts zuerst, dann Frames einlesen, dann `tick`.
        let now = Instant::now();
        m.ingest_frame(&frame(-6.0, -40.0), &[1], &[]);
        m.tick(now);
        assert_eq!(m.snapshot(&key).peak[0], -6.0, "peak rises at once");
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(33));
            let now = Instant::now();
            m.ingest_frame(&frame(-60.0, -20.0), &[1], &[]);
            m.tick(now);
        }
        let s = m.snapshot(&key);
        assert!(s.peak[0] < -15.0, "peak falls at 40 dB/s: {}", s.peak[0]);
        assert!(s.rms[0] > -22.0, "rms follows the target: {}", s.rms[0]);
    }
}
