use std::{
    error::Error,
    fs::File,
    io::{BufReader, BufWriter, Read, Write},
    path::Path,
    sync::Arc,
};

use serde::{Deserialize, Serialize};

use crate::beat::{
    Beat, Effects, MAX_BARS, MAX_BPM, MAX_PATTERNS, MIN_BPM, Pattern, Sample, TRACKS, Track,
};
use crate::instrument::{LANES, Lane, MAX_NOTES, default_lanes};

const MAGIC: &[u8; 8] = b"LYFEMUS1";

#[derive(Serialize, Deserialize)]
struct Metadata {
    bpm: u32,
    tracks: [TrackInfo; TRACKS],
    patterns: Vec<Pattern>,
    arrangement: Vec<usize>,
    #[serde(default = "default_lanes")]
    instruments: [Lane; LANES],
    #[serde(default)]
    effects: Effects,
}

#[derive(Serialize, Deserialize)]
struct TrackInfo {
    name: String,
    sample_rate: u32,
    frames: u32,
    gain: f32,
    pan: f32,
    muted: bool,
}

pub fn save(beat: &Beat, path: &Path) -> Result<(), Box<dyn Error>> {
    let metadata = Metadata {
        bpm: beat.bpm,
        tracks: beat.tracks.each_ref().map(|track| TrackInfo {
            name: track.sample.name.clone(),
            sample_rate: track.sample.rate,
            frames: track.sample.frames.len() as u32,
            gain: track.gain,
            pan: track.pan,
            muted: track.muted,
        }),
        patterns: beat.patterns.clone(),
        arrangement: beat.arrangement.clone(),
        instruments: beat.instruments,
        effects: beat.effects,
    };
    let json = serde_json::to_vec(&metadata)?;
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    {
        let mut writer = BufWriter::new(file.as_file_mut());
        writer.write_all(MAGIC)?;
        writer.write_all(&(json.len() as u32).to_le_bytes())?;
        writer.write_all(&json)?;
        for track in &beat.tracks {
            for [left, right] in &track.sample.frames {
                writer.write_all(&left.to_le_bytes())?;
                writer.write_all(&right.to_le_bytes())?;
            }
        }
        writer.flush()?;
    }
    file.persist(path)?;
    Ok(())
}

fn read<const N: usize>(reader: &mut impl Read) -> std::io::Result<[u8; N]> {
    let mut bytes = [0; N];
    reader.read_exact(&mut bytes)?;
    Ok(bytes)
}

pub fn open(path: &Path) -> Result<Beat, Box<dyn Error>> {
    let mut reader = BufReader::new(File::open(path)?);
    if &read::<8>(&mut reader)? != MAGIC {
        return Err("This file is not a supported Lyfe Music project.".into());
    }
    let size = u32::from_le_bytes(read(&mut reader)?) as usize;
    if size > 2 * 1024 * 1024 {
        return Err("The project header is too large.".into());
    }
    let mut header = vec![0; size];
    reader.read_exact(&mut header)?;
    let metadata: Metadata = serde_json::from_slice(&header)?;
    if !(MIN_BPM..=MAX_BPM).contains(&metadata.bpm)
        || metadata.patterns.is_empty()
        || metadata.patterns.len() > MAX_PATTERNS
        || metadata.patterns.iter().any(|pattern| {
            pattern
                .velocity
                .iter()
                .flatten()
                .any(|&value| !(1..=100).contains(&value))
                || pattern
                    .melody
                    .iter()
                    .any(|notes| notes.len() > MAX_NOTES || notes.iter().any(|note| !note.valid()))
        })
        || metadata
            .instruments
            .iter()
            .any(|lane| !(0.0..=1.0).contains(&lane.gain) || !(-1.0..=1.0).contains(&lane.pan))
        || !(0.0..=1.0).contains(&metadata.effects.echo)
        || !(0.0..=1.0).contains(&metadata.effects.warmth)
        || metadata.arrangement.len() > MAX_BARS
        || metadata
            .arrangement
            .iter()
            .any(|id| *id >= metadata.patterns.len())
    {
        return Err("The project contains invalid patterns or tempo.".into());
    }
    let mut tracks = Vec::with_capacity(TRACKS);
    for info in metadata.tracks {
        if !(8_000..=192_000).contains(&info.sample_rate)
            || !(1..=info.sample_rate * 30).contains(&info.frames)
            || !(0.0..=1.0).contains(&info.gain)
            || !(-1.0..=1.0).contains(&info.pan)
        {
            return Err("The project contains invalid sample or mixer settings.".into());
        }
        let mut frames = Vec::with_capacity(info.frames as usize);
        for _ in 0..info.frames {
            let frame = [
                f32::from_le_bytes(read(&mut reader)?),
                f32::from_le_bytes(read(&mut reader)?),
            ];
            if frame.iter().any(|value| !(-1.0..=1.0).contains(value)) {
                return Err("The project contains invalid audio samples.".into());
            }
            frames.push(frame);
        }
        tracks.push(Track {
            sample: Arc::new(Sample {
                name: info.name,
                rate: info.sample_rate,
                frames,
            }),
            gain: info.gain,
            pan: info.pan,
            muted: info.muted,
            revision: 0,
        });
    }
    Ok(Beat {
        bpm: metadata.bpm,
        tracks: tracks
            .try_into()
            .map_err(|_| "The project has an invalid track count.")?,
        patterns: metadata.patterns,
        instruments: metadata.instruments,
        effects: metadata.effects,
        arrangement: metadata.arrangement,
        selected: 0,
        song: false,
    })
}
