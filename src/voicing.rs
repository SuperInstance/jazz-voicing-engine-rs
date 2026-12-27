//! Voicings and MIDI event generation / Standard MIDI File export.
//!
//! The Python original exports MIDI through the optional `mido` package;
//! this port writes SMF bytes directly, so the crate has zero dependencies.

use crate::chord::ChordSymbol;
use std::io;

/// Voicing style labels, matching the Python original's style strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VoicingStyle {
    Drop2,
    Rootless,
    Quartal,
    Shell,
    GuideTones,
}

impl VoicingStyle {
    pub fn as_str(&self) -> &'static str {
        match self {
            VoicingStyle::Drop2 => "drop2",
            VoicingStyle::Rootless => "rootless",
            VoicingStyle::Quartal => "quartal",
            VoicingStyle::Shell => "shell",
            VoicingStyle::GuideTones => "guide_tones",
        }
    }

    /// Parse a style name. Accepts the Python names plus the `"guide"`
    /// alias its README documents. Unknown names fall back to drop-2,
    /// exactly as the Python generator's dispatch does.
    pub fn from_name(name: &str) -> Self {
        match name {
            "rootless" => VoicingStyle::Rootless,
            "quartal" => VoicingStyle::Quartal,
            "shell" => VoicingStyle::Shell,
            "guide_tones" | "guide" => VoicingStyle::GuideTones,
            _ => VoicingStyle::Drop2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiEventKind {
    NoteOn,
    NoteOff,
}

/// One MIDI note event (the Python original's event dicts, typed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidiEvent {
    pub kind: MidiEventKind,
    pub note: i32,
    /// Time in seconds.
    pub time: f64,
    pub channel: u8,
    pub velocity: u8,
}

/// A concrete voicing: MIDI pitches for a chord in a given style.
#[derive(Clone, Debug, PartialEq)]
pub struct Voicing {
    /// Actual MIDI pitches (not pitch classes), sorted ascending.
    pub pitches: Vec<i32>,
    pub chord: ChordSymbol,
    pub style: VoicingStyle,
    pub bass_note: Option<i32>,
}

impl Voicing {
    pub fn new(pitches: Vec<i32>, chord: ChordSymbol, style: VoicingStyle) -> Self {
        Voicing {
            pitches,
            chord,
            style,
            bass_note: None,
        }
    }

    /// Note-on/note-off events for every pitch (plus the bass note),
    /// interleaved per note as in the Python original.
    pub fn to_midi_events(
        &self,
        start: f64,
        duration: f64,
        channel: u8,
        velocity: u8,
    ) -> Vec<MidiEvent> {
        let mut notes = self.pitches.clone();
        if let Some(bass) = self.bass_note {
            notes.push(bass);
        }
        let mut events = Vec::with_capacity(notes.len() * 2);
        for note in notes {
            events.push(MidiEvent {
                kind: MidiEventKind::NoteOn,
                note,
                time: start,
                channel,
                velocity,
            });
            events.push(MidiEvent {
                kind: MidiEventKind::NoteOff,
                note,
                time: start + duration,
                channel,
                velocity: 0,
            });
        }
        events
    }

    /// Export this single voicing to a Standard MIDI File (format 0,
    /// 480 ticks per beat). Returns the path written, as the Python
    /// `to_midi_file` does.
    pub fn to_midi_file(
        &self,
        start: f64,
        duration: f64,
        channel: u8,
        velocity: u8,
        filename: &str,
        bpm: u32,
    ) -> io::Result<String> {
        let events = self.to_midi_events(start, duration, channel, velocity);
        std::fs::write(filename, midi_file_bytes(&events, bpm))?;
        Ok(filename.to_string())
    }
}

/// Serialize note events (times in seconds) to a format-0 Standard MIDI
/// File at `bpm`, 480 ticks per beat. Events are sorted by time with
/// note-ons before note-offs at equal times (the Python export's order).
pub fn midi_file_bytes(events: &[MidiEvent], bpm: u32) -> Vec<u8> {
    const TICKS_PER_BEAT: u32 = 480;
    let tempo_us = 60_000_000u32 / bpm.max(1); // microseconds per beat

    let mut sorted: Vec<MidiEvent> = events.to_vec();
    sorted.sort_by(|a, b| {
        a.time
            .partial_cmp(&b.time)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(match (a.kind, b.kind) {
                (MidiEventKind::NoteOn, MidiEventKind::NoteOff) => std::cmp::Ordering::Less,
                (MidiEventKind::NoteOff, MidiEventKind::NoteOn) => std::cmp::Ordering::Greater,
                _ => std::cmp::Ordering::Equal,
            })
    });

    let mut track: Vec<u8> = Vec::new();
    // set_tempo meta event at delta 0.
    track.extend_from_slice(&[0x00, 0xFF, 0x51, 0x03]);
    track.extend_from_slice(&tempo_us.to_be_bytes()[1..]);

    let secs_to_ticks = |secs: f64| -> i64 {
        // mido.second2tick: ticks = secs * ticks_per_beat * 1e6 / tempo
        (secs * TICKS_PER_BEAT as f64 * 1_000_000.0 / tempo_us as f64) as i64
    };
    let mut abs_time: i64 = 0;
    for ev in &sorted {
        let delta = (secs_to_ticks(ev.time) - abs_time).max(0);
        abs_time += delta;
        write_vlq(&mut track, delta as u32);
        let status = match ev.kind {
            MidiEventKind::NoteOn => 0x90,
            MidiEventKind::NoteOff => 0x80,
        } | (ev.channel & 0x0f);
        track.push(status);
        track.push(ev.note.clamp(0, 127) as u8);
        track.push(ev.velocity & 0x7f);
    }
    // End of track.
    track.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);

    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes()); // format 0
    out.extend_from_slice(&1u16.to_be_bytes()); // one track
    out.extend_from_slice(&(TICKS_PER_BEAT as u16).to_be_bytes());
    out.extend_from_slice(b"MTrk");
    out.extend_from_slice(&(track.len() as u32).to_be_bytes());
    out.extend_from_slice(&track);
    out
}

fn write_vlq(out: &mut Vec<u8>, mut value: u32) {
    let mut buf = [0u8; 5];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            break;
        }
    }
    let end = buf.len() - 1;
    for b in &mut buf[i..end] {
        *b |= 0x80;
    }
    out.extend_from_slice(&buf[i..]);
}
