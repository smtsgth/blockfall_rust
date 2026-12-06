//! Procedural sound synthesis: sound effects and original BGM (design_spec §20, §31).
//! Pure logic producing 16-bit mono WAV bytes.
//!
//! v4: all tonal sounds use the soft, harmonic-rich wavetable voices from
//! `voices.rs` (slow attack, long release, chorus, vibrato). Only soft sine
//! thumps and smoothed noise remain for percussion. No square / triangle waves.

use crate::voices::{self, Voice};

pub const SAMPLE_RATE: u32 = 44100;
const SR: f32 = SAMPLE_RATE as f32;
const TAU: f32 = std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Move,
    Rotate,
    HardDrop,
    Lock,
    Hold,
    Clear1,
    Clear2,
    Clear3,
    Clear4,
    TSpin,
    PerfectClear,
    Attack,
    Garbage,
    LevelUp,
    GameOver,
    Win,
    Count,
    Go,
    MenuMove,
    MenuSelect,
}

impl Sfx {
    pub const ALL: [Sfx; 20] = [
        Sfx::Move,
        Sfx::Rotate,
        Sfx::HardDrop,
        Sfx::Lock,
        Sfx::Hold,
        Sfx::Clear1,
        Sfx::Clear2,
        Sfx::Clear3,
        Sfx::Clear4,
        Sfx::TSpin,
        Sfx::PerfectClear,
        Sfx::Attack,
        Sfx::Garbage,
        Sfx::LevelUp,
        Sfx::GameOver,
        Sfx::Win,
        Sfx::Count,
        Sfx::Go,
        Sfx::MenuMove,
        Sfx::MenuSelect,
    ];
}

// ------------------------------------------------------------ percussion

/// Percussive sources only (thumps and breathy noise).
#[derive(Clone, Copy, Debug)]
pub enum Wave {
    Sine,
    /// Smoothed noise; frequency controls the update rate
    Noise,
}

#[derive(Clone, Copy, Debug)]
pub struct Tone {
    pub wave: Wave,
    pub f0: f32,
    pub f1: f32,
    pub dur: f32,
    pub attack: f32,
    pub vol: f32,
}

impl Tone {
    pub fn new(wave: Wave, freq: f32, dur: f32, vol: f32) -> Tone {
        Tone { wave, f0: freq, f1: freq, dur, attack: 0.008, vol }
    }

    pub fn slide(mut self, to: f32) -> Tone {
        self.f1 = to;
        self
    }

    pub fn attack(mut self, a: f32) -> Tone {
        self.attack = a;
        self
    }
}

pub fn midi_freq(m: i32) -> f32 {
    440.0 * 2f32.powf((m - 69) as f32 / 12.0)
}

fn next_noise(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    (*state as f32 / u32::MAX as f32) * 2.0 - 1.0
}

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn put(buf: &mut [f32], idx: usize, v: f32, wrap: bool) {
    let len = buf.len();
    let i = if wrap { idx % len } else { idx };
    if i < len {
        buf[i] += v;
    }
}

/// Mixes a percussive tone into `buf` at `start` seconds.
pub fn mix(buf: &mut [f32], start: f32, t: Tone, wrap: bool, noise: &mut u32) {
    let n = (t.dur * SR) as usize;
    let s0 = (start * SR) as usize;
    let mut phase = 0.0f32;
    let mut held = 0.0f32;
    let mut lp = 0.0f32;
    for i in 0..n {
        let tt = i as f32 / SR;
        let env = if tt < t.attack { smoothstep(tt / t.attack) } else { (1.0 - (tt - t.attack) / (t.dur - t.attack).max(1e-4)).max(0.0).powi(2) };
        let f = t.f0 + (t.f1 - t.f0) * (i as f32 / n as f32);
        let prev = phase;
        phase = (phase + f / SR).fract();
        let v = match t.wave {
            Wave::Sine => (phase * TAU).sin(),
            Wave::Noise => {
                if phase < prev {
                    held = next_noise(noise);
                }
                lp += 0.25 * (held - lp);
                lp * 1.6
            }
        };
        put(buf, s0 + i, v * env * t.vol, wrap);
    }
}

