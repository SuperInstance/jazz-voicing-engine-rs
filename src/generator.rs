//! Voicing generator with multiple styles and voice-leading optimisation.
//! Faithful port of `jazz_voicing_engine/generator.py`.

use crate::chord::{extension_interval, ChordSymbol, ParseError};
use crate::voicing::{Voicing, VoicingStyle};

fn pc(pitch: i32) -> i32 {
    pitch.rem_euclid(12)
}

/// Pitch of `pc` within `[lo, hi]` closest to `prefer` (ties keep the
/// lower pitch, as the Python scan does).
fn closest_in_range(pc_: i32, lo: i32, hi: i32, prefer: i32) -> i32 {
    // The Python original scans every pitch in [lo, hi] comparing
    // `p % 12 == pc`, so a pc outside 0..12 never matches in range and
    // falls through to the octave fallback (walking bass scale degrees
    // can exceed 11). Stepping only over pitches with the target pitch
    // class gives identical results, ties included, in O(range/12).
    let mut best: Option<i32> = None;
    if (0..12).contains(&pc_) {
        let mut p = lo + (pc_ - lo.rem_euclid(12)).rem_euclid(12);
        while p <= hi {
            if best.map_or(true, |b| (p - prefer).abs() < (b - prefer).abs()) {
                best = Some(p);
            }
            p += 12;
        }
    }
    match best {
        Some(b) => b,
        None => {
            let mut best: Option<i32> = None;
            for o in (lo.div_euclid(12) - 1)..=(hi.div_euclid(12) + 1) {
                let cand = pc_ + 12 * o;
                if best.map_or(true, |b| (cand - prefer).abs() < (b - prefer).abs()) {
                    best = Some(cand);
                }
            }
            best.unwrap()
        }
    }
}

/// Generate jazz piano voicings with smooth voice leading.
#[derive(Clone, Debug)]
pub struct VoicingGenerator {
    pub style: VoicingStyle,
    /// (low, high) MIDI register, inclusive. Default `(48, 84)`.
    pub register: (i32, i32),
}

impl Default for VoicingGenerator {
    fn default() -> Self {
        VoicingGenerator {
            style: VoicingStyle::Drop2,
            register: (48, 84),
        }
    }
}

impl VoicingGenerator {
    pub fn new(style: VoicingStyle) -> Self {
        VoicingGenerator {
            style,
            register: (48, 84),
        }
    }

    pub fn with_register(style: VoicingStyle, register: (i32, i32)) -> Self {
        VoicingGenerator { style, register }
    }

    /// Convenience matching the Python README's documented (but never
    /// implemented) `generate_voicing("Cmaj7")` call.
    pub fn generate_voicing(&self, symbol: &str) -> Result<Voicing, ParseError> {
        Ok(self.voice(&ChordSymbol::parse(symbol)?, None))
    }

    fn method(&self, chord: &ChordSymbol) -> Voicing {
        match self.style {
            VoicingStyle::Drop2 => self.drop_2(chord),
            VoicingStyle::Rootless => self.rootless(chord, None),
            VoicingStyle::Quartal => self.quartal(chord),
            VoicingStyle::Shell => self.shell(chord),
            VoicingStyle::GuideTones => self.guide_tones(chord),
        }
    }

    /// Generate one voicing, voice-led from `prev_voicing` if given.
    pub fn voice(&self, chord: &ChordSymbol, prev_voicing: Option<&Voicing>) -> Voicing {
        let v = self.method(chord);
        match prev_voicing {
            Some(prev) => self.voice_lead_single(chord, prev, &v),
            None => v,
        }
    }

    /// Generate a voice-led sequence through a progression.
    pub fn voice_lead(&self, chords: &[ChordSymbol]) -> Vec<Voicing> {
        if chords.is_empty() {
            return Vec::new();
        }
        let mut voicings = vec![self.method(&chords[0])];
        for chord in &chords[1..] {
            let candidate = self.method(chord);
            let v = self.voice_lead_single(chord, voicings.last().unwrap(), &candidate);
            voicings.push(v);
        }
        voicings
    }

