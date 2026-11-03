
/// Fader taper, dB formatting, meter zone math.

pub const FADER_MIN_DB: f32 = -72.0;
pub const FADER_MAX_DB: f32 = 12.0;

/// Piecewise-linear audio taper.
/// Approximately 55% of the travel covers -12..+12 dB.
const BREAKPOINTS: [(f32, f32); 6] = [
    (0.0, -72.0),
    (0.08, -50.0),
    (0.30, -30.0),
    (0.55, -12.0),
    (0.78, 0.0),
    (1.0, 12.0),
];

/// Converts a normalized fader position (0..=1) to dB.
pub fn pos_to_db(mut position: f32) -> f32 {
    if position <= 0.0 {
        return f32::NEG_INFINITY;
    }

    position = position.min(1.0);

    for pair in BREAKPOINTS.windows(2) {
        let (p0, d0) = pair[0];
        let (p1, d1) = pair[1];

        if position <= p1 {
            return d0 + ((d1 - d0) * (position - p0)) / (p1 - p0);
        }
    }

    FADER_MAX_DB
}

/// Converts dB to a normalized fader position (0..=1).
pub fn db_to_pos(db: f32) -> f32 {
    if db == f32::NEG_INFINITY || db <= FADER_MIN_DB {
        return 0.0;
    }

    let db = db.min(FADER_MAX_DB);

    for pair in BREAKPOINTS.windows(2) {
        let (p0, d0) = pair[0];
        let (p1, d1) = pair[1];

        if db <= d1 {
            return p0 + ((p1 - p0) * (db - d0)) / (d1 - d0);
        }
    }

    1.0
}

/// Formats a dB value as a readout.
pub fn fmt_db(db: f32) -> String {
    if db == f32::NEG_INFINITY || db <= FADER_MIN_DB + 1.0 {
        return "-∞".to_string();
    }

    if db > 0.0 {
        format!("{db:+.1}")
    } else {
        format!("{db:.1}")
    }
}

/// Converts dB gain to linear amplitude.
pub fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

/// Converts linear amplitude to dB.
pub fn linear_to_db(linear: f32) -> f32 {
    if linear <= 0.0 {
        f32::NEG_INFINITY
    } else {
        20.0 * linear.log10()
    }
}

/// Adds dB values as powers, useful for mock bus metering.
pub fn power_sum(dbs: &[f32]) -> f32 {
    let mut power = 0.0;

    for &db in dbs {
        if db > -85.0 {
            power += 10.0_f32.powf(db / 10.0);
        }
    }

    if power <= 0.0 {
        -90.0
    } else {
        10.0 * power.log10()
    }
}
