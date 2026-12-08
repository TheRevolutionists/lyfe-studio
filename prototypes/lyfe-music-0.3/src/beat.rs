use crate::instrument::{LANES, Lane, Note, Synth, default_lanes};
use std::{
    array,
    error::Error,
    io::BufWriter,
    path::{Path, PathBuf},
    sync::Arc,
};

pub const TRACKS: usize = 4;
pub const STEPS: usize = 16;
pub const EXPORT_RATE: u32 = 44_100;
pub const MIN_BPM: u32 = 40;
pub const MAX_BPM: u32 = 240;
pub const MAX_PATTERNS: usize = 32;
pub const MAX_BARS: usize = 128;

type AudioResult<T> = Result<T, Box<dyn Error>>;

pub struct Sample {
    pub name: String,
    pub(crate) rate: u32,
    pub(crate) frames: Vec<[f32; 2]>,
}

impl Sample {
    pub fn load(path: &Path) -> AudioResult<Self> {
        let mut wav = hound::WavReader::open(path)?;
        let spec = wav.spec();
        if !matches!(spec.channels, 1 | 2) || !(8_000..=192_000).contains(&spec.sample_rate) {
            return Err("Choose a mono or stereo WAV with a sample rate from 8 to 192 kHz.".into());
        }
        if wav.duration() == 0 || wav.duration() > spec.sample_rate * 30 {
            return Err("Choose a WAV between one sample and 30 seconds long.".into());
        }
        let stereo = spec.channels == 2;
        let frames = match (spec.sample_format, spec.bits_per_sample) {
            (hound::SampleFormat::Float, 32) => read_frames(wav.samples::<f32>(), stereo, |v| {
                if v.is_finite() {
                    v.clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            })?,
            (hound::SampleFormat::Int, 8 | 16 | 24 | 32) => {
                let scale = (1_u64 << (spec.bits_per_sample - 1)) as f32;
                read_frames(wav.samples::<i32>(), stereo, |v| v as f32 / scale)?
            }
            _ => return Err("Choose a PCM or 32-bit float WAV.".into()),
        };
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Sample".into());
        Ok(Self {
            name,
            rate: spec.sample_rate,
            frames,
        })
    }

    fn at(&self, position: f64) -> Option<[f32; 2]> {
        let index = position as usize;
        let frame = *self.frames.get(index)?;
        let next = self.frames.get(index + 1).copied().unwrap_or(frame);
        let blend = (position - index as f64) as f32;
        Some(array::from_fn(|ch| {
            frame[ch] + (next[ch] - frame[ch]) * blend
        }))
    }
}

fn read_frames<T>(
    mut samples: impl Iterator<Item = hound::Result<T>>,
    stereo: bool,
    normalize: impl Fn(T) -> f32,
) -> AudioResult<Vec<[f32; 2]>> {
    let mut frames = Vec::new();
    while let Some(left) = samples.next() {
        let left = normalize(left?);
        let right = if stereo {
            normalize(samples.next().ok_or("Incomplete stereo frame")??)
        } else {
            left
        };
        frames.push([left, right]);
    }
    Ok(frames)
}

#[derive(Clone)]
pub struct Track {
    pub sample: Arc<Sample>,
    pub gain: f32,
    pub pan: f32,
    pub muted: bool,
    pub(crate) revision: u64,
}

impl Track {
    pub fn load(&mut self, sample: Sample) {
        self.sample = Arc::new(sample);
        self.revision = self.revision.wrapping_add(1);
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Pattern {
    pub hits: [[bool; STEPS]; TRACKS],
    pub velocity: [[u8; STEPS]; TRACKS],
    #[serde(default)]
    pub melody: [Vec<Note>; LANES],
}

impl Pattern {
    pub fn empty() -> Self {
        Self {
            hits: [[false; STEPS]; TRACKS],
            velocity: [[100; STEPS]; TRACKS],
            melody: Default::default(),
        }
    }
}

#[derive(Clone)]
pub struct Beat {
    pub bpm: u32,
    pub tracks: [Track; TRACKS],
    pub instruments: [Lane; LANES],
    pub effects: Effects,
    pub patterns: Vec<Pattern>,
    pub arrangement: Vec<usize>,
    pub selected: usize,
    pub song: bool,
}

#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub struct Effects {
    pub warmth: f32,
    pub echo: f32,
}

impl Default for Beat {
    fn default() -> Self {
        Self {
            bpm: 112,
            instruments: default_lanes(),
            effects: Effects::default(),
            tracks: array::from_fn(|i| Track {
                sample: Arc::new(starter(i)),
                gain: [0.75, 0.65, 0.38, 0.45][i],
                pan: 0.0,
                muted: false,
                revision: 0,
            }),
            patterns: vec![Pattern {
                velocity: [[100; STEPS]; TRACKS],
                melody: Default::default(),
                hits: array::from_fn(|i| {
                    array::from_fn(|step| match i {
                        0 => matches!(step, 0 | 8 | 10),
                        1 => matches!(step, 4 | 12),
                        2 => step % 2 == 0,
                        _ => step == 14,
                    })
                }),
            }],
            arrangement: vec![0],
            selected: 0,
            song: false,
        }
    }
}

fn starter(track: usize) -> Sample {
    let durations = [0.32, 0.20, 0.09, 0.25];
    let mut seed = 2617_u32;
    let mut previous = 0.0_f32;
    let frames = (0..(durations[track] * EXPORT_RATE as f32) as usize)
        .map(|index| {
            let t = index as f32 / EXPORT_RATE as f32;
            let tau = std::f32::consts::TAU;
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (seed >> 8) as f32 / 8_388_608.0 - 1.0;
            let high = noise - previous;
            previous = noise;
            let sound = match track {
                0 => (tau * (47.0 * t + 2.6 * (1.0 - (-48.0 * t).exp()))).sin() * (-14.0 * t).exp(),
                1 => {
                    (noise * 0.60 + 0.32 * (tau * 174.0 * t).sin() * (-25.0 * t).exp())
                        * (-22.0 * t).exp()
                }
                2 => high * 0.34 * (-59.0 * t).exp(),
                _ => {
                    (0.38 * (tau * (212.0 * t + 0.5 * (1.0 - (-65.0 * t).exp()))).sin()
                        + 0.18 * high)
                        * (-21.0 * t).exp()
                }
            };
            let tail = ((durations[track] - t) * 260.0).clamp(0.0, 1.0);
            let value = sound * (t * 700.0).min(1.0) * tail;
            [value; 2]
        })
        .collect();
    Sample {
        name: [
            "Starter kick",
            "Starter snare",
            "Starter hat",
            "Starter perc",
        ][track]
            .into(),
        rate: EXPORT_RATE,
        frames,
    }
}

#[derive(Clone, Copy)]
struct Voice {
    position: f64,
    revision: u64,
    velocity: f32,
}

pub struct Cursor {
    rate: u32,
    step: usize,
    bar: usize,
    phase: u64,
    trigger: bool,
    voices: [Option<Voice>; TRACKS],
    synths: [Synth; LANES],
    echo: Vec<[f32; 2]>,
    echo_head: usize,
}

impl Cursor {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            step: 0,
            bar: 0,
            phase: 0,
            trigger: true,
            voices: [None; TRACKS],
            synths: Default::default(),
            echo: vec![[0.0; 2]; rate as usize + 1],
            echo_head: 0,
        }
    }

