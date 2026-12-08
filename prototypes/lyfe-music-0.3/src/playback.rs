use std::{
    error::Error,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use cpal::{
    FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use crate::beat::{Beat, Cursor};
use crate::instrument::{Instrument, Note, Synth};

pub struct Playback {
    _stream: Stream,
    beat: Arc<Mutex<Beat>>,
    step: Arc<AtomicUsize>,
    failed: Arc<AtomicBool>,
    audition: Arc<Audition>,
}

struct Audition {
    pending: AtomicUsize,
    only: bool,
}

impl Playback {
    pub fn start(beat: &Beat) -> Result<Self, Box<dyn Error>> {
        Self::connect(beat, false)
    }

    pub fn preview(beat: &Beat) -> Result<Self, Box<dyn Error>> {
        Self::connect(beat, true)
    }

    fn connect(beat: &Beat, preview_only: bool) -> Result<Self, Box<dyn Error>> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("No default audio output device is available.")?;
        let supported = device.default_output_config()?;
        let format = supported.sample_format();
        let config = supported.config();
        if config.channels == 0 || config.sample_rate.0 == 0 {
            return Err("The audio device returned an invalid output configuration.".into());
        }
        let beat = Arc::new(Mutex::new(beat.clone()));
        let step = Arc::new(AtomicUsize::new(0));
        let failed = Arc::new(AtomicBool::new(false));
        let audition = Arc::new(Audition {
            pending: AtomicUsize::new(0),
            only: preview_only,
        });
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, &config, &beat, &step, &failed, &audition),
            SampleFormat::I16 => build::<i16>(&device, &config, &beat, &step, &failed, &audition),
            SampleFormat::U16 => build::<u16>(&device, &config, &beat, &step, &failed, &audition),
            SampleFormat::I32 => build::<i32>(&device, &config, &beat, &step, &failed, &audition),
            _ => return Err(format!("Unsupported audio output format: {format}").into()),
        }?;
        stream.play()?;
        Ok(Self {
            _stream: stream,
            beat,
            step,
            failed,
            audition,
        })
    }

    pub fn update(&self, beat: &Beat) {
        if let Ok(mut live) = self.beat.lock() {
            let previous = std::mem::replace(&mut *live, beat.clone());
            drop(live);
            drop(previous);
        }
    }

    pub fn step(&self) -> usize {
        self.step.load(Ordering::Relaxed)
    }

    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }

    pub fn audition(&self, instrument: Instrument, pitch: u8) {
        if let Some(index) = Instrument::ALL.iter().position(|&item| item == instrument) {
            self.audition
                .pending
                .store(index * 128 + usize::from(pitch) + 1, Ordering::Relaxed);
        }
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: &StreamConfig,
    beat: &Arc<Mutex<Beat>>,
    step: &Arc<AtomicUsize>,
    failed: &Arc<AtomicBool>,
    audition: &Arc<Audition>,
) -> Result<Stream, cpal::BuildStreamError> {
    let channels = usize::from(config.channels);
    let mut cursor = Cursor::new(config.sample_rate.0);
    let beat = Arc::clone(beat);
    let step = Arc::clone(step);
    let failed = Arc::clone(failed);
    let audition = Arc::clone(audition);
    let rate = config.sample_rate.0;
    let mut preview = Synth::default();
    let mut held = 0;
    device.build_output_stream(
        config,
        move |output: &mut [T], _| {
            let Ok(beat) = beat.try_lock() else {
                output.fill(T::from_sample(0.0));
                return;
            };
            if let Some(command) = audition.pending.swap(0, Ordering::Relaxed).checked_sub(1)
                && let Some(&instrument) = Instrument::ALL.get(command / 128)
            {
                preview.advance_step();
                preview.start(
                    instrument,
                    Note {
                        pitch: (command % 128) as u8,
                        start: 0,
                        length: 1,
                        velocity: 90,
                    },
                    rate,
                );
                held = rate / 4;
            }
            for frame in output.chunks_mut(channels) {
                let mix = if audition.only {
                    [0.0; 2]
                } else {
                    cursor.render(&beat)
                };
                let sound = preview.render(rate);
                let [left, right] = mix.map(|v| (v + sound).clamp(-1.0, 1.0));
                if held > 0 {
                    held -= 1;
                    if held == 0 {
                        preview.advance_step();
                    }
                }
                if let [mono] = frame {
                    *mono = T::from_sample((left + right) * 0.5);
                } else {
                    for (index, sample) in frame.iter_mut().enumerate() {
                        *sample = T::from_sample(match index {
                            0 => left,
                            1 => right,
                            _ => 0.0,
                        });
                    }
                }
            }
            step.store(cursor.step(), Ordering::Relaxed);
        },
        move |_| failed.store(true, Ordering::Relaxed),
        None,
    )
}

#[cfg(test)]
#[path = "playback_tests.rs"]
mod tests;
