//! Soft, harmonic-rich instrument voices (design_spec §31).
//! 10 families × 5 characters = 50 voices, rendered with band-limited additive wavetables.

use crate::lang::t;

pub const FAMILY_COUNT: usize = 10;
pub const CHARACTER_COUNT: usize = 5;
pub const VOICE_COUNT: usize = FAMILY_COUNT * CHARACTER_COUNT;
pub const MAX_HARMONICS: usize = 40;

/// Default voices (§31): Warm Strings for BGM, Soft Flute for sound effects.
pub const DEFAULT_BGM_VOICE: usize = 1;
pub const DEFAULT_SFX_VOICE: usize = 4 * CHARACTER_COUNT;

const FAMILIES: [(&str, &str); FAMILY_COUNT] = [
    ("ストリングス", "Strings"),
    ("パッド", "Pad"),
    ("オルガン", "Organ"),
    ("クワイア", "Choir"),
    ("フルート", "Flute"),
    ("リード", "Reed"),
    ("ソフトブラス", "Soft Brass"),
    ("ウォームシンセ", "Warm Synth"),
    ("グラスパッド", "Glass Pad"),
    ("アコーディオン", "Accordion"),
];

const CHARACTERS: [(&str, &str); CHARACTER_COUNT] =
    [("ソフト", "Soft"), ("ウォーム", "Warm"), ("ノーマル", "Normal"), ("ブライト", "Bright"), ("エアリー", "Airy")];

#[derive(Clone, Debug)]
pub struct Voice {
    /// Amplitude of harmonic k+1 (index 0 = fundamental).
    pub harmonics: Vec<f32>,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub vibrato_rate: f32,
    /// Relative pitch deviation (0.004 = 0.4 %)
    pub vibrato_depth: f32,
    /// Spread between the two chorus oscillators in cents
    pub detune_cents: f32,
    /// Breath noise level
    pub breath: f32,
}

pub fn name(index: usize) -> String {
    let i = index % VOICE_COUNT;
    let (f, c) = (FAMILIES[i / CHARACTER_COUNT], CHARACTERS[i % CHARACTER_COUNT]);
    format!("{:02} {}", i + 1, t(&format!("{}（{}）", f.0, c.0), &format!("{} ({})", f.1, c.1)))
}

fn gauss(k: f32, center: f32, width: f32) -> f32 {
    (-((k - center) / width).powi(2)).exp()
}

