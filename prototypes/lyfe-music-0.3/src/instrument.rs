use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::beat::STEPS;

pub const LANES: usize = 3;
pub const MAX_NOTES: usize = 128;
pub const MIN_PITCH: u8 = 24;
pub const MAX_PITCH: u8 = 95;
const VOICES: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Instrument {
    StudioKeys,
    GlassBell,
    VelvetBass,
    PrismLead,
    CloudPad,
    PluckedStrings,
    ReedOrgan,
}

impl Instrument {
    pub const ALL: [Self; 7] = [
        Self::StudioKeys,
        Self::GlassBell,
        Self::VelvetBass,
        Self::PrismLead,
        Self::CloudPad,
        Self::PluckedStrings,
        Self::ReedOrgan,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::StudioKeys => "Studio Keys",
            Self::GlassBell => "Glass Bell",
            Self::VelvetBass => "Velvet Bass",
            Self::PrismLead => "Prism Lead",
            Self::CloudPad => "Cloud Pad",
            Self::PluckedStrings => "Plucked Strings",
            Self::ReedOrgan => "Reed Organ",
        }
    }

    fn attack_release(self) -> (f32, f32) {
        match self {
            Self::StudioKeys => (0.005, 0.20),
            Self::GlassBell => (0.004, 0.44),
            Self::VelvetBass => (0.012, 0.07),
            Self::PrismLead => (0.016, 0.11),
            Self::CloudPad => (0.085, 0.48),
            Self::PluckedStrings => (0.004, 0.14),
            Self::ReedOrgan => (0.022, 0.09),
        }
    }

    fn wave(self, phase: f32, time: f32, harmonic_limit: f32) -> f32 {
        let angle = phase * TAU;
        let harmonic = |multiple: f32| {
            if multiple < harmonic_limit {
                (angle * multiple).sin()
            } else {
                0.0
            }
        };
        match self {
            Self::StudioKeys => {
                0.68 * angle.sin() * (-1.3 * time).exp()
                    + (0.22 * harmonic(2.0) + 0.11 * harmonic(3.0)) * (-5.0 * time).exp()
            }
            Self::GlassBell => {
                let modulation = if harmonic_limit > 10.0 {
                    1.25 * harmonic(2.0) * (-4.0 * time).exp()
                } else {
                    0.0
                };
                0.58 * (angle + modulation).sin() * (-1.8 * time).exp()
            }
            Self::VelvetBass => 0.76 * angle.sin() + 0.20 * harmonic(2.0) + 0.08 * harmonic(3.0),
            Self::PrismLead => {
                0.46 * angle.sin() + 0.23 * harmonic(2.0) - 0.15 * harmonic(3.0)
                    + 0.11 * harmonic(4.0)
                    - 0.08 * harmonic(5.0)
            }
            Self::CloudPad => {
                let shimmer = 0.60 + 0.40 * (time * TAU * 2.4).cos();
                (0.45 * angle.sin() + 0.20 * harmonic(2.0) + 0.12 * harmonic(4.0)) * shimmer
            }
            Self::PluckedStrings => {
                0.59 * angle.sin() * (-3.8 * time).exp()
                    + (0.18 * harmonic(3.0) + 0.12 * harmonic(5.0)) * (-12.0 * time).exp()
            }
            Self::ReedOrgan => {
                0.55 * angle.sin()
                    + 0.22 * harmonic(2.0)
                    + 0.17 * harmonic(3.0)
                    + 0.08 * harmonic(6.0)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub pitch: u8,
    pub start: u8,
    pub length: u8,
    pub velocity: u8,
}

impl Note {
    pub fn valid(self) -> bool {
        (MIN_PITCH..=MAX_PITCH).contains(&self.pitch)
            && usize::from(self.start) < STEPS
            && self.length > 0
            && usize::from(self.start) + usize::from(self.length) <= STEPS
            && (1..=100).contains(&self.velocity)
    }

    pub fn covers(self, pitch: u8, step: u8) -> bool {
        pitch == self.pitch && (self.start..self.start + self.length).contains(&step)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Lane {
    pub instrument: Instrument,
    pub gain: f32,
    pub pan: f32,
    pub muted: bool,
}

pub fn default_lanes() -> [Lane; LANES] {
    [
        Instrument::StudioKeys,
        Instrument::VelvetBass,
        Instrument::CloudPad,
    ]
    .map(|instrument| Lane {
        instrument,
        gain: 0.62,
        pan: 0.0,
        muted: false,
    })
}

#[derive(Clone, Copy)]
struct Oscillator {
    instrument: Instrument,
    phase: f32,
    increment: f32,
    age: u32,
    release_age: Option<u32>,
    steps_remaining: u8,
    level: f32,
}

pub struct Synth {
    voices: [Option<Oscillator>; VOICES],
}

impl Default for Synth {
    fn default() -> Self {
        Self {
            voices: [None; VOICES],
        }
    }
}

impl Synth {
    pub fn advance_step(&mut self) {
        for voice in self.voices.iter_mut().flatten() {
            voice.steps_remaining = voice.steps_remaining.saturating_sub(1);
            if voice.steps_remaining == 0 && voice.release_age.is_none() {
                voice.release_age = Some(0);
            }
        }
    }

    pub fn start(&mut self, instrument: Instrument, note: Note, rate: u32) {
        let slot = self
            .voices
            .iter()
            .position(Option::is_none)
            .or_else(|| {
                self.voices
                    .iter()
                    .position(|voice| voice.is_some_and(|v| v.release_age.is_some()))
            })
            .unwrap_or_else(|| {
                self.voices
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, voice)| voice.map_or(0, |v| v.age))
                    .map_or(0, |(index, _)| index)
            });
        self.voices[slot] = Some(Oscillator {
            instrument,
            phase: 0.0,
            increment: pitch_frequency(note.pitch) / rate as f32,
            age: 0,
            release_age: None,
            steps_remaining: note.length,
            level: f32::from(note.velocity) / 100.0 * 0.26,
        });
    }

    pub fn render(&mut self, rate: u32) -> f32 {
        let rate = rate as f32;
        let mut mix = 0.0;
        for slot in &mut self.voices {
            let Some(voice) = slot.as_mut() else { continue };
            let (attack, release) = voice.instrument.attack_release();
            let time = voice.age as f32 / rate;
            let tail = voice
                .release_age
                .map_or(1.0, |age| 1.0 - age as f32 / (release * rate));
            if tail <= 0.0 {
                *slot = None;
                continue;
            }
            let held = voice.age.saturating_sub(voice.release_age.unwrap_or(0)) as f32 / rate;
            mix += voice
                .instrument
                .wave(voice.phase, time, 0.5 / voice.increment)
                * (held / attack).min(1.0)
                * tail
                * tail
                * voice.level;
            voice.phase = (voice.phase + voice.increment).fract();
            voice.age = voice.age.saturating_add(1);
            if let Some(age) = &mut voice.release_age {
                *age += 1;
            }
        }
        mix
    }
}

pub fn pitch_frequency(pitch: u8) -> f32 {
    440.0 * 2.0_f32.powf((f32::from(pitch) - 69.0) / 12.0)
}

pub fn pitch_name(pitch: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
    ];
    format!(
        "{}{}",
        NAMES[usize::from(pitch % 12)],
        i16::from(pitch / 12) - 1
    )
}