    fn center(&self) -> i32 {
        (self.register.0 + self.register.1) / 2
    }

    fn root_pitch_near_center(&self, chord: &ChordSymbol) -> i32 {
        let center = self.center();
        let base_octave = center.div_euclid(12);
        let mut root_pitch = chord.root as i32 + base_octave * 12;
        while root_pitch > center {
            root_pitch -= 12;
        }
        while root_pitch < center - 6 {
            root_pitch += 12;
        }
        root_pitch
    }

    /// Drop-2 voicing: close position, then drop the 2nd-from-top note
    /// an octave.
    pub fn drop_2(&self, chord: &ChordSymbol) -> Voicing {
        let pcs = chord.pitches();
        let root_pitch = self.root_pitch_near_center(chord);
        let mut notes: Vec<i32> = Vec::new();
        for pc_ in &pcs {
            if notes.is_empty() {
                notes.push(root_pitch);
            } else {
                let mut candidate = *notes.last().unwrap();
                while pc(candidate) != *pc_ as i32 {
                    candidate += 1;
                }
                notes.push(candidate);
            }
        }
        if notes.len() >= 2 {
            let n = notes.len();
            notes[n - 2] -= 12;
        }
        let mut notes = self.clamp_to_register(notes);
        notes.sort_unstable();
        Voicing::new(notes, chord.clone(), VoicingStyle::Drop2)
    }

    /// Rootless voicing (omit root, play 3rd/7th plus extensions); the
    /// bass note defaults to the root below the register.
    pub fn rootless(&self, chord: &ChordSymbol, bass_note: Option<i32>) -> Voicing {
        let intervals = chord.quality.intervals();
        let mut color_intervals: Vec<i32> = intervals
            .iter()
            .filter(|iv| **iv != 0)
            .map(|iv| *iv as i32)
            .collect();
        for ext in &chord.extensions {
            if let Some(pc_) = extension_interval(*ext) {
                color_intervals.push(pc_ as i32);
            }
        }
        if color_intervals.len() < 3 {
            color_intervals.push(2); // 9th
        }
        if color_intervals.len() < 4 {
            color_intervals.push(9); // 13th / 6th
        }
        color_intervals.sort_unstable();

        let root_pitch = self.root_pitch_near_center(chord);
        let mut notes: Vec<i32> = Vec::new();
        for iv in &color_intervals {
            let pc_ = (chord.root as i32 + iv).rem_euclid(12);
            if notes.is_empty() {
                notes.push(closest_in_range(
                    pc_,
                    self.register.0,
                    self.register.1,
                    root_pitch,
                ));
            } else {
                let mut candidate = *notes.last().unwrap();
                while pc(candidate) != pc_ {
                    candidate += 1;
                }
                if candidate > self.register.1 {
                    candidate -= 12;
                }
                notes.push(candidate);
            }
        }
        let mut notes = self.clamp_to_register(notes);
        notes.sort_unstable();
        let bn = bass_note
            .unwrap_or_else(|| chord.root as i32 + 12 * (self.register.0.div_euclid(12) - 1));
        let mut v = Voicing::new(notes, chord.clone(), VoicingStyle::Rootless);
        v.bass_note = Some(bn);
        v
    }

    /// Stacked fourths (McCoy Tyner style).
    pub fn quartal(&self, chord: &ChordSymbol) -> Voicing {
        let pcs = chord.pitches();
        let root_pitch = self.root_pitch_near_center(chord);
        let mut notes: Vec<i32> = vec![root_pitch];
        for _ in 0..pcs.len().saturating_sub(1) {
            notes.push(notes.last().unwrap() + 5); // perfect 4th
        }
        for _ in &chord.extensions {
            notes.push(notes.last().unwrap() + 5);
        }
        let mut notes = self.clamp_to_register(notes);
        notes.sort_unstable();
        Voicing::new(notes, chord.clone(), VoicingStyle::Quartal)
    }