/// Build voice `index` (0..50).
pub fn voice(index: usize) -> Voice {
    let i = index % VOICE_COUNT;
    let family = i / CHARACTER_COUNT;
    let character = i % CHARACTER_COUNT;

    // (spectrum fn, harmonic count, attack, decay, sustain, release, vib rate, vib depth, detune, breath)
    type Spec = (fn(f32) -> f32, usize, f32, f32, f32, f32, f32, f32, f32, f32);
    let base: Spec = match family {
        // Strings: full saw-like series, gentle bow attack
        0 => (|k| 1.0 / k, 28, 0.09, 0.3, 0.85, 0.35, 5.2, 0.004, 7.0, 0.0),
        // Pad: rounder series with a slight ripple
        1 => (|k| (1.0 + 0.3 * (k * 1.7).sin()) / k.powf(1.3), 24, 0.25, 0.5, 0.9, 0.7, 0.0, 0.0, 12.0, 0.0),
        // Organ: drawbar-like partials (1,2,3,4,5,6,8,10,12,16)
        2 => (
            |k| match k as u32 {
                1 => 1.0,
                2 => 0.8,
                3 => 0.6,
                4 => 0.5,
                5 => 0.3,
                6 => 0.35,
                8 => 0.25,
                10 => 0.15,
                12 => 0.12,
                16 => 0.1,
                _ => 0.02 / k,
            },
            16,
            0.03,
            0.1,
            1.0,
            0.2,
            6.0,
            0.002,
            3.0,
            0.0,
        ),
        // Choir: two formant-like humps
        3 => (|k| (gauss(k, 3.0, 1.6) + 0.6 * gauss(k, 7.0, 2.0) + 0.4 / k) / k.powf(0.5), 24, 0.15, 0.4, 0.9, 0.5, 5.0, 0.006, 10.0, 0.02),
        // Flute: strong fundamental, all harmonics rolling off fast, breath
        4 => (|k| 1.0 / k.powf(2.2), 12, 0.06, 0.2, 0.9, 0.25, 5.0, 0.005, 4.0, 0.06),
        // Reed (oboe-like): energy around harmonics 3–4
        5 => (|k| k.powf(0.8) * (-k / 3.5).exp(), 20, 0.05, 0.2, 0.9, 0.2, 5.5, 0.004, 5.0, 0.01),
        // Soft brass: rich series, slow swell
        6 => (|k| 1.0 / k.powf(0.9), 20, 0.08, 0.3, 0.9, 0.25, 5.0, 0.003, 6.0, 0.0),
        // Warm synth: detuned saw-like series
        7 => (|k| 1.0 / k.powf(1.1), 32, 0.04, 0.4, 0.8, 0.4, 0.0, 0.0, 14.0, 0.0),
        // Glass pad: octave partials emphasised
        8 => (|k| 1.0 / k.powf(1.5) + if (k as u32).is_power_of_two() { 0.5 / k } else { 0.0 }, 24, 0.3, 0.6, 0.85, 0.8, 4.0, 0.002, 6.0, 0.0),
        // Accordion: bright reeds with musette detune
        _ => (|k| 1.0 / k.powf(0.85), 24, 0.04, 0.2, 0.95, 0.15, 0.0, 0.0, 18.0, 0.0),
    };
    let (spec, count, attack, decay, sustain, release, vr, vd, detune, breath) = base;

    // Character modifiers: extra rolloff exponent, harmonic count, attack/release scale, breath, detune
    let (roll, extra, a_mul, r_mul, b_add, d_add) = match character {
        0 => (0.6, 0, 1.6, 1.2, 0.0, 0.0), // soft
        1 => (0.3, 0, 1.2, 1.1, 0.0, 0.0), // warm
        2 => (0.0, 0, 1.0, 1.0, 0.0, 0.0), // normal
        3 => (-0.2, 8, 0.9, 1.0, 0.0, 0.0), // bright
        _ => (0.3, 0, 2.0, 1.4, 0.05, 4.0), // airy
    };
    let n = (count + extra).min(MAX_HARMONICS);
    let mut harmonics: Vec<f32> = (1..=n).map(|k| {
        let k = k as f32;
        (spec(k) * k.powf(-roll)).max(0.0)
    }).collect();
    let max = harmonics.iter().cloned().fold(0.0f32, f32::max).max(1e-6);
    for h in &mut harmonics {
        *h /= max;
    }
    Voice {
        harmonics,
        attack: attack * a_mul,
        decay,
        sustain,
        release: release * r_mul,
        vibrato_rate: vr,
        vibrato_depth: vd,
        detune_cents: detune + d_add,
        breath: breath + b_add,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fifty_named_voices() {
        let names: std::collections::HashSet<String> = (0..VOICE_COUNT).map(name).collect();
        assert_eq!(names.len(), 50);
    }

    /// Square (odd 1/k) and triangle (odd 1/k²) waves have no even harmonics.
    /// Every voice must contain real even-harmonic energy (§31).
    #[test]
    fn no_voice_is_square_or_triangle_like() {
        for i in 0..VOICE_COUNT {
            let v = voice(i);
            let even: f32 = v.harmonics.iter().skip(1).step_by(2).map(|a| a * a).sum();
            let odd: f32 = v.harmonics.iter().step_by(2).map(|a| a * a).sum();
            assert!(even > odd * 0.01, "{}: even {even} odd {odd}", name(i));
            assert!(v.harmonics.len() >= 8, "{} has too few harmonics", name(i));
        }
    }

    #[test]
    fn voices_are_soft() {
        for i in 0..VOICE_COUNT {
            let v = voice(i);
            assert!(v.attack >= 0.015, "{} attack {}", name(i), v.attack);
            assert!(v.release >= 0.15, "{} release {}", name(i), v.release);
            assert!(v.sustain >= 0.8, "{} sustain {}", name(i), v.sustain);
        }
    }
}
