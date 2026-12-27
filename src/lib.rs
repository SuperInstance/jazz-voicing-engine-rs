//! Jazz piano voicing, comping, and walking bass generation.
//!
//! A faithful Rust port of
//! [SuperInstance/jazz-voicing-engine](https://github.com/SuperInstance/jazz-voicing-engine)
//! (Python, MIT). Parse standard chord symbols, voice-lead them smoothly
//! in drop-2 / rootless / quartal / shell / guide-tone styles, generate
//! comping patterns in the style of Bill Evans, Wynton Kelly, Herbie
//! Hancock, Red Garland, Freddie Green, and Tommy Flanagan, walk a bass
//! line, and export Standard MIDI Files — with zero dependencies.
//!
//! The seeded generators reproduce the Python original's output exactly:
//! both seed `random.Random(42)`, and [`rng::PythonRng`] reimplements
//! CPython's Mersenne Twister seeding bit-for-bit.
//!
//! ```
//! use jazz_voicing_engine::{ChordSymbol, VoicingGenerator, VoicingStyle};
//!
//! let gen = VoicingGenerator::new(VoicingStyle::Rootless);
//! let chords: Vec<_> = ["Cm7", "F7", "Bbmaj7", "Ebmaj7"]
//!     .iter()
//!     .map(|c| ChordSymbol::parse(c).unwrap())
//!     .collect();
//! let voicings = gen.voice_lead(&chords);
//! assert_eq!(voicings[0].pitches, vec![63, 67, 69, 70]);
//! assert_eq!(voicings[1].pitches, vec![63, 65, 69, 69]); // minimal movement
//! ```

#![doc = include_str!("../README.md")]
pub mod chord;
pub mod comping;
pub mod generator;
pub mod rng;
pub mod voicing;
pub mod walking_bass;

pub use chord::{ChordSymbol, ParseError, Quality};
pub use comping::{CompingEvent, CompingGenerator, CompingStyle};
pub use generator::{semitone_distance, VoicingGenerator};
pub use voicing::{midi_file_bytes, MidiEvent, MidiEventKind, Voicing, VoicingStyle};
pub use walking_bass::{WalkingBassGenerator, WalkingBassStyle};