    /// Shell voicing: 3rd and 7th only (5th if there is no 7th).
    pub fn shell(&self, chord: &ChordSymbol) -> Voicing {
        let third = chord.third();
        let seventh = chord.seventh();
        let center = self.center();
        let mut notes: Vec<i32> = Vec::new();
        if let Some(t) = third {
            notes.push(closest_in_range(
                t as i32,
                self.register.0,
                self.register.1,
                center,
            ));
        }
        if let Some(s) = seventh {
            let target = if third.is_some() { center + 3 } else { center };
            notes.push(closest_in_range(
                s as i32,
                self.register.0,
                self.register.1,
                target,
            ));
        }
        if seventh.is_none() {
            if let Some(f) = chord.fifth() {
                notes.push(closest_in_range(
                    f as i32,
                    self.register.0,
                    self.register.1,
                    center + 3,
                ));
            }
        }
        let mut notes = self.clamp_to_register(notes);
        notes.sort_unstable();
        Voicing::new(notes, chord.clone(), VoicingStyle::Shell)
    }

    /// Guide tones: 3rd and 7th. (The Python original returns the shell
    /// voicing including its `"shell"` style label; kept for parity.)
    pub fn guide_tones(&self, chord: &ChordSymbol) -> Voicing {
        self.shell(chord)
    }

    /// Adjust `candidate` to minimise movement from `prev`: each previous
    /// note moves to the nearest pitch of the new chord, missing chord
    /// tones are added near the centre, then the result is trimmed to the
    /// candidate's size keeping notes closest to the centre.
    fn voice_lead_single(
        &self,
        chord: &ChordSymbol,
        prev: &Voicing,
        candidate: &Voicing,
    ) -> Voicing {
        // Python iterates a set of pitch classes; for small ints CPython's
        // set order is ascending in practice, and ties keep the first
        // (lowest) pitch class. Sorted order reproduces that.
        let target_pcs = chord.pitches();
        let mut new_notes: Vec<i32> = Vec::new();
        for prev_n in &prev.pitches {
            let mut best: Option<i32> = None;
            let mut best_dist = i32::MAX;
            for pc_ in &target_pcs {
                let p = closest_in_range(*pc_ as i32, self.register.0, self.register.1, *prev_n);
                let dist = (p - prev_n).abs();
                if dist < best_dist {
                    best_dist = dist;
                    best = Some(p);
                }
            }
            if let Some(b) = best {
                new_notes.push(b);
            }
        }

        let existing_pcs: Vec<i32> = new_notes.iter().map(|n| pc(*n)).collect();
        for pc_ in &target_pcs {
            if !existing_pcs.contains(&(*pc_ as i32)) {
                new_notes.push(closest_in_range(
                    *pc_ as i32,
                    self.register.0,
                    self.register.1,
                    self.center(),
                ));
            }
        }

        let target_size = candidate.pitches.len();
        if new_notes.len() > target_size {
            new_notes.sort_unstable();
            let center = self.center();
            // Stable sort, as Python's list.sort is stable.
            new_notes.sort_by_key(|n| (n - center).abs());
            new_notes.truncate(target_size);
        }

        new_notes.sort_unstable();
        let notes = self.clamp_to_register(new_notes);
        let mut v = Voicing::new(notes, chord.clone(), candidate.style);
        v.bass_note = candidate.bass_note;
        v
    }

    fn clamp_to_register(&self, notes: Vec<i32>) -> Vec<i32> {
        notes
            .into_iter()
            .map(|mut n| {
                while n < self.register.0 {
                    n += 12;
                }
                while n > self.register.1 {
                    n -= 12;
                }
                n
            })
            .collect()
    }
}

/// Total semitone movement between two voicings, paired in order.
/// (The Python original's `_semitone_distance`, made public.)
pub fn semitone_distance(a: &[i32], b: &[i32]) -> Option<i32> {
    if a.len() != b.len() {
        return None;
    }
    Some(a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum())
}