// ------------------------------------------------------------ instruments

const TABLE_SIZE: usize = 2048;
const BANDS: usize = 11;

/// A voice with band-limited wavetables (one per octave band).
pub struct Instrument {
    pub voice: Voice,
    tables: Vec<Vec<f32>>,
}

impl Instrument {
    pub fn new(voice: Voice) -> Instrument {
        let tables = (0..BANDS)
            .map(|b| {
                // highest fundamental in this band
                let f_top = 20.0 * 2f32.powi(b as i32 + 1);
                let kmax = ((SR * 0.45) / f_top).floor().max(1.0) as usize;
                let mut table = vec![0.0f32; TABLE_SIZE];
                for (k0, &a) in voice.harmonics.iter().enumerate().take(kmax) {
                    if a <= 0.0 {
                        continue;
                    }
                    let k = (k0 + 1) as f32;
                    let ph = k * k * 0.7; // spread phases to avoid a spiky waveform
                    for (i, v) in table.iter_mut().enumerate() {
                        *v += a * (TAU * k * i as f32 / TABLE_SIZE as f32 + ph).sin();
                    }
                }
                let peak = table.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-6);
                table.iter_mut().for_each(|v| *v /= peak);
                table
            })
            .collect();
        Instrument { voice, tables }
    }

    pub fn from_index(i: usize) -> Instrument {
        Self::new(voices::voice(i))
    }

    /// Same timbre with a quicker (but still smooth) envelope, for sound effects.
    pub fn for_effects(i: usize) -> Instrument {
        let mut v = voices::voice(i);
        v.attack = (v.attack * 0.3).clamp(0.012, 0.03);
        v.decay = 0.12;
        v.release = v.release.clamp(0.15, 0.4);
        v.vibrato_depth *= 0.5;
        Self::new(v)
    }

    fn table_for(&self, freq: f32) -> &[f32] {
        let b = (freq / 20.0).max(1.0).log2().floor() as usize;
        &self.tables[b.min(BANDS - 1)]
    }

    fn envelope(&self, t: f32, dur: f32) -> f32 {
        let v = &self.voice;
        let level = |t: f32| {
            if t < v.attack {
                smoothstep(t / v.attack)
            } else if t < v.attack + v.decay {
                1.0 - (1.0 - v.sustain) * (t - v.attack) / v.decay
            } else {
                v.sustain
            }
        };
        if t <= dur {
            level(t)
        } else {
            let r = (1.0 - (t - dur) / v.release).max(0.0);
            level(dur) * r * r
        }
    }

    /// Mix one note (`dur` = held time; the release tail follows).
    #[allow(clippy::too_many_arguments)]
    pub fn note(&self, buf: &mut [f32], start: f32, midi: i32, dur: f32, vol: f32, wrap: bool, noise: &mut u32) {
        let v = &self.voice;
        let freq = midi_freq(midi);
        let table = self.table_for(freq * 1.02);
        let n = ((dur + v.release) * SR) as usize;
        let s0 = (start * SR) as usize;
        let spread = 2f32.powf(v.detune_cents / 1200.0 / 2.0);
        let mut p1 = (next_noise(noise) + 1.0) * 0.5;
        let mut p2 = (next_noise(noise) + 1.0) * 0.5;
        let mut p0 = (next_noise(noise) + 1.0) * 0.5;
        let mut lp = 0.0f32;
        let lookup = |p: f32| {
            let x = p * TABLE_SIZE as f32;
            let i = x as usize % TABLE_SIZE;
            let j = (i + 1) % TABLE_SIZE;
            let fr = x.fract();
            table[i] * (1.0 - fr) + table[j] * fr
        };
        for i in 0..n {
            let t = i as f32 / SR;
            let vib = 1.0 + v.vibrato_depth * (TAU * v.vibrato_rate * t).sin() * (t / 0.3).min(1.0);
            let f = freq * vib;
            p1 = (p1 + f * spread / SR).fract();
            p2 = (p2 + f / spread / SR).fract();
            p0 = (p0 + f / SR).fract();
            // centre + two detuned oscillators: chorus without deep beating nulls
            let mut s = lookup(p0) * 0.4 + (lookup(p1) + lookup(p2)) * 0.3;
            if v.breath > 0.0 {
                lp += 0.12 * (next_noise(noise) - lp);
                s += lp * v.breath * 4.0;
            }
            put(buf, s0 + i, s * self.envelope(t, dur) * vol, wrap);
        }
    }

    pub fn tail(&self) -> f32 {
        self.voice.release
    }
}

