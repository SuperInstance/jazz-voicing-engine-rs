//! Comping pattern generator in the style of various jazz pianists.
//! Faithful port of `jazz_voicing_engine/comping.py`, including the
//! `random.Random(42)` velocity jitter (see [`crate::rng`]).

use crate::chord::ChordSymbol;
use crate::generator::VoicingGenerator;
use crate::rng::PythonRng;
use crate::voicing::{MidiEvent, Voicing, VoicingStyle};

/// Comping styles. Canonical names are the Python original's `STYLES`
/// keys; the short aliases its README documents (`kelly`, `evans`,
/// `hancock`, `garland`) are also accepted by [`CompingStyle::from_name`]
/// (the Python original raises `ValueError` for those).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CompingStyle {
    FreddieGreen,
    WyntonKelly,
    BillEvans,
    HerbieHancock,
    RedGarland,
    TommyFlanagan,
}

pub struct CompingConfig {
    pub description: &'static str,
    pub density: f64,
    /// (beat offset within the bar, relative velocity) pairs.
    pub rhythm: &'static [(f64, f64)],
    pub voicing_style: VoicingStyle,
    pub velocity_range: (i64, i64),
}

impl CompingStyle {
    pub const ALL: [CompingStyle; 6] = [
        CompingStyle::FreddieGreen,
        CompingStyle::WyntonKelly,
        CompingStyle::BillEvans,
        CompingStyle::HerbieHancock,
        CompingStyle::RedGarland,
        CompingStyle::TommyFlanagan,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            CompingStyle::FreddieGreen => "freddie_green",
            CompingStyle::WyntonKelly => "wynton_kelly",
            CompingStyle::BillEvans => "bill_evans",
            CompingStyle::HerbieHancock => "herbie_hancock",
            CompingStyle::RedGarland => "red_garland",
            CompingStyle::TommyFlanagan => "tommy_flanagan",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "freddie_green" | "green" => CompingStyle::FreddieGreen,
            "wynton_kelly" | "kelly" => CompingStyle::WyntonKelly,
            "bill_evans" | "evans" => CompingStyle::BillEvans,
            "herbie_hancock" | "hancock" => CompingStyle::HerbieHancock,
            "red_garland" | "garland" => CompingStyle::RedGarland,
            "tommy_flanagan" | "flanagan" => CompingStyle::TommyFlanagan,
            _ => return None,
        })
    }

    pub fn config(&self) -> CompingConfig {
        match self {
            CompingStyle::FreddieGreen => CompingConfig {
                description: "Quarter-note shells, swing feel",
                density: 0.5,
                rhythm: &[(0.0, 0.9), (1.0, 0.7), (2.0, 0.8), (3.0, 0.6)],
                voicing_style: VoicingStyle::Shell,
                velocity_range: (70, 90),
            },
            CompingStyle::WyntonKelly => CompingConfig {
                description: "Rhythmic, bluesy comping",
                density: 0.6,
                rhythm: &[
                    (0.0, 0.8),
                    (0.75, 0.5),
                    (1.5, 0.7),
                    (2.0, 0.9),
                    (3.0, 0.6),
                    (3.25, 0.4),
                ],
                voicing_style: VoicingStyle::Rootless,
                velocity_range: (60, 95),
            },
            CompingStyle::BillEvans => CompingConfig {
                description: "Open, intervallic, floating",
                density: 0.55,
                rhythm: &[
                    (0.0, 0.6),
                    (0.5, 0.3),
                    (1.5, 0.8),
                    (2.5, 0.5),
                    (3.0, 0.7),
                    (3.5, 0.4),
                ],
                voicing_style: VoicingStyle::Drop2,
                velocity_range: (50, 85),
            },
            CompingStyle::HerbieHancock => CompingConfig {
                description: "Angular, rhythmic stabs",
                density: 0.5,
                rhythm: &[
                    (0.0, 0.9),
                    (0.75, 0.7),
                    (1.0, 0.3),
                    (2.0, 0.8),
                    (2.75, 0.6),
                    (3.5, 0.5),
                ],
                voicing_style: VoicingStyle::Rootless,
                velocity_range: (55, 100),
            },
            CompingStyle::RedGarland => CompingConfig {
                description: "Block chords, bumps",
                density: 0.65,
                rhythm: &[
                    (0.0, 0.8),
                    (0.5, 0.6),
                    (1.0, 0.7),
                    (1.5, 0.5),
                    (2.0, 0.9),
                    (2.5, 0.6),
                    (3.0, 0.8),
                    (3.5, 0.5),
                ],
                voicing_style: VoicingStyle::Drop2,
                velocity_range: (65, 95),
            },
            CompingStyle::TommyFlanagan => CompingConfig {
                description: "Sparse, melodic comping",
                density: 0.4,
                rhythm: &[(0.0, 0.7), (2.0, 0.8), (3.5, 0.5)],
                voicing_style: VoicingStyle::Shell,
                velocity_range: (55, 85),
            },
        }
    }
}

