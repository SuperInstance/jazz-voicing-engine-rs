//! Parity tests against the Python original
//! (github.com/SuperInstance/jazz-voicing-engine).
//!
//! The Python test suite's assertions are transcribed, and exact pitch
//! vectors are hand-derived from the Python source semantics (the seeded
//! RNG is CPython's Mersenne Twister, reimplemented in `rng`).

use jazz_voicing_engine::{
    ChordSymbol, CompingGenerator, CompingStyle, MidiEventKind, Quality, Voicing, VoicingGenerator,
    VoicingStyle, WalkingBassGenerator,
};

fn parse_all(symbols: &[&str]) -> Vec<ChordSymbol> {
    symbols
        .iter()
        .map(|s| ChordSymbol::parse(s).unwrap())
        .collect()
}

// --- Chord parsing (transcribed from tests/test_voicings.py) ---

#[test]
fn parse_cm7() {
    let c = ChordSymbol::parse("Cm7").unwrap();
    assert_eq!(c.root, 0);
    assert_eq!(c.quality, Quality::Min7);
    for pc in [0, 3, 7, 10] {
        assert!(c.pitches().contains(&pc));
    }
}

#[test]
fn parse_g7alt() {
    let c = ChordSymbol::parse("G7alt").unwrap();
    assert_eq!((c.root, c.quality), (7, Quality::Alt7));
}

#[test]
fn parse_dm7b5() {
    let c = ChordSymbol::parse("Dm7b5").unwrap();
    assert_eq!((c.root, c.quality), (2, Quality::M7b5));
    assert_eq!(c.pitches(), vec![0, 2, 5, 8]); // D F Ab C
}

#[test]
fn parse_fsharp_maj7() {
    let c = ChordSymbol::parse("F#maj7").unwrap();
    assert_eq!((c.root, c.quality), (6, Quality::Maj7));
}

#[test]
fn parse_bb7_sharp11() {
    let c = ChordSymbol::parse("Bb7#11").unwrap();
    assert_eq!((c.root, c.quality), (10, Quality::Dominant7));
    assert!(c.alterations.iter().any(|a| a == "#11"));
    assert_eq!(c.pitches(), vec![2, 4, 5, 8, 10]);
}

#[test]
fn parse_emaj9() {
    let c = ChordSymbol::parse("Emaj9").unwrap();
    assert_eq!((c.root, c.quality), (4, Quality::Maj7));
    assert!(c.extensions.contains(&9));
}

#[test]
fn parse_c7_and_fmin7() {
    assert_eq!(
        ChordSymbol::parse("C7").unwrap().quality,
        Quality::Dominant7
    );
    let f = ChordSymbol::parse("Fmin7").unwrap();
    assert_eq!((f.root, f.quality), (5, Quality::Min7));
}

#[test]
fn pitch_classes() {
    assert_eq!(
        ChordSymbol::parse("Cmaj7").unwrap().pitches(),
        vec![0, 4, 7, 11]
    );
    assert_eq!(
        ChordSymbol::parse("G7").unwrap().pitches(),
        vec![2, 5, 7, 11]
    );
}

#[test]
fn third_and_seventh() {
    let c = ChordSymbol::parse("Cmaj7").unwrap();
    assert_eq!((c.third(), c.seventh()), (Some(4), Some(11)));
    let c = ChordSymbol::parse("Cm7").unwrap();
    assert_eq!((c.third(), c.seventh()), (Some(3), Some(10)));
}

#[test]
fn parse_quirks_match_python() {
    // Bare "m" is min7 in the Python original, not a minor triad.
    assert_eq!(ChordSymbol::parse("Cm").unwrap().quality, Quality::Min7);
    assert_eq!(ChordSymbol::parse("Cmin").unwrap().quality, Quality::Min);
    // Am9 -> dominant 7 + 9; C9 -> maj7 + 9.
    let am9 = ChordSymbol::parse("Am9").unwrap();
    assert_eq!(
        (am9.quality, am9.extensions.clone()),
        (Quality::Dominant7, vec![9])
    );
    let c9 = ChordSymbol::parse("C9").unwrap();
    assert_eq!(
        (c9.quality, c9.extensions.clone()),
        (Quality::Maj7, vec![9])
    );
    // Alterations replace natural degrees.
    assert_eq!(
        ChordSymbol::parse("C7b9#5").unwrap().pitches(),
        vec![0, 1, 4, 8, 10]
    );
    assert!(ChordSymbol::parse("H7").is_err());
    assert!(ChordSymbol::parse("").is_err());
}

