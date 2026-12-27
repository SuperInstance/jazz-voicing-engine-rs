//! "Autumn Leaves"-style arrangement: rootless voice-led voicings,
//! Bill Evans comping, and a walking bass line, exported to MIDI.
//!
//! Run: `cargo run --example autumn_leaves [output.mid]`

use jazz_voicing_engine::{
    midi_file_bytes, ChordSymbol, CompingGenerator, CompingStyle, MidiEvent, MidiEventKind,
    VoicingGenerator, VoicingStyle, WalkingBassGenerator,
};

fn main() {
    let symbols = ["Cm7", "F7", "Bbmaj7", "Ebmaj7", "Am7b5", "D7", "Gm7", "Gm7"];
    // Am7b5 parses via the m7b5 compound quality.
    let chords: Vec<ChordSymbol> = symbols
        .iter()
        .map(|s| ChordSymbol::parse(s).unwrap())
        .collect();

    let gen = VoicingGenerator::new(VoicingStyle::Rootless);
    println!("Rootless voice-led voicings:");
    for v in gen.voice_lead(&chords) {
        println!(
            "  {:<8} {:?}  bass {:?}",
            v.chord.to_string(),
            v.pitches,
            v.bass_note
        );
    }

    let bpm = 140;
    let comp = CompingGenerator::new(CompingStyle::BillEvans).comp(&chords, 8, (4, 4));
    println!("\nBill Evans comping: {} hits over 8 bars", comp.len());
    for e in comp.iter().take(6) {
        println!(
            "  beat {:>5.2}  {:<8} vel {}",
            e.start_beat,
            e.voicing.chord.to_string(),
            e.velocity
        );
    }

    let bass = WalkingBassGenerator::default().walk(&chords, 8, bpm);
    println!("\nWalking bass ({} notes):", bass.len());
    println!("  {:?}", bass.iter().map(|(p, _)| p).collect::<Vec<_>>());

    // Merge comping (channel 0) + bass (channel 1) into one MIDI file.
    let mut events: Vec<MidiEvent> = comp.iter().flat_map(|e| e.to_midi_events(bpm, 0)).collect();
    for (pitch, start) in &bass {
        let dur = 60.0 / bpm as f64;
        events.push(MidiEvent {
            kind: MidiEventKind::NoteOn,
            note: *pitch,
            time: *start,
            channel: 1,
            velocity: 90,
        });
        events.push(MidiEvent {
            kind: MidiEventKind::NoteOff,
            note: *pitch,
            time: start + dur,
            channel: 1,
            velocity: 0,
        });
    }
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "autumn_leaves.mid".into());
    std::fs::write(&path, midi_file_bytes(&events, bpm)).unwrap();
    println!("\nWrote {path} ({} events, {bpm} bpm)", events.len());
}