    pub fn step(&self) -> usize {
        self.bar * STEPS + self.step
    }

    pub fn render(&mut self, beat: &Beat) -> [f32; 2] {
        let bars = if beat.song {
            beat.arrangement.len().max(1)
        } else {
            1
        };
        self.bar %= bars;
        let pattern = if beat.song {
            beat.arrangement.get(self.bar).copied()
        } else {
            Some(beat.selected)
        };
        let mut mix = [0.0; 2];
        for (index, (track, slot)) in beat.tracks.iter().zip(&mut self.voices).enumerate() {
            if self.trigger
                && !track.muted
                && let Some(id) = pattern
                && beat.patterns[id].hits[index][self.step]
            {
                *slot = Some(Voice {
                    position: 0.0,
                    revision: track.revision,
                    velocity: f32::from(beat.patterns[id].velocity[index][self.step]) / 100.0,
                });
            }
            let frame = slot
                .filter(|voice| voice.revision == track.revision && !track.muted)
                .and_then(|voice| track.sample.at(voice.position));
            if let (Some(frame), Some(voice)) = (frame, slot.as_mut()) {
                let gain = track.gain * voice.velocity;
                mix[0] += frame[0] * gain * (1.0 - track.pan.max(0.0));
                mix[1] += frame[1] * gain * (1.0 + track.pan.min(0.0));
                voice.position += f64::from(track.sample.rate) / f64::from(self.rate);
            } else {
                *slot = None;
            }
        }
        for (index, (synth, lane)) in self.synths.iter_mut().zip(&beat.instruments).enumerate() {
            if self.trigger {
                synth.advance_step();
                if let Some(id) = pattern {
                    for &note in &beat.patterns[id].melody[index] {
                        if usize::from(note.start) == self.step {
                            synth.start(lane.instrument, note, self.rate);
                        }
                    }
                }
            }
            let sample = synth.render(self.rate);
            if !lane.muted {
                let value = sample * lane.gain;
                mix[0] += value * (1.0 - lane.pan.max(0.0));
                mix[1] += value * (1.0 + lane.pan.min(0.0));
            }
        }
        self.trigger = false;
        self.phase += u64::from(beat.bpm) * 4;
        let threshold = u64::from(self.rate) * 60;
        if self.phase >= threshold {
            self.phase -= threshold;
            self.step = (self.step + 1) % STEPS;
            if self.step == 0 {
                self.bar = (self.bar + 1) % bars;
            }
            self.trigger = true;
        }
        if beat.effects.warmth > 0.0 {
            let amount = beat.effects.warmth;
            mix = mix.map(|value| {
                value * (1.0 - amount) + (value * (1.0 + amount * 3.0)).tanh() * amount
            });
        }
        let delay = (self.rate as usize * 30 / beat.bpm as usize).min(self.echo.len() - 1);
        let tap = (self.echo_head + self.echo.len() - delay) % self.echo.len();
        for (channel, value) in mix.iter_mut().enumerate() {
            let echo = self.echo[tap][channel];
            self.echo[self.echo_head][channel] =
                (*value + echo * beat.effects.echo * 0.65).clamp(-1.0, 1.0);
            *value = (*value + echo * beat.effects.echo * 0.55).clamp(-1.0, 1.0);
        }
        self.echo_head = (self.echo_head + 1) % self.echo.len();
        mix
    }
}

