# Lyfe Music

Lyfe Music is a pattern-based Windows beat workstation.

1. In **Beat**, press Play or Space to hear the starter beat. Load a WAV on any of the four tracks and click steps to add or remove hits. Duplicate a pattern to make a variation.
2. In **Piano roll**, select one of three instrument lanes and choose a sound. Click a piano key to hear it, or click the grid to add a note. Select a note to change its duration, pitch, or velocity. Right-click a note to remove it. Set a scale to highlight its notes, and use the chord menu to place triads.
3. In **Arrange**, choose a pattern and add it to the song as a bar. Change or reorder bars, then switch playback from **Pattern** to **Song** to hear the arrangement.
4. In **Mix**, set drum and instrument levels, pan, and mute. Add warmth or tempo-synced echo to the master. **Save** writes an editable `.lyfemusic` project with its audio embedded.
5. **Export WAV** renders one pattern or your song. **Export stems** makes separate, aligned WAVs for the drums and instruments before master effects. **Export MIDI** carries over tempo, pitched notes, and drum hits for editing in another DAW. MIDI uses General MIDI sounds when played outside Lyfe Music.

Input supports mono or stereo PCM WAV (8, 16, 24 or 32 bits) or 32-bit float WAV at 8–192 kHz, up to 30 seconds per sample. WAV output is stereo 44.1 kHz, 16-bit PCM. The last sample tail ends at the export boundary.

## DAW roadmap

- **Composition** — MIDI recording and recovery, swing and more per-step expression, advanced piano-roll editing, and melody tools.
- **Arrangement and recording** — a multitrack timeline for pattern, audio and automation clips, a clip launcher, recording takes and comping, markers, tempo and time-signature changes, and multiple arrangements.
- **Sound and mixing** — routed mixer channels, effects and sends, sidechains, metering and delay compensation, native synths and samplers, native effects and modular routing, and a waveform editor with time and pitch tools.
- **Plugins and media** — a content browser, library and templates, isolated plugin scanning and hosting, MIDI learn and MPE, compressed audio formats, scoring to video, and visualization.
- **Workflow and connected features** — undo, autosave and recovery, version history, guide and control modes, searchable commands, accessibility, macOS and touch support, cloud collaboration, companion apps, AI-assisted creation and search, mastering, and spatial audio.

From the Lyfe Studio root, run `cargo test --manifest-path apps/lyfe-music/Cargo.toml` for the sequencer tests or `./tools/build.ps1 -Only lyfe-music` to build the Windows executable. The Studio packaging script includes Lyfe Music once the app and launcher are built.
