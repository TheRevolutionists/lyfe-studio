use super::*;

fn empty_beat(bpm: u32) -> Beat {
    let mut beat = Beat::default();
    beat.bpm = bpm;
    beat.patterns[0].hits = [[false; STEPS]; TRACKS];
    for track in &mut beat.tracks {
        track.gain = 1.0;
    }
    beat
}

fn write_mono<const N: usize>(path: &Path, sample_rate: u32, values: [i16; N]) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::create(path, spec).unwrap();
    for value in values {
        wav.write_sample(value).unwrap();
    }
    wav.finalize().unwrap();
}

#[test]
fn imports_custom_sample_and_exports_the_same_rendered_beat() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("my kick.wav");
    let output = directory.path().join("my beat.wav");
    write_mono(&input, 22_050, [8192, 16384, 0, 0]);
    let sample = Sample::load(&input).unwrap();
    assert_eq!(sample.name, "my kick.wav");
    let mut beat = empty_beat(120);
    beat.tracks[0].load(sample);
    beat.patterns[0].hits[0][1] = true;
    export(&beat, &output).unwrap();

    let mut wav = hound::WavReader::open(output).unwrap();
    assert_eq!(
        (
            wav.spec().channels,
            wav.spec().sample_rate,
            wav.spec().bits_per_sample
        ),
        (2, 44_100, 16)
    );
    assert_eq!(wav.duration(), 88_200);
    let pcm: Vec<_> = wav.samples::<i16>().map(Result::unwrap).collect();
    let first_hit = 5513 * 2;
    assert!(pcm[..first_hit].iter().all(|value| *value == 0));
    assert_eq!(
        &pcm[first_hit..first_hit + 6],
        &[8192, 8192, 12288, 12288, 16384, 16384]
    );
    let mut playback = Cursor::new(EXPORT_RATE);
    for frame in pcm.chunks_exact(2) {
        assert_eq!(
            frame,
            playback
                .render(&beat)
                .map(|v| (v * f32::from(i16::MAX)).round() as i16)
        );
    }
}

#[test]
fn timing_does_not_drift_over_multiple_bars() {
    let rate = 48_000;
    let beat = empty_beat(137);
    let mut cursor = Cursor::new(rate);
    for frame in 0..rate * 10 {
        let expected = (u64::from(frame) * 137 * 4 / (u64::from(rate) * 60)) as usize % STEPS;
        assert_eq!(cursor.step(), expected, "incorrect step at frame {frame}");
        cursor.render(&beat);
    }
}

#[test]
fn mute_and_replacing_a_sample_cancel_an_active_voice() {
    let mut beat = Beat::default();
    for track in &mut beat.tracks[1..] {
        track.muted = true;
    }
    let mut cursor = Cursor::new(EXPORT_RATE);
    cursor.render(&beat);
    assert_ne!(cursor.render(&beat), [0.0; 2]);
    beat.tracks[0].load(starter(1));
    assert_eq!(cursor.render(&beat), [0.0; 2]);
    let mut cursor = Cursor::new(EXPORT_RATE);
    cursor.render(&beat);
    beat.tracks[0].muted = true;
    assert_eq!(cursor.render(&beat), [0.0; 2]);
}

#[test]
fn bad_and_empty_wavs_return_errors() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("invalid.wav");
    std::fs::write(&path, "not audio").unwrap();
    assert!(Sample::load(&path).is_err());
    write_mono(&path, 44_100, []);
    assert!(Sample::load(&path).is_err());
}

#[test]
fn projects_embed_samples_and_song_export_plays_the_arranged_patterns() {
    let directory = tempfile::tempdir().unwrap();
    let sample = directory.path().join("custom.wav");
    let project = directory.path().join("song.lyfemusic");
    let wav = directory.path().join("song.wav");
    write_mono(&sample, EXPORT_RATE, [8192]);
    let mut beat = empty_beat(120);
    beat.tracks[0].load(Sample::load(&sample).unwrap());
    beat.tracks[0].pan = 1.0;
    beat.patterns.push(beat.patterns[0].clone());
    beat.patterns[1].hits[0][0] = true;
    beat.patterns[1].velocity[0][0] = 50;
    beat.arrangement = vec![0, 1, 0];
    crate::project::save(&beat, &project).unwrap();
    std::fs::remove_file(sample).unwrap();
    let mut reopened = crate::project::open(&project).unwrap();
    assert_eq!(reopened.tracks[0].sample.name, "custom.wav");
    assert_eq!(reopened.arrangement, [0, 1, 0]);
    assert_eq!(reopened.tracks[0].pan, 1.0);
    reopened.song = true;
    export(&reopened, &wav).unwrap();
    let mut wav = hound::WavReader::open(wav).unwrap();
    assert_eq!(wav.duration(), 3 * 88_200);
    let hits = wav
        .samples::<i16>()
        .map(Result::unwrap)
        .enumerate()
        .filter(|(_, value)| *value != 0)
        .collect::<Vec<_>>();
    assert_eq!(hits, [(88_200 * 2 + 1, 4096)]);
}

