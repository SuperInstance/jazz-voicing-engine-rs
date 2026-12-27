//! Proving-ground benchmark: parse / voice-lead / comp / walk throughput.
//!
//! Run: `cargo run --release --example bench`

use jazz_voicing_engine::{
    ChordSymbol, CompingGenerator, CompingStyle, VoicingGenerator, VoicingStyle,
    WalkingBassGenerator,
};
use std::hint::black_box;
use std::time::Instant;

fn bench<T>(name: &str, iters: u32, mut f: impl FnMut() -> T) {
    // Warm up, then time.
    black_box(f());
    let start = Instant::now();
    let mut acc = 0usize;
    for _ in 0..iters {
        acc += std::mem::size_of_val(&black_box(f()));
    }
    let elapsed = start.elapsed();
    println!(
        "{name:<42} {iters:>8} iters  {:>9.1} us/iter  ({:.2}M iters/s)  [{}]",
        elapsed.as_secs_f64() * 1e6 / iters as f64,
        iters as f64 / elapsed.as_secs_f64() / 1e6,
        acc
    );
}

fn main() {
    let symbols = [
        "Cm7", "F7", "Bbmaj7", "Ebmaj7", "Am7b5", "D7", "Gm7", "C7b9#5", "F#maj7", "Bb7#11",
        "Emaj9", "G7alt",
    ];
    let chords: Vec<ChordSymbol> = symbols
        .iter()
        .map(|s| ChordSymbol::parse(s).unwrap())
        .collect();
    let progression: Vec<ChordSymbol> = chords.iter().cycle().take(32).cloned().collect();

    bench("parse 12 chord symbols", 100_000, || {
        symbols
            .iter()
            .map(|s| ChordSymbol::parse(s).unwrap())
            .collect::<Vec<_>>()
    });
    for style in [
        VoicingStyle::Drop2,
        VoicingStyle::Rootless,
        VoicingStyle::Quartal,
        VoicingStyle::Shell,
    ] {
        let gen = VoicingGenerator::new(style);
        bench(
            &format!("voice_lead 32 chords ({})", style.as_str()),
            20_000,
            || gen.voice_lead(&progression),
        );
    }
    let comp = CompingGenerator::new(CompingStyle::BillEvans);
    bench("comp 32 chords / 32 bars (bill_evans)", 5_000, || {
        comp.comp(&progression, 32, (4, 4))
    });
    let bass = WalkingBassGenerator::default();
    bench("walk 32 chords / 32 bars", 20_000, || {
        bass.walk(&progression, 32, 140)
    });
    bench("pitches() x12 chords", 200_000, || {
        chords.iter().map(|c| c.pitches()).collect::<Vec<_>>()
    });
}