// --- Voicing styles: exact vectors hand-derived from generator.py ---

#[test]
fn exact_style_voicings() {
    let gen = VoicingGenerator::default(); // register (48, 84)
    let v = gen.drop_2(&ChordSymbol::parse("Cmaj7").unwrap());
    assert_eq!(v.pitches, vec![55, 60, 64, 71]);
    assert_eq!(v.style, VoicingStyle::Drop2);

    let v = gen.rootless(&ChordSymbol::parse("Cm7").unwrap(), None);
    assert_eq!(v.pitches, vec![63, 67, 69, 70]);
    assert_eq!(v.bass_note, Some(36));

    let v = gen.quartal(&ChordSymbol::parse("Dm7").unwrap());
    assert_eq!(v.pitches, vec![62, 67, 72, 77]);

    let v = gen.shell(&ChordSymbol::parse("G7").unwrap());
    assert_eq!(v.pitches, vec![65, 71]);

    // Guide tones return the shell voicing (label included), as in Python.
    let v = gen.guide_tones(&ChordSymbol::parse("Fm7").unwrap());
    assert_eq!(v.pitches, vec![63, 68]);
    assert_eq!(v.style, VoicingStyle::Shell);
}

#[test]
fn styles_in_register() {
    let gen = VoicingGenerator::default();
    for sym in ["Cmaj7", "Dm7", "G7", "Bbmaj7", "F#m7b5", "E7alt"] {
        let chord = ChordSymbol::parse(sym).unwrap();
        for v in [
            gen.drop_2(&chord),
            gen.rootless(&chord, None),
            gen.quartal(&chord),
            gen.shell(&chord),
        ] {
            assert!(
                v.pitches.iter().all(|p| (48..=84).contains(p)),
                "{sym}: {:?}",
                v.pitches
            );
            assert!(v.pitches.len() >= 2);
        }
    }
}

// --- Voice leading ---

#[test]
fn voice_lead_exact_rootless_sequence() {
    // Hand-derived from _voice_lead_single semantics, duplicates included.
    let gen = VoicingGenerator::new(VoicingStyle::Rootless);
    let chords = parse_all(&["Cm7", "F7", "Bbmaj7", "Ebmaj7"]);
    let voicings = gen.voice_lead(&chords);
    let pitches: Vec<_> = voicings.iter().map(|v| v.pitches.clone()).collect();
    assert_eq!(
        pitches,
        vec![
            vec![63, 67, 69, 70],
            vec![63, 65, 69, 69],
            vec![62, 65, 69, 69],
            vec![62, 63, 67, 70],
        ]
    );
    let bass: Vec<_> = voicings.iter().map(|v| v.bass_note).collect();
    assert_eq!(bass, vec![Some(36), Some(41), Some(46), Some(39)]);
}

#[test]
fn voice_lead_minimizes_movement() {
    let gen = VoicingGenerator::new(VoicingStyle::Drop2);
    let chords = parse_all(&["Cmaj7", "Dm7", "G7", "Cmaj7"]);
    let voicings = gen.voice_lead(&chords);
    assert_eq!(voicings.len(), 4);
    let mut total = 0;
    for w in voicings.windows(2) {
        let n = w[0].pitches.len().min(w[1].pitches.len());
        for j in 0..n {
            total += (w[1].pitches[j] - w[0].pitches[j]).abs();
        }
    }
    assert!(total < 80, "voice leading too choppy: total={total}");
    assert!(gen.voice_lead(&[]).is_empty());
}

// --- Walking bass ---

