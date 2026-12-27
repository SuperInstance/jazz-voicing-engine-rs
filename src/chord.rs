//! Chord symbols: parsing and pitch-class arithmetic.
//!
//! Faithful port of `jazz_voicing_engine/voicings.py` from
//! <https://github.com/SuperInstance/jazz-voicing-engine>, including its
//! parsing quirks (documented on [`ChordSymbol::parse`]) so outputs match
//! the Python original exactly.

use std::fmt;

pub const NOTE_NAMES_SHARP: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
pub const NOTE_NAMES_FLAT: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];

fn note_to_pc(name: &str) -> Option<u8> {
    for i in 0..12 {
        if NOTE_NAMES_SHARP[i] == name || NOTE_NAMES_FLAT[i] == name {
            return Some(i as u8);
        }
    }
    None
}

/// Chord quality. `as_str()` returns the Python original's quality string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Quality {
    Maj7,
    Min7,
    Dominant7,
    Dim7,
    M7b5,
    Alt7,
    Sus4,
    Aug7,
    Min,
    Maj,
    Dim,
    Aug,
}

impl Quality {
    pub fn as_str(&self) -> &'static str {
        match self {
            Quality::Maj7 => "maj7",
            Quality::Min7 => "min7",
            Quality::Dominant7 => "7",
            Quality::Dim7 => "dim7",
            Quality::M7b5 => "m7b5",
            Quality::Alt7 => "7alt",
            Quality::Sus4 => "sus4",
            Quality::Aug7 => "aug7",
            Quality::Min => "min",
            Quality::Maj => "maj",
            Quality::Dim => "dim",
            Quality::Aug => "aug",
        }
    }

    /// Pitch-class intervals from the root (the Python `QUALITY_INTERVALS`).
    pub fn intervals(&self) -> &'static [u8] {
        match self {
            Quality::Maj7 => &[0, 4, 7, 11],
            Quality::Min7 => &[0, 3, 7, 10],
            Quality::Dominant7 => &[0, 4, 7, 10],
            Quality::Dim7 => &[0, 3, 6, 9],
            Quality::M7b5 => &[0, 3, 6, 10],
            Quality::Alt7 => &[0, 4, 8, 10],
            Quality::Sus4 => &[0, 5, 7, 10],
            Quality::Aug7 => &[0, 4, 8, 10],
            Quality::Min => &[0, 3, 7],
            Quality::Maj => &[0, 4, 7],
            Quality::Dim => &[0, 3, 6],
            Quality::Aug => &[0, 4, 8],
        }
    }
}

impl fmt::Display for Quality {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Extension degree (9, 11, 13) → interval from root.
pub fn extension_interval(ext: u8) -> Option<u8> {
    match ext {
        9 => Some(2),
        11 => Some(5),
        13 => Some(9),
        _ => None,
    }
}

/// Alteration (`"#5"`, `"b9"`, …) → interval from root.
pub fn alteration_interval(alt: &str) -> Option<u8> {
    match alt {
        "#5" => Some(8),
        "b5" => Some(6),
        "#9" => Some(3),
        "b9" => Some(1),
        "#11" => Some(6),
        "b13" => Some(8),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    UnknownRoot(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Empty => write!(f, "empty chord symbol"),
            ParseError::UnknownRoot(r) => write!(f, "unknown root note: {r}"),
        }
    }
}
impl std::error::Error for ParseError {}

/// A parsed chord symbol, e.g. `Cm7`, `G7alt`, `Bb7#11`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ChordSymbol {
    /// Root pitch class, 0–11 (C = 0).
    pub root: u8,
    pub quality: Quality,
    /// Extension degrees, e.g. `[9]`.
    pub extensions: Vec<u8>,
    /// Alterations, e.g. `["#11"]` (strings, as in the Python original).
    pub alterations: Vec<String>,
}