/// A single comping hit.
#[derive(Clone, Debug, PartialEq)]
pub struct CompingEvent {
    pub voicing: Voicing,
    pub start_beat: f64,
    /// Duration in beats.
    pub duration: f64,
    pub velocity: u8,
}

impl CompingEvent {
    pub fn to_midi_events(&self, bpm: u32, channel: u8) -> Vec<MidiEvent> {
        let start_sec = self.start_beat * 60.0 / bpm as f64;
        let dur_sec = self.duration * 60.0 / bpm as f64;
        self.voicing
            .to_midi_events(start_sec, dur_sec, channel, self.velocity)
    }
}

/// Generate comping patterns in a specific pianist's style.
#[derive(Clone, Copy, Debug)]
pub struct CompingGenerator {
    pub style: CompingStyle,
}

impl Default for CompingGenerator {
    fn default() -> Self {
        CompingGenerator {
            style: CompingStyle::BillEvans,
        }
    }
}

impl CompingGenerator {
    pub fn new(style: CompingStyle) -> Self {
        CompingGenerator { style }
    }

    /// Generate comping rhythm + voicings. Chords are distributed evenly
    /// across `bars`; each chord slot gets the style's rhythm pattern
    /// (hits past the end of the form are dropped). Velocity jitter uses
    /// a fresh `Random(42)` per call, exactly as the Python original, so
    /// output is deterministic and identical to Python's.
    pub fn comp(
        &self,
        chords: &[ChordSymbol],
        bars: usize,
        time_signature: (usize, usize),
    ) -> Vec<CompingEvent> {
        let config = self.style.config();
        let beats_per_bar = time_signature.0 as f64;
        let total_beats = bars as f64 * beats_per_bar;
        let beats_per_chord = total_beats / chords.len().max(1) as f64;

        let gen = VoicingGenerator::with_register(config.voicing_style, (48, 84));
        let voicings = gen.voice_lead(chords);

        let mut events = Vec::new();
        let mut rng = PythonRng::new(42);
        let (vel_lo, vel_hi) = config.velocity_range;

        for (i, voicing) in voicings.into_iter().enumerate() {
            let chord_start_beat = i as f64 * beats_per_chord;
            let chord_end_beat = chord_start_beat + beats_per_chord;
            for &(beat_offset, rel_vel) in config.rhythm {
                let absolute_beat = chord_start_beat + beat_offset;
                if absolute_beat >= total_beats {
                    continue;
                }
                let base = (vel_lo as f64 + (vel_hi - vel_lo) as f64 * rel_vel) as i64;
                let velocity = (base + rng.randint(-8, 8)).clamp(1, 127) as u8;

                let next_hit = config
                    .rhythm
                    .iter()
                    .map(|(bo, _)| chord_start_beat + bo)
                    .filter(|b| *b > absolute_beat && *b < chord_end_beat)
                    .fold(f64::INFINITY, f64::min);
                let duration = if next_hit.is_finite() {
                    next_hit - absolute_beat
                } else {
                    chord_end_beat - absolute_beat
                }
                .clamp(0.25, 2.0);

                events.push(CompingEvent {
                    voicing: voicing.clone(),
                    start_beat: absolute_beat,
                    duration,
                    velocity,
                });
            }
        }
        events
    }
}