/// Warm round bass used under every BGM voice.
fn bass_instrument() -> Instrument {
    Instrument::new(Voice {
        harmonics: (1..=10).map(|k| 1.0 / (k as f32).powf(1.8)).collect(),
        attack: 0.02,
        decay: 0.2,
        sustain: 0.85,
        release: 0.15,
        vibrato_rate: 0.0,
        vibrato_depth: 0.0,
        detune_cents: 4.0,
        breath: 0.0,
    })
}

// ------------------------------------------------------------ wav

pub fn to_wav(samples: &[f32]) -> Vec<u8> {
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let gain = if peak > 0.9 { 0.9 / peak } else { 1.0 };
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s * gain).clamp(-1.0, 1.0);
        out.extend_from_slice(&((v * 32767.0) as i16).to_le_bytes());
    }
    out
}

// ------------------------------------------------------------ sound effects

enum Ev {
    /// (start, midi, held duration, volume)
    Note(f32, i32, f32, f32),
    Perc(f32, Tone),
}

fn arp(notes: &[i32], step: f32, dur: f32, vol: f32) -> Vec<Ev> {
    notes.iter().enumerate().map(|(i, &m)| Ev::Note(i as f32 * step, m, dur, vol)).collect()
}

fn chord(at: f32, notes: &[i32], dur: f32, vol: f32) -> Vec<Ev> {
    notes.iter().map(|&m| Ev::Note(at, m, dur, vol)).collect()
}

fn sfx_events(s: Sfx) -> Vec<Ev> {
    use Wave::*;
    match s {
        Sfx::Move => vec![Ev::Perc(0.0, Tone::new(Sine, 880.0, 0.045, 0.12).attack(0.006))],
        Sfx::Rotate => vec![Ev::Note(0.0, 84, 0.05, 0.16)],
        Sfx::HardDrop => vec![
            Ev::Perc(0.0, Tone::new(Sine, 110.0, 0.24, 0.55).slide(52.0)),
            Ev::Perc(0.0, Tone::new(Noise, 2500.0, 0.12, 0.08).attack(0.01)),
            Ev::Note(0.0, 45, 0.08, 0.2),
        ],
        Sfx::Lock => vec![Ev::Perc(0.0, Tone::new(Sine, 220.0, 0.11, 0.25).slide(170.0))],
        Sfx::Hold => vec![Ev::Note(0.0, 76, 0.06, 0.18), Ev::Note(0.06, 81, 0.08, 0.18)],
        Sfx::Clear1 => arp(&[72, 79], 0.06, 0.16, 0.2),
        Sfx::Clear2 => arp(&[72, 76, 79], 0.055, 0.18, 0.2),
        Sfx::Clear3 => arp(&[72, 76, 79, 84], 0.05, 0.2, 0.2),
        Sfx::Clear4 => {
            let mut e = arp(&[72, 76, 79, 84, 88], 0.05, 0.25, 0.2);
            e.extend(chord(0.0, &[60, 64, 67], 0.5, 0.1));
            e
        }
        Sfx::TSpin => {
            let mut e = vec![Ev::Perc(0.0, Tone::new(Sine, 300.0, 0.25, 0.18).slide(900.0).attack(0.02))];
            e.extend(arp(&[67, 74, 79, 86], 0.05, 0.2, 0.18));
            e
        }
        Sfx::PerfectClear => {
            let mut e = arp(&[72, 76, 79, 84, 79, 84, 88, 91], 0.07, 0.3, 0.16);
            e.extend(chord(0.0, &[48, 55, 60, 64], 0.9, 0.08));
            e
        }
        Sfx::Attack => arp(&[79, 74, 71], 0.04, 0.08, 0.16),
        Sfx::Garbage => vec![Ev::Perc(0.0, Tone::new(Sine, 90.0, 0.3, 0.45).slide(58.0).attack(0.02)), Ev::Note(0.0, 40, 0.18, 0.2)],
        Sfx::LevelUp => arp(&[67, 72, 76, 79, 84], 0.07, 0.25, 0.18),
        Sfx::GameOver => {
            let mut e = arp(&[67, 63, 60, 55], 0.18, 0.35, 0.18);
            e.extend(chord(0.0, &[43, 48], 1.0, 0.1));
            e
        }
        Sfx::Win => {
            let mut e = arp(&[72, 76, 79], 0.1, 0.12, 0.2);
            e.extend(chord(0.32, &[60, 64, 67, 72, 76], 0.8, 0.09));
            e
        }
        Sfx::Count => vec![Ev::Note(0.0, 72, 0.18, 0.24)],
        Sfx::Go => {
            let mut e = chord(0.0, &[72, 79], 0.35, 0.18);
            e.push(Ev::Note(0.0, 84, 0.35, 0.18));
            e
        }
        Sfx::MenuMove => vec![Ev::Note(0.0, 79, 0.03, 0.1)],
        Sfx::MenuSelect => vec![Ev::Note(0.0, 76, 0.06, 0.16), Ev::Note(0.06, 83, 0.1, 0.16)],
    }
}

