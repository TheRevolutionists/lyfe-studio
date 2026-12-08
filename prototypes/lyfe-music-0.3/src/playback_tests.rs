use std::time::{Duration, Instant};

use super::*;

#[test]
#[ignore = "requires the operating system's default audio output device"]
fn default_device_advances_the_playhead() {
    let mut beat = Beat::default();
    for track in &mut beat.tracks {
        track.gain = 0.0;
    }
    let playback = Playback::start(&beat).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while playback.step() == 0 && !playback.failed() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!playback.failed(), "audio stream reported an error");
    assert_ne!(
        playback.step(),
        0,
        "the device did not request audio frames"
    );
}
