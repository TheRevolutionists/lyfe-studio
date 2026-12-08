use std::{error::Error, io::Write, path::Path};

use crate::{
    beat::{Beat, STEPS},
    instrument::{Instrument, LANES},
};

const TICKS_PER_BEAT: u16 = 480;
const TICKS_PER_STEP: u32 = TICKS_PER_BEAT as u32 / 4;

struct Event {
    tick: u32,
    bytes: [u8; 3],
}

fn general_midi_program(instrument: Instrument) -> u8 {
    match instrument {
        Instrument::StudioKeys => 0,
        Instrument::GlassBell => 14,
        Instrument::VelvetBass => 38,
        Instrument::PrismLead => 81,
        Instrument::CloudPad => 89,
        Instrument::PluckedStrings => 24,
        Instrument::ReedOrgan => 20,
    }
}

fn write_delta(mut value: u32, track: &mut Vec<u8>) {
    let mut bytes = [0; 4];
    bytes[3] = (value & 0x7f) as u8;
    let mut start = 3;
    while value > 0x7f {
        value >>= 7;
        start -= 1;
        bytes[start] = ((value & 0x7f) as u8) | 0x80;
    }
    track.extend(&bytes[start..]);
}

fn note(events: &mut Vec<Event>, channel: u8, pitch: u8, velocity: u8, start: u32, length: u32) {
    let velocity = (u32::from(velocity) * 127 / 100).clamp(1, 127) as u8;
    events.push(Event {
        tick: start,
        bytes: [0x90 | channel, pitch, velocity],
    });
    events.push(Event {
        tick: start + length,
        bytes: [0x80 | channel, pitch, 0],
    });
}

fn finish(mut track: Vec<u8>, mut events: Vec<Event>, end: u32, output: &mut Vec<u8>) {
    events.sort_by_key(|event| (event.tick, event.bytes[0]));
    let mut previous = 0;
    for Event { tick, bytes } in events {
        write_delta(tick - previous, &mut track);
        track.extend(bytes);
        previous = tick;
    }
    write_delta(end - previous, &mut track);
    track.extend([0xff, 0x2f, 0]);
    output.extend(b"MTrk");
    output.extend((track.len() as u32).to_be_bytes());
    output.extend(track);
}

fn named_track(name: &str) -> Vec<u8> {
    let mut track = vec![0, 0xff, 0x03];
    write_delta(name.len() as u32, &mut track);
    track.extend(name.as_bytes());
    track
}

fn encode(beat: &Beat) -> Result<Vec<u8>, &'static str> {
    let single = [beat.selected];
    let arrangement = if beat.song {
        beat.arrangement.as_slice()
    } else {
        &single
    };
    if arrangement.is_empty() {
        return Err("Add a pattern to the song before exporting.");
    }
    let end = arrangement.len() as u32 * STEPS as u32 * TICKS_PER_STEP;
    let mut file = b"MThd".to_vec();
    file.extend(6_u32.to_be_bytes());
    file.extend(1_u16.to_be_bytes());
    file.extend((LANES as u16 + 2).to_be_bytes());
    file.extend(TICKS_PER_BEAT.to_be_bytes());
    let tempo = (60_000_000 / beat.bpm).to_be_bytes();
    let mut conductor = named_track("Lyfe Music");
    conductor.extend([0, 0xff, 0x51, 3, tempo[1], tempo[2], tempo[3]]);
    conductor.extend([0, 0xff, 0x58, 4, 4, 2, 24, 8]);
    finish(conductor, Vec::new(), end, &mut file);

    let drum_pitches = [36, 38, 42, 39];
    let mut drums = Vec::new();
    for (bar, &pattern) in arrangement.iter().enumerate() {
        for (channel, &pitch) in drum_pitches.iter().enumerate() {
            if beat.tracks[channel].muted {
                continue;
            }
            for (step, &hit) in beat.patterns[pattern].hits[channel].iter().enumerate() {
                if hit {
                    let start = (bar * STEPS + step) as u32 * TICKS_PER_STEP;
                    note(
                        &mut drums,
                        9,
                        pitch,
                        beat.patterns[pattern].velocity[channel][step],
                        start,
                        TICKS_PER_STEP / 2,
                    );
                }
            }
        }
    }
    finish(named_track("Drums"), drums, end, &mut file);
    for (index, lane) in beat.instruments.iter().enumerate() {
        let channel = index as u8;
        let mut track = named_track(lane.instrument.name());
        track.extend([0, 0xc0 | channel, general_midi_program(lane.instrument)]);
        track.extend([0, 0xb0 | channel, 7, (lane.gain * 127.0).round() as u8]);
        track.extend([
            0,
            0xb0 | channel,
            10,
            ((lane.pan + 1.0) * 63.5).round() as u8,
        ]);
        let mut events = Vec::new();
        if !lane.muted {
            for (bar, &pattern) in arrangement.iter().enumerate() {
                for item in &beat.patterns[pattern].melody[index] {
                    let start = (bar * STEPS + usize::from(item.start)) as u32 * TICKS_PER_STEP;
                    note(
                        &mut events,
                        channel,
                        item.pitch,
                        item.velocity,
                        start,
                        u32::from(item.length) * TICKS_PER_STEP,
                    );
                }
            }
        }
        finish(track, events, end, &mut file);
    }
    Ok(file)
}

pub fn export(beat: &Beat, path: &Path) -> Result<(), Box<dyn Error>> {
    let contents = encode(beat)?;
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(&contents)?;
    file.persist(path)?;
    Ok(())
}
