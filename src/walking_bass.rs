//! Walking bass line generator. Faithful port of
//! `jazz_voicing_engine/walking_bass.py`, including the seeded
//! `random.Random(42)` approach-note choices (see [`crate::rng`]).

use crate::chord::{ChordSymbol, Quality};
use crate::rng::PythonRng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WalkingBassStyle {
    RayBrown,
    PaulChambers,
    RonCarter,
    Default,
}

impl WalkingBassStyle {
    pub fn as_str(&self) -> &'static str {
        match self {
            WalkingBassStyle::RayBrown => "ray_brown",
            WalkingBassStyle::PaulChambers => "paul_chambers",
            WalkingBassStyle::RonCarter => "ron_carter",
            WalkingBassStyle::Default => "default",
        }
    }

    /// Unknown names fall back to the default style, as in Python.
    pub fn from_name(name: &str) -> Self {
        match name {
            "ray_brown" => WalkingBassStyle::RayBrown,
            "paul_chambers" => WalkingBassStyle::PaulChambers,
            "ron_carter" => WalkingBassStyle::RonCarter,
            _ => WalkingBassStyle::Default,
        }
    }

    fn chromatic_ratio(&self) -> f64 {
        match self {
            WalkingBassStyle::RayBrown => 0.3,
            WalkingBassStyle::PaulChambers => 0.25,
            WalkingBassStyle::RonCarter => 0.35,
            WalkingBassStyle::Default => 0.3,
        }
    }
}

const BASS_REGISTER: (i32, i32) = (28, 48);

/// Put pitch class `pc` in the bass register near `prefer`. As in the
/// Python original, a `pc` above 11 never matches in-range and falls
/// through to the octave fallback (scale degrees can exceed 11).
fn in_bass_range(pc: i32, prefer: i32) -> i32 {
    let mut best: Option<i32> = None;
    if (0..12).contains(&pc) {
        let lo = BASS_REGISTER.0;
        let mut p = lo + (pc - lo.rem_euclid(12)).rem_euclid(12);
        while p <= BASS_REGISTER.1 {
            if best.map_or(true, |b| (p - prefer).abs() < (b - prefer).abs()) {
                best = Some(p);
            }
            p += 12;
        }
    }
    match best {
        Some(b) => b,
        None => {
            let mut b = pc + (prefer.div_euclid(12)) * 12;
            while b < BASS_REGISTER.0 {
                b += 12;
            }
            while b > BASS_REGISTER.1 {
                b -= 12;
            }
            b
        }
    }
}

fn chord_tones(chord: &ChordSymbol) -> Vec<i32> {
    chord
        .quality
        .intervals()
        .iter()
        .map(|iv| (chord.root as i32 + *iv as i32) % 12)
        .collect()
}

/// Approximate scale tones for the chord. Values are root + interval and
/// may exceed 11, exactly as the Python original returns them.
fn scale_degrees(chord: &ChordSymbol) -> Vec<i32> {
    let root = chord.root as i32;
    let intervals: &[i32] = match chord.quality {
        Quality::Min7 | Quality::M7b5 | Quality::Min => &[0, 2, 3, 5, 7, 9, 10],
        Quality::Dominant7 | Quality::Alt7 | Quality::Sus4 => &[0, 2, 4, 5, 7, 9, 10],
        Quality::Maj7 | Quality::Maj => &[0, 2, 4, 5, 7, 9, 11],
        Quality::Dim7 | Quality::Dim => &[0, 2, 3, 5, 6, 8, 9, 11],
        Quality::Aug7 | Quality::Aug => &[0, 2, 4, 6, 7, 9, 10],
    };
    intervals.iter().map(|i| root + i).collect()
}

/// Generate idiomatic walking bass lines: root on beat 1 of each chord,
/// nearest chord tone on beat 2, fifth/passing tone on beat 3, and a
/// chromatic/scale/dominant approach to the next root on beat 4.
#[derive(Clone, Copy, Debug)]
pub struct WalkingBassGenerator {
    pub style: WalkingBassStyle,
}

impl Default for WalkingBassGenerator {
    fn default() -> Self {
        WalkingBassGenerator {
            style: WalkingBassStyle::RayBrown,
        }
    }
}