impl ChordSymbol {
    /// Parse a jazz chord symbol.
    ///
    /// Supported: `Cm7`, `G7alt`, `Dm7b5`, `F#maj7`, `Bb7#11`, `Emaj9`,
    /// `C7b9#5`, `Am9`, `Bb7b9`, `D7#9`, plus qualities `maj7`, `min7`,
    /// `7`, `dim7`, `m7b5`, `7alt`, `sus4`, `aug7`, `min`, `maj`, `dim`,
    /// `aug`, extensions 9/11/13 and alterations `#5 b5 #9 b9 #11 b13`.
    ///
    /// Faithful quirks inherited from the Python original (kept for parity):
    /// a bare `m` means *minor 7* (`Cm` → `min7`, not a minor triad),
    /// `Am9` resolves to a dominant `7` with a 9 extension, and a bare
    /// extension on a major root implies `maj7` (`C9` → `maj7` + 9).
    /// Use `Cmin` for a minor triad.
    pub fn parse(symbol: &str) -> Result<Self, ParseError> {
        let s = symbol.trim();
        let mut chars = s.chars();
        let first = chars.next().ok_or(ParseError::Empty)?;
        let mut root_str = first.to_string();
        let mut rest: &str = &s[first.len_utf8()..];
        if rest.starts_with('#') || rest.starts_with('b') {
            root_str.push(rest.as_bytes()[0] as char);
            rest = &rest[1..];
        }
        let root =
            note_to_pc(&root_str).ok_or_else(|| ParseError::UnknownRoot(root_str.clone()))?;

        let mut quality = Quality::Maj;
        let mut extensions: Vec<u8> = Vec::new();
        let mut remaining = rest;

        // Compound qualities first, in the Python original's order.
        const QUALITIES: &[(&str, Quality)] = &[
            ("m7b5", Quality::M7b5),
            ("7alt", Quality::Alt7),
            ("maj7", Quality::Maj7),
            ("min7", Quality::Min7),
            ("dim7", Quality::Dim7),
            ("sus4", Quality::Sus4),
            ("aug7", Quality::Aug7),
            ("min", Quality::Min),
            ("maj", Quality::Maj),
            ("dim", Quality::Dim),
            ("aug", Quality::Aug),
            ("7", Quality::Dominant7),
        ];
        let mut matched = false;
        for (name, q) in QUALITIES {
            if let Some(stripped) = remaining.strip_prefix(name) {
                quality = *q;
                remaining = stripped;
                matched = true;
                break;
            }
        }
        if !matched && remaining.starts_with('m') && !remaining.starts_with("maj") {
            // "m" shorthand. The Python original sets min7 here even for a
            // bare minor triad; kept for parity (see doc comment).
            quality = Quality::Min7;
            remaining = &remaining[1..];
        }

        // Leading number: 7 upgrades a triad, 9/11/13 add an extension.
        let digit_len = remaining.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digit_len > 0 {
            if let Ok(num) = remaining[..digit_len].parse::<u32>() {
                let after = &remaining[digit_len..];
                match num {
                    7 => {
                        quality = match quality {
                            Quality::Maj => Quality::Maj7,
                            Quality::Min => Quality::Min7,
                            Quality::Dim => Quality::Dim7,
                            Quality::Aug => Quality::Aug7,
                            q => q,
                        };
                        remaining = after;
                    }
                    9 | 11 | 13 => {
                        extensions.push(num as u8);
                        quality = match quality {
                            Quality::Maj => Quality::Maj7,
                            Quality::Min => Quality::Min7,
                            Quality::Dominant7
                            | Quality::Dim7
                            | Quality::M7b5
                            | Quality::Alt7
                            | Quality::Sus4
                            | Quality::Aug7 => quality,
                            _ => Quality::Dominant7,
                        };
                        remaining = after;
                    }
                    _ => {}
                }
            }
        }

        // Alterations anywhere in what is left: #5, b5, #9, b9, #11, b13.
        let mut alterations: Vec<String> = Vec::new();
        let bytes = remaining.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'#' || bytes[i] == b'b' {
                let start = i;
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i > start + 1 {
                    alterations.push(remaining[start..i].to_string());
                }
            } else {
                i += 1;
            }
        }

        Ok(ChordSymbol {
            root,
            quality,
            extensions,
            alterations,
        })
    }

    /// All pitch classes (0–11) in this chord, sorted ascending.
    pub fn pitches(&self) -> Vec<u8> {
        let mut base: Vec<u8> = self.quality.intervals().to_vec();
        for ext in &self.extensions {
            if let Some(pc) = extension_interval(*ext) {
                if !base.contains(&pc) {
                    base.push(pc);
                }
            }
        }
        for alt in &self.alterations {
            if let Some(alt_pc) = alteration_interval(alt) {
                if !base.contains(&alt_pc) {
                    // Replace the natural degree if present.
                    let natural = match alt.as_str() {
                        "#5" | "b5" => Some(7),
                        "#9" | "b9" => Some(2),
                        "#11" => Some(5),
                        "b13" => Some(9),
                        _ => None,
                    };
                    if let Some(n) = natural {
                        if n != 0 {
                            base.retain(|&iv| iv != n);
                        }
                    }
                    base.push(alt_pc);
                }
            }
        }
        let mut pcs: Vec<u8> = base.iter().map(|iv| (self.root + iv) % 12).collect();
        pcs.sort_unstable();
        pcs.dedup();
        pcs
    }

    /// Pitch class of the 3rd, if the quality has one (sus4 does not).
    pub fn third(&self) -> Option<u8> {
        self.quality
            .intervals()
            .iter()
            .find(|iv| **iv == 3 || **iv == 4)
            .map(|iv| (self.root + iv) % 12)
    }

    /// Pitch class of the 7th, if the quality has one.
    pub fn seventh(&self) -> Option<u8> {
        self.quality
            .intervals()
            .iter()
            .find(|iv| **iv == 10 || **iv == 11)
            .map(|iv| (self.root + iv) % 12)
    }

    /// Pitch class of the 5th (perfect, diminished, or augmented).
    pub fn fifth(&self) -> Option<u8> {
        self.quality
            .intervals()
            .iter()
            .find(|iv| matches!(iv, 6 | 7 | 8))
            .map(|iv| (self.root + iv) % 12)
    }
}

impl fmt::Display for ChordSymbol {
    /// Sharp root name + quality string, as in the Python `__str__`
    /// (extensions/alterations are not shown).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{}",
            NOTE_NAMES_SHARP[self.root as usize], self.quality
        )
    }
}
