use std::{array, error::Error, io::BufWriter, path::Path, sync::Arc};

pub const TRACKS: usize = 4;
pub const STEPS: usize = 16;
pub const EXPORT_RATE: u32 = 44_100;
pub const MIN_BPM: u32 = 40;
pub const MAX_BPM: u32 = 240;

type AudioResult<T> = Result<T, Box<dyn Error>>;

pub struct Sample {
    pub name: String,
    rate: u32,
    frames: Vec<[f32; 2]>,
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
    pub steps: [bool; STEPS],
    pub gain: f32,
    pub muted: bool,
    revision: u64,
}

impl Track {
    pub fn load(&mut self, sample: Sample) {
        self.sample = Arc::new(sample);
        self.revision = self.revision.wrapping_add(1);
    }
}

#[derive(Clone)]
pub struct Beat {
    pub bpm: u32,
    pub tracks: [Track; TRACKS],
}

impl Default for Beat {
    fn default() -> Self {
        Self {
            bpm: 112,
            tracks: array::from_fn(|i| Track {
                sample: Arc::new(starter(i)),
                steps: array::from_fn(|step| match i {
                    0 => matches!(step, 0 | 8 | 10),
                    1 => matches!(step, 4 | 12),
                    2 => step % 2 == 0,
                    _ => step == 14,
                }),
                gain: [0.75, 0.65, 0.38, 0.45][i],
                muted: false,
                revision: 0,
            }),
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
}

pub struct Cursor {
    rate: u32,
    step: usize,
    phase: u64,
    trigger: bool,
    voices: [Option<Voice>; TRACKS],
}

impl Cursor {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            step: 0,
            phase: 0,
            trigger: true,
            voices: [None; TRACKS],
        }
    }

    pub fn step(&self) -> usize {
        self.step
    }

    pub fn render(&mut self, beat: &Beat) -> [f32; 2] {
        let mut mix = [0.0; 2];
        for (track, slot) in beat.tracks.iter().zip(&mut self.voices) {
            if self.trigger && track.steps[self.step] && !track.muted {
                *slot = Some(Voice {
                    position: 0.0,
                    revision: track.revision,
                });
            }
            let frame = slot
                .filter(|voice| voice.revision == track.revision && !track.muted)
                .and_then(|voice| track.sample.at(voice.position));
            if let (Some(frame), Some(voice)) = (frame, slot.as_mut()) {
                mix[0] += frame[0] * track.gain;
                mix[1] += frame[1] * track.gain;
                voice.position += f64::from(track.sample.rate) / f64::from(self.rate);
            } else {
                *slot = None;
            }
        }
        self.trigger = false;
        self.phase += u64::from(beat.bpm) * 4;
        let threshold = u64::from(self.rate) * 60;
        if self.phase >= threshold {
            self.phase -= threshold;
            self.step = (self.step + 1) % STEPS;
            self.trigger = true;
        }
        mix.map(|value| value.clamp(-1.0, 1.0))
    }
}

pub fn export(beat: &Beat, path: &Path) -> AudioResult<()> {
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
    let frames = (u64::from(EXPORT_RATE) * 240).div_ceil(u64::from(beat.bpm));
    for _ in 0..frames {
        for value in cursor.render(beat) {
            wav.write_sample((value * f32::from(i16::MAX)).round() as i16)?;
        }
    }
    wav.finalize()?;
    temporary.persist(path)?;
    Ok(())
}

#[cfg(test)]
#[path = "beat_tests.rs"]
mod tests;
