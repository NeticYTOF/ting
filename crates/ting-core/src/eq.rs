//! Equalizer presets: coarse three-band gains (bass / mid / treble in dB).
//! Applied in the output callback with one-pole band splits — cheap, stable,
//! and good enough for a flattering shape change while listening.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqPreset {
    pub name: &'static str,
    /// Bass gain, dB (applies below ~250 Hz).
    pub bass: f32,
    /// Mid gain, dB (250 Hz – 4 kHz).
    pub mid: f32,
    /// Treble gain, dB (above ~4 kHz).
    pub treble: f32,
}

pub const EQ_PRESETS: &[EqPreset] = &[
    EqPreset {
        name: "flat",
        bass: 0.0,
        mid: 0.0,
        treble: 0.0,
    },
    EqPreset {
        name: "bass boost",
        bass: 5.0,
        mid: 0.0,
        treble: 0.5,
    },
    EqPreset {
        name: "vocal",
        bass: -1.5,
        mid: 3.5,
        treble: 1.5,
    },
    EqPreset {
        name: "treble",
        bass: -1.0,
        mid: 0.5,
        treble: 4.5,
    },
    EqPreset {
        name: "late night",
        bass: 2.5,
        mid: 1.0,
        treble: -2.0,
    },
];

/// Linear gain from a dB value.
pub fn gain_from_db(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

pub fn preset_by_name(name: &str) -> Option<EqPreset> {
    EQ_PRESETS.iter().copied().find(|p| p.name == name)
}

impl EqPreset {
    pub fn next(self) -> EqPreset {
        let idx = EQ_PRESETS.iter().position(|p| *p == self).unwrap_or(0);
        EQ_PRESETS[(idx + 1) % EQ_PRESETS.len()]
    }

    /// One-pole filter state for live processing.
    pub fn bands(&self) -> (f32, f32, f32) {
        (
            gain_from_db(self.bass),
            gain_from_db(self.mid),
            gain_from_db(self.treble),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_cycle_and_lookup() {
        let flat = EQ_PRESETS[0];
        let mut cur = flat;
        for _ in 0..EQ_PRESETS.len() {
            cur = cur.next();
        }
        assert_eq!(cur, flat, "eq cycle wraps");
        assert_eq!(preset_by_name("vocal").unwrap().name, "vocal");
        assert!(preset_by_name("none").is_none());
    }

    #[test]
    fn db_to_gain_sane() {
        assert!((gain_from_db(0.0) - 1.0).abs() < 1e-6);
        assert!(gain_from_db(6.0) > 1.9 && gain_from_db(6.0) < 2.1);
        assert!((gain_from_db(-6.0) - 0.5).abs() < 0.01);
    }
}
