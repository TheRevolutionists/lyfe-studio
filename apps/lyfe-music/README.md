# Lyfe Music

Lyfe Music is a four-track Windows drum sequencer. Press Play or Space to hear the starter beat. Use Load WAV on any track to replace its sample, click steps to toggle hits, and adjust the tempo, track volume or mute while the beat plays.

- Import mono or stereo PCM WAV (8, 16, 24 or 32 bits) or 32-bit float WAV at 8–192 kHz, up to 30 seconds per sample.
- Export WAV writes one bar at the current tempo as 44.1 kHz, 16-bit stereo PCM. Sample tails end at the bar boundary.
- Patterns are kept while the app is open. This version exports audio and does not save editable projects.

From the Lyfe Studio root, run `cargo test --manifest-path apps/lyfe-music/Cargo.toml` for the sequencer tests or `./tools/build.ps1 -Only lyfe-music` to build the Windows executable. The Studio packaging script includes Lyfe Music once the app and launcher are built.