pub fn export(beat: &Beat, path: &Path) -> AudioResult<()> {
    if beat.song && beat.arrangement.is_empty() {
        return Err("Add a pattern to the song before exporting.".into());
    }
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: EXPORT_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    let mut wav = hound::WavWriter::new(BufWriter::new(temporary.as_file_mut()), spec)?;
    let mut cursor = Cursor::new(EXPORT_RATE);
    let bars = if beat.song {
        beat.arrangement.len() as u64
    } else {
        1
    };
    let frames = (u64::from(EXPORT_RATE) * 240 * bars).div_ceil(u64::from(beat.bpm));
    for _ in 0..frames {
        for value in cursor.render(beat) {
            wav.write_sample((value * f32::from(i16::MAX)).round() as i16)?;
        }
    }
    wav.finalize()?;
    temporary.persist(path)?;
    Ok(())
}

pub fn export_stems(beat: &Beat, parent: &Path) -> AudioResult<PathBuf> {
    if beat.song && beat.arrangement.is_empty() {
        return Err("Add a pattern to the song before exporting.".into());
    }
    let output = tempfile::Builder::new()
        .prefix("Lyfe Music Stems-")
        .tempdir_in(parent)?;
    let mut source = beat.clone();
    source.effects = Effects::default();
    for (stem, name) in [
        "01 Kick",
        "02 Snare",
        "03 Hi-hat",
        "04 Percussion",
        "05 Instrument 1",
        "06 Instrument 2",
        "07 Instrument 3",
    ]
    .into_iter()
    .enumerate()
    {
        for (index, track) in source.tracks.iter_mut().enumerate() {
            track.muted = index != stem || beat.tracks[index].muted;
        }
        for (index, lane) in source.instruments.iter_mut().enumerate() {
            lane.muted = TRACKS + index != stem || beat.instruments[index].muted;
        }
        export(&source, &output.path().join(format!("{name}.wav")))?;
    }
    Ok(output.keep())
}

#[cfg(test)]
#[path = "beat_tests.rs"]
mod tests;