#[test]
fn walking_bass_roots_and_range() {
    let chords = parse_all(&["Cmaj7", "Am7", "Dm7", "G7"]);
    let notes = WalkingBassGenerator::default().walk(&chords, 4, 120);
    assert_eq!(notes.len(), 16);
    assert_eq!(notes[0].0 % 12, 0);
    for (i, chord) in chords.iter().enumerate() {
        assert_eq!(notes[i * 4].0 % 12, chord.root as i32);
    }
    // Exact first bar, from the seeded Random(42) sequence:
    // root C, nearest chord tone (the root again), fifth G (random()=0.639<0.7),
    // chromatic approach Ab->A (random()=0.025<0.3).
    let first_bar: Vec<i32> = notes[..4].iter().map(|n| n.0).collect();
    assert_eq!(first_bar, vec![36, 36, 31, 32]);
    assert_eq!(notes[1].1, 0.5); // beat 2 at 120bpm

    let chords = parse_all(&["Cm7", "F7"]);
    for (pitch, _) in WalkingBassGenerator::default().walk(&chords, 2, 120) {
        assert!((28..=48).contains(&pitch));
    }
    // Deterministic across calls (fresh Random(42) each time).
    let a = WalkingBassGenerator::default().walk(&chords, 2, 120);
    let b = WalkingBassGenerator::default().walk(&chords, 2, 120);
    assert_eq!(a, b);
}

// --- Comping ---

#[test]
fn comping_all_styles() {
    let chords = parse_all(&["Cmaj7", "Am7", "Dm7", "G7"]);
    for style in CompingStyle::ALL {
        let events = CompingGenerator::new(style).comp(&chords, 4, (4, 4));
        assert!(events.len() >= chords.len(), "{}", style.as_str());
        assert!(events.iter().all(|e| (1..=127).contains(&e.velocity)));
        assert!(events.iter().all(|e| e.start_beat < 16.0));
        assert!(events.iter().all(|e| (0.25..=2.0).contains(&e.duration)));
    }
    // Bill Evans: 6 hits per chord slot, 4 chords over 16 beats.
    let events = CompingGenerator::default().comp(&chords, 4, (4, 4));
    assert_eq!(events.len(), 24);
    assert_eq!(events[0].start_beat, 0.0);
    // Deterministic (seeded jitter).
    let again = CompingGenerator::default().comp(&chords, 4, (4, 4));
    assert_eq!(
        events.iter().map(|e| e.velocity).collect::<Vec<_>>(),
        again.iter().map(|e| e.velocity).collect::<Vec<_>>()
    );
    // README aliases resolve.
    assert_eq!(
        CompingStyle::from_name("kelly"),
        Some(CompingStyle::WyntonKelly)
    );
    assert_eq!(CompingStyle::from_name("nope"), None);
}

// --- MIDI events / file ---

#[test]
fn midi_events() {
    let chord = ChordSymbol::parse("Cmaj7").unwrap();
    let v = Voicing::new(vec![60, 64, 67, 71], chord, VoicingStyle::Drop2);
    let events = v.to_midi_events(0.0, 1.0, 0, 80);
    assert_eq!(events.len(), 8);
    assert_eq!(
        events
            .iter()
            .filter(|e| e.kind == MidiEventKind::NoteOn)
            .count(),
        4
    );
    assert!(events
        .iter()
        .filter(|e| e.kind == MidiEventKind::NoteOn)
        .all(|e| e.time == 0.0));
    assert!(events
        .iter()
        .filter(|e| e.kind == MidiEventKind::NoteOff)
        .all(|e| e.time == 1.0));

    let chord = ChordSymbol::parse("Cm7").unwrap();
    let mut v = Voicing::new(vec![60, 63, 67, 70], chord, VoicingStyle::Rootless);
    v.bass_note = Some(36);
    let events = v.to_midi_events(0.0, 2.0, 0, 80);
    assert!(events
        .iter()
        .any(|e| e.kind == MidiEventKind::NoteOn && e.note == 36));
}

#[test]
fn midi_file_bytes_are_valid_smf() {
    let chord = ChordSymbol::parse("Cmaj7").unwrap();
    let v = Voicing::new(vec![60, 64, 67, 71], chord, VoicingStyle::Drop2);
    let bytes = jazz_voicing_engine::midi_file_bytes(&v.to_midi_events(0.0, 1.0, 0, 80), 120);
    assert_eq!(&bytes[0..4], b"MThd");
    assert!(bytes.windows(4).any(|w| w == b"MTrk"));
    // 120bpm -> 500000 us/beat = 0x07A120; note-on C4 velocity 80 present.
    assert!(bytes.windows(3).any(|w| w == [0x07, 0xA1, 0x20]));
    assert!(bytes.windows(3).any(|w| w == [0x90, 60, 80]));
    assert!(bytes.windows(3).any(|w| w == [0x80, 60, 0]));
}
