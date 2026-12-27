# jazz-voicing-engine

Jazz piano voicing, comping & walking bass generation in Rust — a faithful
port of [SuperInstance/jazz-voicing-engine](https://github.com/SuperInstance/jazz-voicing-engine)
(Python, MIT), with zero dependencies.

> **Note on the Python original:** its README says
> `pip install jazz-voicing-engine`, but that package was never published —
> PyPI returns 404 for it (verified 2026-12-26). This crate is the first
> published release of the engine in any registry.

Generate intelligent jazz piano voicings with voice leading, comping
patterns in the style of legendary pianists, and walking bass lines.
Parse standard chord symbols, voice-lead them smoothly, and export to
MIDI — no `mido`-equivalent dependency needed; Standard MIDI Files are
written directly.

## Install

```toml
[dependencies]
jazz-voicing-engine = "0.1"
```

## Quick start

```rust
use jazz_voicing_engine::{ChordSymbol, VoicingGenerator, VoicingStyle};

let gen = VoicingGenerator::new(VoicingStyle::Rootless);
let chords: Vec<_> = ["Cm7", "F7", "Bbmaj7", "Ebmaj7"]
    .iter()
    .map(|c| ChordSymbol::parse(c).unwrap())
    .collect();
for v in gen.voice_lead(&chords) {
    println!("{} {:?}", v.chord, v.pitches);
}
// Cmin7  [63, 67, 69, 70]
// F7     [63, 65, 69, 69]  — minimal voice movement
// A#maj7 [62, 65, 69, 69]
// D#maj7 [62, 63, 67, 70]
```

## The key idea

Jazz voicing is constraint satisfaction. Each voicing must contain the
chord's essential tones (3rd, 7th, alterations), stay within a playable
register, and minimize movement from the previous voicing. The engine
solves those constraints the same way the Python original does — output
is bit-for-bit identical, including the seeded comping/walking-bass
randomness: both generators seed CPython's `random.Random(42)`, and this
crate reimplements that Mersenne Twister seeding exactly
(`jazz_voicing_engine::rng::PythonRng`).

## Features

- **Chord parsing** — `Cm7`, `G7alt`, `Dm7b5`, `F#maj7`, `Bb7#11`, `Emaj9`,
  `C7b9#5`, … qualities `maj7 min7 7 dim7 m7b5 7alt sus4 aug7 min maj dim
  aug`, extensions 9/11/13, alterations `#5 b5 #9 b9 #11 b13`
- **Voicing styles** — drop-2, rootless, quartal, shell, guide tones
- **Voice leading** — minimizes semitone movement between consecutive chords
- **Comping patterns** — Bill Evans, Wynton Kelly, Herbie Hancock, Red
  Garland, Freddie Green, Tommy Flanagan
- **Walking bass** — root / chord-tone / fifth / approach-note lines
  (Ray Brown, Paul Chambers, Ron Carter densities)
- **MIDI export** — note events plus dependency-free SMF (`.mid`) writing

## API

```rust
use jazz_voicing_engine::*;

// ChordSymbol
let c = ChordSymbol::parse("Bb7#11").unwrap();
assert_eq!(c.root, 10);
assert_eq!(c.quality, Quality::Dominant7);
assert_eq!(c.pitches(), vec![2, 4, 5, 8, 10]);

// VoicingGenerator: Drop2 | Rootless | Quartal | Shell | GuideTones
let gen = VoicingGenerator::new(VoicingStyle::Drop2);
let v = gen.generate_voicing("Cmaj7").unwrap();   // [55, 60, 64, 71]
let seq_chords: Vec<_> = ["Cm7", "F7", "Bbmaj7", "Ebmaj7"]
    .iter().map(|s| ChordSymbol::parse(s).unwrap()).collect();
let seq = gen.voice_lead(&seq_chords);

// CompingGenerator: BillEvans | WyntonKelly | HerbieHancock |
//                   RedGarland | FreddieGreen | TommyFlanagan
let comp = CompingGenerator::new(CompingStyle::BillEvans);
let events = comp.comp(&seq_chords, 4, (4, 4));

// WalkingBassGenerator
let bass = WalkingBassGenerator::default().walk(&seq_chords, 4, 120);
// Vec<(pitch, start_seconds)>, quarter-note walking

// MIDI
let bytes = midi_file_bytes(&events[0].to_midi_events(120, 0), 120);
```

See `examples/autumn_leaves.rs` for a full arrangement (rootless
voicings + Evans comping + walking bass merged into one `.mid` file):

```bash
cargo run --example autumn_leaves
```

## Parity notes

Ported faithfully, quirks included (all covered by tests in
`tests/parity.rs`, transcribed from the Python test suite plus exact
pitch vectors derived from the Python source):

- Bare `m` means minor 7 (`Cm` → `min7`); use `Cmin` for a minor triad.
- `Am9` → dominant `7` + 9; bare `C9` → `maj7` + 9.
- Guide tones return the shell voicing, style label included.
- Comping style aliases from the Python README (`kelly`, `evans`,
  `hancock`, `garland`) are accepted here; Python raises for them.
- The Python README's quick-start pitches and its `generate_voicing`
  call never matched the shipped code; the pitches above are the real
  ones, and `generate_voicing` is implemented here.
- One deliberate speedup with identical output: nearest-pitch lookup
  steps over pitch-class candidates arithmetically instead of scanning
  every pitch in the register (voice-leading 32 chords: 29 µs → 8 µs
  on the Thor proving ground).

## Measured performance

`cargo run --release --example bench`, 2026-12-26. Thor = Jetson AGX
Thor (aarch64), ProArt = ASUS ProArt WSL2 (x86_64), `CARGO_BUILD_JOBS=2`.

| workload | Thor | ProArt |
|---|---|---|
| parse 12 chord symbols | 0.9 µs | 0.3 µs |
| voice-lead 32 chords (rootless) | 8.1 µs | 9.3 µs |
| voice-lead 32 chords (shell) | 5.6 µs | 6.5 µs |
| comp 32 chords / 32 bars (Evans) | 27.7 µs | 26.4 µs |
| walk 32 chords / 32 bars | 10.1 µs | 7.7 µs |
| `pitches()` × 12 chords | 0.5 µs | 0.3 µs |

That is roughly a quarter-microsecond per voice-led chord — a full
32-bar arrangement (comping + bass) generates in well under 50 µs,
fast enough to re-voice on every keystroke or inside a real-time
MIDI pipeline, with no interpreter and no GIL. Pairs naturally with
the `swmidi` / tensor-midi crates.

## Limitations

Rule-based generation: voicings, comping patterns, and walking bass lines
follow the encoded rules and the chord qualities/patterns implemented here —
this is not a performer and makes no claim to musical judgement. Output is
note data (MIDI), not audio synthesis. Parity is tested against the Python
original for the behaviours covered by the test suite; repertoire outside
those qualities and patterns is out of scope until implemented and tested.

## References

- Levine, M. (1995). *The Jazz Piano Book.* Sher Music. (Rootless voicings,
  guide tones, drop-2.)
- Rawlins, R. & Bahha, N. E. (2005). *Jazzology.* Hal Leonard. (Chord-symbol
  conventions the parser follows.)
- Matsumoto, M. & Nishimura, T. (1998). Mersenne Twister. *ACM Trans.
  Modeling and Computer Simulation* 8(1), 3–30. (The RNG reimplemented for
  CPython-seed parity.)
- The MIDI Manufacturers Association (1996). *Standard MIDI Files 1.0.*
  (The .mid format written directly.)

## Related

- [jazz-voicing-engine](https://github.com/SuperInstance/jazz-voicing-engine) — the Python original
- [counterpoint-engine](https://github.com/SuperInstance/counterpoint-engine) — species counterpoint as constraint satisfaction
- [holonomy-harmony](https://github.com/SuperInstance/holonomy-harmony) — chord progression analysis via holonomy
- [flux-tensor-midi](https://github.com/SuperInstance/flux-tensor-midi) — 4D tensor representation of MIDI events

## License

MIT