impl WalkingBassGenerator {
    pub fn new(style: WalkingBassStyle) -> Self {
        WalkingBassGenerator { style }
    }

    /// Walk `chords` over `bars` bars of 4/4 at `bpm`. Returns
    /// `(pitch, start_time_in_seconds)` per quarter note.
    ///
    /// Note: the Python original's `walk()` takes its own `style`
    /// argument that overrides the constructor's; here the constructor
    /// style is the one used. Empty `chords` returns an empty line
    /// (Python raises `IndexError`).
    pub fn walk(&self, chords: &[ChordSymbol], bars: usize, bpm: u32) -> Vec<(i32, f64)> {
        if chords.is_empty() {
            return Vec::new();
        }
        let chromatic_ratio = self.style.chromatic_ratio();
        let mut rng = PythonRng::new(42);
        let total_beats = bars * 4;
        let beats_per_chord = total_beats as f64 / chords.len().max(1) as f64;

        let mut notes: Vec<(i32, f64)> = Vec::with_capacity(total_beats);
        let mut current_pitch: Option<i32> = None;

        for beat in 0..total_beats {
            let chord_idx = ((beat as f64 / beats_per_chord) as usize).min(chords.len() - 1);
            let chord = &chords[chord_idx];
            let next_chord = &chords[(chord_idx + 1).min(chords.len() - 1)];
            let beat_in_chord = beat as i64 - (chord_idx as f64 * beats_per_chord) as i64;
            let time_sec = beat as f64 * 60.0 / bpm as f64;

            let pitch = if beat == 0 || current_pitch.is_none() {
                in_bass_range(chord.root as i32, BASS_REGISTER.0 + 12)
            } else if beat_in_chord == 0 {
                // current_pitch is Some here (None took the first branch).
                in_bass_range(
                    chord.root as i32,
                    current_pitch.unwrap_or(BASS_REGISTER.0 + 12),
                )
            } else if beat_in_chord == 1 {
                let tones = chord_tones(chord);
                let cur = current_pitch.unwrap_or(BASS_REGISTER.0 + 12);
                // Python's min() keeps the first of equal minima.
                tones
                    .iter()
                    .map(|t| in_bass_range(*t, cur))
                    .fold(None::<i32>, |best, p| match best {
                        Some(b) if (b - cur).abs() <= (p - cur).abs() => Some(b),
                        _ => Some(p),
                    })
                    .unwrap()
            } else if beat_in_chord == 2 {
                let cur = current_pitch.unwrap_or(36);
                if rng.random() < 0.7 {
                    let fifth = (chord.root as i32 + 7) % 12;
                    in_bass_range(fifth, cur)
                } else {
                    let scale = scale_degrees(chord);
                    let idx = rng.choice_index(scale.len());
                    in_bass_range(scale[idx], cur)
                }
            } else {
                // Approach note to the next chord's root.
                let cur = current_pitch.unwrap_or(36);
                let next_root = next_chord.root as i32;
                if rng.random() < chromatic_ratio {
                    let above = (next_root + 1) % 12;
                    let below = (next_root - 1).rem_euclid(12);
                    let a = in_bass_range(above, cur);
                    let b = in_bass_range(below, cur);
                    if (a - cur).abs() <= (b - cur).abs() {
                        a
                    } else {
                        b
                    }
                } else if rng.random() < 0.5 {
                    let scale = scale_degrees(chord);
                    let candidates: Vec<i32> = scale
                        .iter()
                        .map(|s| s % 12)
                        .filter(|c| *c != next_root)
                        .collect();
                    let pc = candidates.iter().fold(None::<i32>, |best, c| match best {
                        Some(b) if (b - next_root).abs() <= (*c - next_root).abs() => Some(b),
                        _ => Some(*c),
                    });
                    if let Some(pc) = pc {
                        in_bass_range(pc, cur)
                    } else {
                        in_bass_range((next_root - 1).rem_euclid(12), cur)
                    }
                } else {
                    let dom = (next_root + 7) % 12;
                    in_bass_range(dom, cur)
                }
            };

            current_pitch = Some(pitch);
            notes.push((pitch, time_sec));
        }
        notes
    }
}