fn render_sfx_samples(s: Sfx, inst: &Instrument) -> Vec<f32> {
    let events = sfx_events(s);
    let len = events
        .iter()
        .map(|e| match e {
            Ev::Note(at, _, d, _) => at + d + inst.tail(),
            Ev::Perc(at, t) => at + t.dur,
        })
        .fold(0.0f32, f32::max)
        + 0.02;
    let mut buf = vec![0.0f32; (len * SR) as usize];
    let mut noise = 0x1234_5678;
    for e in events {
        match e {
            Ev::Note(at, m, d, v) => inst.note(&mut buf, at, m, d, v, false, &mut noise),
            Ev::Perc(at, t) => mix(&mut buf, at, t, false, &mut noise),
        }
    }
    buf
}

/// Render one sound effect with an effects instrument (see `Instrument::for_effects`).
pub fn sfx_wav(s: Sfx, inst: &Instrument) -> Vec<u8> {
    to_wav(&render_sfx_samples(s, inst))
}

// ------------------------------------------------------------ BGM

/// Parses "C#5" style note names into MIDI numbers; "r" is a rest.
pub fn parse_note(s: &str) -> Option<i32> {
    let b = s.as_bytes();
    let base = match b.first()? {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    let (acc, rest) = match b.get(1) {
        Some(b'#') => (1, &s[2..]),
        Some(b'b') => (-1, &s[2..]),
        _ => (0, &s[1..]),
    };
    let oct: i32 = rest.parse().ok()?;
    Some((oct + 1) * 12 + base + acc)
}

/// "E5:4 r:2 ..." -> [(note, length in steps)]
fn parse_seq(s: &str) -> Vec<(Option<i32>, u32)> {
    s.split_whitespace()
        .filter_map(|tok| {
            let (n, l) = tok.split_once(':')?;
            Some((parse_note(n), l.parse().ok()?))
        })
        .collect()
}

fn chord_notes(name: &str) -> [i32; 4] {
    // root (MIDI, octave 3) + three or four tones
    match name {
        "Am" => [57, 60, 64, 69],
        "F" => [53, 57, 60, 65],
        "C" => [48, 52, 55, 60],
        "G" => [55, 59, 62, 67],
        "E" => [52, 56, 59, 64],
        "Am7" => [57, 60, 64, 67],
        "Fmaj7" => [53, 57, 60, 64],
        "Cmaj7" => [48, 52, 55, 59],
        "G6" => [55, 59, 62, 64],
        _ => [57, 60, 64, 69],
    }
}

const GAME_CHORDS: [&str; 16] = ["Am", "F", "C", "G", "Am", "F", "G", "E", "Am", "F", "C", "G", "Am", "F", "G", "E"];

const GAME_MELODY: &str = "\
E5:4 A5:4 G5:2 E5:2 C5:4 \
D5:2 C5:2 A4:4 C5:2 D5:2 F5:4 \
E5:4 G5:4 C6:4 B5:2 G5:2 \
A5:3 G5:1 F5:2 E5:2 D5:8 \
E5:2 E5:2 A5:2 B5:2 C6:4 B5:2 A5:2 \
A5:4 F5:4 C5:2 F5:2 A5:4 \
B5:4 G5:2 D5:2 B4:2 D5:2 G5:4 \
G#5:4 E5:4 B4:4 r:4 \
E5:4 A5:4 G5:2 E5:2 C5:4 \
D5:2 C5:2 A4:4 C5:2 D5:2 F5:4 \
E5:4 G5:4 C6:4 B5:2 G5:2 \
A5:3 G5:1 F5:2 E5:2 D5:8 \
E5:2 E5:2 A5:2 B5:2 C6:4 B5:2 A5:2 \
A5:4 F5:4 C5:2 F5:2 A5:4 \
D6:4 B5:4 G5:4 D5:4 \
E5:4 G#5:4 B5:4 E6:4";

/// Gameplay BGM: 140 BPM, 16 bars. Lead + pad + eighth-note arpeggio in the
/// chosen voice, warm bass, soft percussion.
pub fn bgm_game_samples(voice_index: usize) -> Vec<f32> {
    let lead = Instrument::from_index(voice_index);
    let bass = bass_instrument();
    let step = 60.0 / 140.0 / 4.0;
    let bars = GAME_CHORDS.len();
    let mut buf = vec![0.0f32; (bars as f32 * 16.0 * step * SR) as usize];
    let mut noise = 0x9E37_79B9;

    let mut pos = 0u32;
    for (n, len) in parse_seq(GAME_MELODY) {
        if let Some(m) = n {
            lead.note(&mut buf, pos as f32 * step, m, len as f32 * step * 0.95, 0.2, true, &mut noise);
        }
        pos += len;
    }
    for (bar, name) in GAME_CHORDS.iter().enumerate() {
        let c = chord_notes(name);
        let b0 = bar as f32 * 16.0 * step;
        // sustained pad
        for &m in &c[1..] {
            lead.note(&mut buf, b0, m, 15.0 * step, 0.04, true, &mut noise);
        }
        // bass: root / octave on eighths
        for i in 0..8 {
            let m = c[0] - 12 + if i % 2 == 1 { 12 } else { 0 };
            bass.note(&mut buf, b0 + i as f32 * 2.0 * step, m, step * 1.6, 0.3, true, &mut noise);
        }
        // gentle arpeggio on eighths
        for i in 0..8 {
            let m = c[1 + i % 3] + 12;
            lead.note(&mut buf, b0 + i as f32 * 2.0 * step, m, step * 1.5, 0.05, true, &mut noise);
        }
        // soft percussion
        for i in 0..16 {
            let t = b0 + i as f32 * step;
            if i == 0 || i == 8 || (bar % 2 == 1 && i == 10) {
                mix(&mut buf, t, Tone::new(Wave::Sine, 120.0, 0.2, 0.4).slide(50.0).attack(0.01), true, &mut noise);
            }
            if i == 4 || i == 12 {
                mix(&mut buf, t, Tone::new(Wave::Noise, 6000.0, 0.16, 0.1).attack(0.012), true, &mut noise);
            }
            if i % 4 == 2 {
                mix(&mut buf, t, Tone::new(Wave::Noise, 9000.0, 0.06, 0.025).attack(0.006), true, &mut noise);
            }
        }
    }
    buf
}

/// Menu BGM: 96 BPM, 8 bars, pad chords + slow arpeggio in the chosen voice.
pub fn bgm_menu_samples(voice_index: usize) -> Vec<f32> {
    let inst = Instrument::from_index(voice_index);
    let step = 60.0 / 96.0 / 4.0;
    let chords = ["Am7", "Fmaj7", "Cmaj7", "G6", "Am7", "Fmaj7", "Cmaj7", "E"];
    let mut buf = vec![0.0f32; (chords.len() as f32 * 16.0 * step * SR) as usize];
    let mut noise = 0x2545_F491;
    let pattern = [0usize, 1, 2, 3, 2, 1, 2, 3];
    for (bar, name) in chords.iter().enumerate() {
        let c = chord_notes(name);
        let b0 = bar as f32 * 16.0 * step;
        mix(&mut buf, b0, Tone::new(Wave::Sine, midi_freq(c[0] - 12), 16.0 * step, 0.28).attack(0.08), true, &mut noise);
        for &m in &c[1..] {
            inst.note(&mut buf, b0, m, 15.0 * step, 0.05, true, &mut noise);
        }
        for (i, &p) in pattern.iter().enumerate() {
            inst.note(&mut buf, b0 + i as f32 * 2.0 * step, c[p] + 12, step * 1.8, 0.09, true, &mut noise);
        }
    }
    buf
}

pub fn bgm_game_wav(voice: usize) -> Vec<u8> {
    to_wav(&bgm_game_samples(voice))
}

pub fn bgm_menu_wav(voice: usize) -> Vec<u8> {
    to_wav(&bgm_menu_samples(voice))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voices::VOICE_COUNT;

    // T22
    #[test]
    fn wav_header_is_valid() {
        let w = sfx_wav(Sfx::Clear4, &Instrument::for_effects(0));
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        let data_len = u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize;
        assert_eq!(w.len(), 44 + data_len);
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize, w.len() - 8);
    }

    // T32: every voice renders every effect, audibly, with a soft onset
    #[test]
    fn all_voices_render_soft_nonsilent_effects() {
        for v in 0..VOICE_COUNT {
            let inst = Instrument::for_effects(v);
            for s in Sfx::ALL {
                let buf = render_sfx_samples(s, &inst);
                let peak = buf.iter().fold(0.0f32, |m, x| m.max(x.abs()));
                assert!(peak > 0.01, "voice {v} {s:?} is silent");
                assert!(buf.iter().all(|x| x.is_finite()));
                let onset = buf[..(SR * 0.001) as usize].iter().fold(0.0f32, |m, x| m.max(x.abs()));
                assert!(onset < peak * 0.35, "voice {v} {s:?} has a hard onset ({onset} vs {peak})");
            }
        }
    }

    #[test]
    fn instrument_notes_sustain_then_release() {
        let inst = Instrument::from_index(0);
        let mut buf = vec![0.0f32; (SR * 2.0) as usize];
        let mut noise = 1;
        inst.note(&mut buf, 0.0, 69, 1.0, 1.0, false, &mut noise);
        let rms = |a: f32, b: f32| {
            let s = &buf[(a * SR) as usize..(b * SR) as usize];
            (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
        };
        // the envelope holds at sustain level through the held part (not a fast-decaying hit)
        let sus = inst.voice.sustain;
        for t in [0.5, 0.8, 0.99] {
            assert!((inst.envelope(t, 1.0) - sus).abs() < 1e-4, "t={t}");
        }
        // and the sound is clearly audible late in the note
        assert!(rms(0.5, 1.0) > rms(0.1, 0.5) * 0.6);
        // silent after the release
        assert!(rms(1.0 + inst.tail() + 0.05, 1.9) < 1e-4);
    }

    #[test]
    fn note_parsing() {
        assert_eq!(parse_note("A4"), Some(69));
        assert_eq!(parse_note("C#5"), Some(73));
        assert_eq!(parse_note("r"), None);
        assert!((midi_freq(69) - 440.0).abs() < 1e-3);
    }

    #[test]
    fn melody_fits_chords() {
        let total: u32 = parse_seq(GAME_MELODY).iter().map(|x| x.1).sum();
        assert_eq!(total, 16 * GAME_CHORDS.len() as u32);
    }

    #[test]
    fn bgm_length_and_finite() {
        for v in [0, 17, 49] {
            let s = bgm_game_samples(v);
            let secs = s.len() as f32 / SR;
            assert!((secs - 16.0 * 4.0 * 60.0 / 140.0).abs() < 0.01);
            assert!(s.iter().all(|x| x.is_finite()));
            assert!(s.iter().any(|x| x.abs() > 0.01));
        }
        assert!(bgm_menu_samples(3).iter().all(|x| x.is_finite()));
    }
}