#[test]
fn instrument_presets_are_distinct_and_notes_reach_the_export() {
    use crate::instrument::{Instrument, Note};
    let mut beat = empty_beat(120);
    let note = Note {
        pitch: 69,
        start: 4,
        length: 8,
        velocity: 90,
    };
    beat.patterns[0].melody[0].push(note);
    let signatures = Instrument::ALL.map(|instrument| {
        beat.instruments[0].instrument = instrument;
        let mut cursor = Cursor::new(EXPORT_RATE);
        for _ in 0..22_050 {
            assert_eq!(cursor.render(&beat), [0.0; 2]);
        }
        let sound: Vec<_> = (0..6_000).map(|_| cursor.render(&beat)).collect();
        assert!(sound.iter().any(|frame| frame[0].abs() > 0.01));
        sound
    });
    for a in 0..signatures.len() {
        for b in a + 1..signatures.len() {
            assert_ne!(signatures[a], signatures[b]);
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("melody.lyfemusic");
    let wav = dir.path().join("melody.wav");
    beat.effects.warmth = 0.3;
    beat.effects.echo = 0.4;
    beat.instruments[0].pan = -1.0;
    crate::project::save(&beat, &path).unwrap();
    let reopened = crate::project::open(&path).unwrap();
    assert_eq!(reopened.patterns[0].melody[0], [note]);
    assert_eq!(reopened.instruments[0].instrument, Instrument::ReedOrgan);
    assert_eq!(reopened.effects.echo, 0.4);
    export(&reopened, &wav).unwrap();
    let mut audio = hound::WavReader::open(wav).unwrap();
    let samples: Vec<_> = audio.samples::<i16>().map(Result::unwrap).collect();
    assert!(samples.iter().step_by(2).any(|value| *value != 0));
    assert!(samples.iter().skip(1).step_by(2).all(|value| *value == 0));
}

#[test]
fn loads_projects_from_before_the_piano_roll() {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("current.lyfemusic");
    crate::project::save(&Beat::default(), &original).unwrap();
    let file = std::fs::read(&original).unwrap();
    let size = u32::from_le_bytes(file[8..12].try_into().unwrap()) as usize;
    let mut metadata: serde_json::Value = serde_json::from_slice(&file[12..12 + size]).unwrap();
    metadata.as_object_mut().unwrap().remove("effects");
    metadata.as_object_mut().unwrap().remove("instruments");
    metadata["patterns"][0]
        .as_object_mut()
        .unwrap()
        .remove("melody");
    let older = serde_json::to_vec(&metadata).unwrap();
    let path = dir.path().join("older.lyfemusic");
    let mut legacy = file[..8].to_vec();
    legacy.extend((older.len() as u32).to_le_bytes());
    legacy.extend(older);
    legacy.extend(&file[12 + size..]);
    std::fs::write(&path, legacy).unwrap();
    let reopened = crate::project::open(&path).unwrap();
    assert!(reopened.patterns[0].hits[0][0]);
    assert!(reopened.patterns[0].melody.iter().all(Vec::is_empty));
    assert_eq!(
        reopened.instruments[0].instrument,
        crate::instrument::Instrument::StudioKeys
    );
}

#[test]
fn midi_export_contains_the_tempo_and_second_bar_note() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("song.mid");
    let mut beat = empty_beat(120);
    beat.patterns.push(Pattern::empty());
    beat.patterns[1].melody[0].push(crate::instrument::Note {
        pitch: 60,
        start: 0,
        length: 2,
        velocity: 100,
    });
    beat.arrangement = vec![0, 1];
    beat.song = true;
    crate::midi::export(&beat, &path).unwrap();
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(&bytes[..14], b"MThd\0\0\0\x06\0\x01\0\x05\x01\xe0");
    assert!(
        bytes
            .windows(6)
            .any(|w| w == [0xff, 0x51, 3, 0x07, 0xa1, 0x20])
    );
    let note_events = [0x8f, 0, 0x90, 60, 127, 0x81, 0x70, 0x80, 60, 0];
    assert!(bytes.windows(note_events.len()).any(|w| w == note_events));
}

#[test]
fn stems_have_matching_lengths_and_only_include_their_own_instrument() {
    let directory = tempfile::tempdir().unwrap();
    let mut beat = empty_beat(240);
    beat.patterns[0].melody[1].push(crate::instrument::Note {
        pitch: 40,
        start: 0,
        length: 4,
        velocity: 80,
    });
    let folder = export_stems(&beat, directory.path()).unwrap();
    let mut count = 0;
    for item in std::fs::read_dir(folder).unwrap() {
        let item = item.unwrap();
        let mut stem = hound::WavReader::open(item.path()).unwrap();
        assert_eq!(stem.duration(), 44_100);
        let sound = stem.samples::<i16>().any(|sample| sample.unwrap() != 0);
        assert_eq!(sound, item.file_name() == "06 Instrument 2.wav");
        count += 1;
    }
    assert_eq!(count, 7);
}
