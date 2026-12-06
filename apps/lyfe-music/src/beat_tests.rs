use super::*;

fn empty_beat(bpm: u32) -> Beat {
    let mut beat = Beat::default();
    beat.bpm = bpm;
    for track in &mut beat.tracks {
        track.steps.fill(false);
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
    beat.tracks[0].steps[1] = true;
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
