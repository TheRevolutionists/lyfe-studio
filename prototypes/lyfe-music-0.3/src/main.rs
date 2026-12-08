#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod beat;
mod instrument;
mod midi;
mod piano;
mod playback;
mod project;

use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

use beat::{Beat, MAX_BARS, MAX_BPM, MAX_PATTERNS, MIN_BPM, Pattern, STEPS};
use eframe::egui::{self, Color32, RichText, Ui};
use playback::Playback;

const INK: Color32 = Color32::from_rgb(26, 20, 43);
const ACCENT: Color32 = Color32::from_rgb(196, 173, 255);
const TRACKS: [(&str, Color32); 4] = [
    ("Kick", Color32::from_rgb(192, 167, 255)),
    ("Snare", Color32::from_rgb(255, 172, 154)),
    ("Hi-hat", Color32::from_rgb(146, 213, 248)),
    ("Percussion", Color32::from_rgb(160, 229, 189)),
];

#[derive(Clone, Copy, PartialEq, Default)]
enum Page {
    #[default]
    Beat,
    Piano,
    Arrange,
    Mix,
}

#[derive(Default)]
struct MusicApp {
    beat: Beat,
    page: Page,
    playback: Option<Playback>,
    audition: Option<(Playback, Instant)>,
    piano: piano::Piano,
    file: Option<PathBuf>,
    dirty: bool,
    light: bool,
    guided: bool,
    edit_velocity: bool,
    status: Option<(String, bool)>,
    export_job: Option<mpsc::Receiver<Result<String, String>>>,
}

impl MusicApp {
    fn toggle_playback(&mut self) {
        self.audition = None;
        if self.playback.take().is_none() {
            if self.beat.song && self.beat.arrangement.is_empty() {
                self.status = Some(("Add a pattern in Arrange to play your song.".into(), true));
                return;
            }
            match Playback::start(&self.beat) {
                Ok(playback) => {
                    self.playback = Some(playback);
                    self.status = None;
                }
                Err(error) => {
                    self.status = Some((format!("Could not start playback. {error}"), true))
                }
            }
        }
    }

    fn audition(&mut self, sound: instrument::Instrument, pitch: u8) {
        if let Some(playback) = &self.playback {
            playback.audition(sound, pitch);
            return;
        }
        if self.audition.is_none() {
            match Playback::preview(&self.beat) {
                Ok(output) => self.audition = Some((output, Instant::now())),
                Err(error) => {
                    self.status = Some((format!("Could not preview this sound. {error}"), true))
                }
            }
        }
        if let Some((output, last_note)) = &mut self.audition {
            output.audition(sound, pitch);
            *last_note = Instant::now();
        }
    }

    fn save(&mut self, save_as: bool) {
        let path = self.file.clone().filter(|_| !save_as).or_else(|| {
            rfd::FileDialog::new()
                .set_title("Save Lyfe Music project")
                .add_filter("Lyfe Music project", &["lyfemusic"])
                .set_file_name("Untitled Beat.lyfemusic")
                .save_file()
        });
        let Some(path) = path else { return };
        match project::save(&self.beat, &path) {
            Ok(()) => {
                self.status = Some((format!("Saved {}", path.display()), false));
                self.file = Some(path);
                self.dirty = false;
            }
            Err(error) => self.status = Some((format!("Could not save project. {error}"), true)),
        }
    }

    fn open(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Open Lyfe Music project")
            .add_filter("Lyfe Music project", &["lyfemusic"])
            .pick_file()
        else {
            return;
        };
        if self.dirty
            && rfd::MessageDialog::new()
                .set_title("Open another project?")
                .set_description("Opening this project will discard your unsaved changes.")
                .set_buttons(rfd::MessageButtons::OkCancel)
                .show()
                != rfd::MessageDialogResult::Ok
        {
            return;
        }
        match project::open(&path) {
            Ok(beat) => {
                self.playback = None;
                self.audition = None;
                self.piano = piano::Piano::default();
                self.beat = beat;
                self.page = Page::Beat;
                self.status = Some((format!("Opened {}", path.display()), false));
                self.file = Some(path);
                self.dirty = false;
            }
            Err(error) => self.status = Some((format!("Could not open project. {error}"), true)),
        }
    }

    fn export(&mut self) {
        let name = if self.beat.song {
            "Lyfe Song.wav"
        } else {
            "Lyfe Pattern.wav"
        };
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Export WAV audio")
            .add_filter("WAV audio", &["wav"])
            .set_file_name(name)
            .save_file()
        {
            self.start_audio_export("WAV", move |beat| {
                beat::export(&beat, &path)
                    .map(|()| format!("Exported {}", path.display()))
                    .map_err(|error| format!("Could not export WAV. {error}"))
            });
        }
    }

    fn export_stems(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Choose a folder for your stems")
            .pick_folder()
        {
            self.start_audio_export("stems", move |beat| {
                beat::export_stems(&beat, &path)
                    .map(|folder| format!("Exported seven stems to {}", folder.display()))
                    .map_err(|error| format!("Could not export stems. {error}"))
            });
        }
    }

    fn start_audio_export(
        &mut self,
        label: &str,
        run: impl FnOnce(Beat) -> Result<String, String> + Send + 'static,
    ) {
        let beat = self.beat.clone();
        let (sender, receiver) = mpsc::channel();
        match std::thread::Builder::new()
            .name("Audio export".into())
            .spawn(move || {
                let _ = sender.send(run(beat));
            }) {
            Ok(_) => {
                self.export_job = Some(receiver);
                self.status = Some((format!("Exporting {label}…"), false));
            }
            Err(error) => {
                self.status = Some((format!("Could not start {label} export. {error}"), true))
            }
        }
    }

    fn export_midi(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Export MIDI notes")
            .add_filter("Standard MIDI File", &["mid"])
            .set_file_name(if self.beat.song {
                "Lyfe Song.mid"
            } else {
                "Lyfe Pattern.mid"
            })
            .save_file()
        {
            self.status = Some(match midi::export(&self.beat, &path) {
                Ok(()) => (format!("Exported {}", path.display()), false),
                Err(error) => (format!("Could not export MIDI. {error}"), true),
            });
        }
    }

    fn new_project(&mut self) {
        if self.dirty
            && rfd::MessageDialog::new()
                .set_title("Start a new project?")
                .set_description("Starting a new project will discard your unsaved changes.")
                .set_buttons(rfd::MessageButtons::OkCancel)
                .show()
                != rfd::MessageDialogResult::Ok
        {
            return;
        }
        self.beat = Beat::default();
        self.file = None;
        self.status = None;
        self.dirty = false;
        self.playback = None;
        self.audition = None;
        self.piano = piano::Piano::default();
        self.page = Page::Beat;
    }

    fn beat_panel(&mut self, ui: &mut Ui, playhead: Option<usize>) -> bool {
        let mut edited = false;
        ui.horizontal_wrapped(|ui| {
            ui.heading("Beat grid");
            ui.separator();
            ui.label("Pattern");
            pattern_picker(
                ui,
                "edit-pattern",
                &mut self.beat.selected,
                self.beat.patterns.len(),
            );
            let room = self.beat.patterns.len() < MAX_PATTERNS;
            if ui
                .add_enabled(room, egui::Button::new("New blank"))
                .clicked()
            {
                self.beat.selected = self.beat.patterns.len();
                self.beat.patterns.push(Pattern::empty());
                edited = true;
            }
            ui.toggle_value(&mut self.edit_velocity, "Edit velocity")
                .on_hover_text("Adjust how hard each active hit plays");
            if ui
                .add_enabled(room, egui::Button::new("Duplicate"))
                .clicked()
            {
                let copy = self.beat.patterns[self.beat.selected].clone();
                self.beat.selected = self.beat.patterns.len();
                self.beat.patterns.push(copy);
                edited = true;
            }
        });
        ui.add_space(12.0);
        let current = playhead.and_then(|position| {
            let pattern = if self.beat.song {
                self.beat.arrangement.get(position / STEPS).copied()
            } else {
                Some(self.beat.selected)
            };
            (pattern == Some(self.beat.selected)).then_some(position % STEPS)
        });
        let cell = ((ui.available_width() - 235.0) / STEPS as f32).clamp(25.0, 52.0);
        egui::ScrollArea::horizontal().show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.horizontal(|ui| {
                ui.add_space(138.0);
                for step in 0..STEPS {
                    let label = if step % 4 == 0 {
                        format!("{}", step / 4 + 1)
                    } else {
                        "·".into()
                    };
                    ui.add_sized(
                        [cell, 22.0],
                        egui::Label::new(RichText::new(label).monospace()),
                    );
                }
            });
            let pattern = &mut self.beat.patterns[self.beat.selected];
            for (index, (name, color)) in TRACKS.iter().copied().enumerate() {
                let track = &mut self.beat.tracks[index];
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            [123.0, 46.0].into(),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.label(RichText::new(name).strong());
                                if ui
                                    .small_button(format!("Load WAV · {name}"))
                                    .on_hover_text(&track.sample.name)
                                    .clicked()
                                    && let Some(path) = rfd::FileDialog::new()
                                        .set_title(format!("Load {name} sample"))
                                        .add_filter("WAV audio", &["wav"])
                                        .pick_file()
                                {
                                    match beat::Sample::load(&path) {
                                        Ok(sample) => {
                                            let message =
                                                format!("Loaded {} on {name}", sample.name);
                                            track.load(sample);
                                            self.status = Some((message, false));
                                            edited = true;
                                        }
                                        Err(error) => {
                                            self.status = Some((
                                                format!("Could not load sample. {error}"),
                                                true,
                                            ))
                                        }
                                    }
                                }
                            },
                        );
                        for (step, active) in pattern.hits[index].iter_mut().enumerate() {
                            if self.edit_velocity {
                                edited |= ui
                                    .add_enabled_ui(*active, |ui| {
                                        ui.add_sized(
                                            [cell, 40.0],
                                            egui::DragValue::new(
                                                &mut pattern.velocity[index][step],
                                            )
                                            .range(1..=100),
                                        )
                                        .on_hover_text(
                                            format!("{name}, step {} velocity (1–100)", step + 1),
                                        )
                                    })
                                    .inner
                                    .changed();
                                continue;
                            }
                            let fill = if *active {
                                color
                            } else if step / 4 % 2 == 0 {
                                ui.visuals().widgets.inactive.bg_fill
                            } else {
                                ui.visuals().faint_bg_color
                            };
                            let text = if *active {
                                RichText::new("●").color(INK)
                            } else {
                                RichText::new("·").weak()
                            };
                            let mut button = egui::Button::new(text).fill(fill);
                            if current == Some(step) {
                                button = button
                                    .stroke(egui::Stroke::new(2.0, ui.visuals().text_color()));
                            }
                            let response =
                                ui.add_sized([cell, 40.0], button).on_hover_text(format!(
                                    "{name}, step {}: {}",
                                    step + 1,
                                    if *active { "on" } else { "off" }
                                ));
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::Role::Button,
                                    true,
                                    *active,
                                    format!("{name}, step {}", step + 1),
                                )
                            });
                            if response.clicked() {
                                *active = !*active;
                                edited = true;
                            }
                        }
                    });
                });
                ui.add_space(5.0);
            }
        });
        edited
    }

    fn arrange_panel(&mut self, ui: &mut Ui, playhead: Option<usize>) -> bool {
        let mut edited = false;
        ui.horizontal_wrapped(|ui| {
            ui.heading("Song timeline");
            ui.label(format!("{} bars", self.beat.arrangement.len()));
            pattern_picker(
                ui,
                "pattern-to-add",
                &mut self.beat.selected,
                self.beat.patterns.len(),
            );
            if ui
                .add_enabled(
                    self.beat.arrangement.len() < MAX_BARS,
                    egui::Button::new(format!("Add Pattern {}", self.beat.selected + 1)),
                )
                .clicked()
            {
                self.beat.arrangement.push(self.beat.selected);
                edited = true;
            }
        });
        ui.add_space(12.0);
        if self.beat.arrangement.is_empty() {
            ui.label("Add a pattern to start arranging your song.");
        }
        let mut action = None;
        let bars = self.beat.arrangement.len();
        ui.horizontal_wrapped(|ui| {
            for (bar, pattern) in self.beat.arrangement.iter_mut().enumerate() {
                ui.push_id(bar, |ui| {
                    card(ui, |ui| {
                        ui.set_min_width(112.0);
                        let playing = self.beat.song
                            && playhead.is_some_and(|position| position / STEPS == bar);
                        ui.label(
                            RichText::new(format!(
                                "Bar {}{}",
                                bar + 1,
                                if playing { "  ▶" } else { "" }
                            ))
                            .strong(),
                        );
                        let previous = *pattern;
                        pattern_picker(ui, "bar-pattern", pattern, self.beat.patterns.len());
                        edited |= previous != *pattern;
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(bar > 0, egui::Button::new("←"))
                                .on_hover_text("Move bar left")
                                .clicked()
                            {
                                action = Some((bar, -1));
                            }
                            if ui.button("×").on_hover_text("Remove bar").clicked() {
                                action = Some((bar, 0));
                            }
                            if ui
                                .add_enabled(bar + 1 < bars, egui::Button::new("→"))
                                .on_hover_text("Move bar right")
                                .clicked()
                            {
                                action = Some((bar, 1));
                            }
                        });
                    });
                });
            }
        });
        if let Some((bar, direction)) = action {
            if direction == 0 {
                self.beat.arrangement.remove(bar);
                edited = true;
            } else if let Some(other) = bar.checked_add_signed(direction)
                && other < self.beat.arrangement.len()
            {
                self.beat.arrangement.swap(bar, other);
                edited = true;
            }
        }
        edited
    }

    fn mix_panel(&mut self, ui: &mut Ui) -> bool {
        let mut edited = false;
        ui.heading("Track mixer");
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            for (index, (name, color)) in TRACKS.iter().copied().enumerate() {
                let track = &mut self.beat.tracks[index];
                card(ui, |ui| {
                    ui.set_width(179.0);
                    ui.label(
                        RichText::new(name)
                            .strong()
                            .background_color(color)
                            .color(INK),
                    );
                    ui.add(egui::Label::new(RichText::new(&track.sample.name).weak()).truncate())
                        .on_hover_text(&track.sample.name);
                    ui.add_space(10.0);
                    ui.label("Volume");
                    edited |= ui
                        .add(egui::Slider::new(&mut track.gain, 0.0..=1.0).fixed_decimals(2))
                        .changed();
                    ui.label("Pan");
                    edited |= ui
                        .add(egui::Slider::new(&mut track.pan, -1.0..=1.0).fixed_decimals(2))
                        .on_hover_text("Left −1 · Center 0 · Right +1")
                        .changed();
                    edited |= ui.checkbox(&mut track.muted, "Mute track").changed();
                });
            }
        });
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            for (index, lane) in self.beat.instruments.iter_mut().enumerate() {
                card(ui, |ui| {
                    ui.set_width(179.0);
                    ui.label(RichText::new(format!("Instrument {}", index + 1)).strong());
                    ui.label(lane.instrument.name());
                    ui.label("Volume");
                    edited |= ui
                        .add(egui::Slider::new(&mut lane.gain, 0.0..=1.0).fixed_decimals(2))
                        .changed();
                    ui.label("Pan");
                    edited |= ui
                        .add(egui::Slider::new(&mut lane.pan, -1.0..=1.0).fixed_decimals(2))
                        .changed();
                    edited |= ui.checkbox(&mut lane.muted, "Mute instrument").changed();
                });
            }
            card(ui, |ui| {
                ui.set_width(179.0);
                ui.label(RichText::new("Master effects").strong());
                ui.label("Warmth");
                edited |= ui
                    .add(egui::Slider::new(&mut self.beat.effects.warmth, 0.0..=1.0))
                    .on_hover_text("Blend in soft saturation")
                    .changed();
                ui.label("Echo");
                edited |= ui
                    .add(egui::Slider::new(&mut self.beat.effects.echo, 0.0..=1.0))
                    .on_hover_text("Blend in a tempo-synced delay")
                    .changed();
            });
        });
        edited
    }
}

fn pattern_picker(ui: &mut Ui, id: &str, value: &mut usize, count: usize) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(format!("Pattern {}", *value + 1))
        .show_ui(ui, |ui| {
            for index in 0..count {
                ui.selectable_value(value, index, format!("Pattern {}", index + 1));
            }
        });
}

fn card(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(ui.visuals().window_fill)
        .stroke(ui.visuals().window_stroke)
        .corner_radius(12)
        .inner_margin(10)
        .show(ui, contents);
}

fn set_theme(ctx: &egui::Context, light: bool) {
    let mut visuals = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    if light {
        visuals.panel_fill = Color32::from_rgb(246, 242, 251);
        visuals.window_fill = Color32::from_rgb(255, 253, 255);
    } else {
        visuals.panel_fill = Color32::from_rgb(19, 16, 29);
        visuals.window_fill = Color32::from_rgb(32, 27, 46);
        visuals.faint_bg_color = Color32::from_rgb(43, 35, 62);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(60, 50, 79);
    }
    ctx.set_visuals(visuals);
}

impl eframe::App for MusicApp {
    fn ui(&mut self, root: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        if let Some((preview, last_note)) = &self.audition {
            if last_note.elapsed() > Duration::from_secs(1) || preview.failed() {
                self.audition = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(150));
            }
        }
        if let Some(job) = &self.export_job {
            let result = match job.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(50));
                    None
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err("Audio export was interrupted.".into()))
                }
            };
            if let Some(result) = result {
                self.export_job = None;
                self.status = Some(match result {
                    Ok(message) => (message, false),
                    Err(message) => (message, true),
                });
            }
        }
        if self.playback.as_ref().is_some_and(Playback::failed) {
            self.playback = None;
            self.status = Some((
                "Audio output was interrupted. Press Play to reconnect.".into(),
                true,
            ));
        }
        if self.playback.is_some() {
            ctx.request_repaint_after(Duration::from_millis(24));
        }
        if !ctx.egui_wants_keyboard_input()
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Space))
        {
            self.toggle_playback();
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            self.save(false);
        }
        if self.dirty
            && ctx.input(|input| input.viewport().close_requested())
            && rfd::MessageDialog::new()
                .set_title("Close Lyfe Music?")
                .set_description("Closing will discard your unsaved changes.")
                .set_buttons(rfd::MessageButtons::OkCancel)
                .show()
                != rfd::MessageDialogResult::Ok
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }

        let selected = self.beat.selected;
        let song = self.beat.song;
        let mut edited = false;
        egui::CentralPanel::default().show(root, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Frame::new().inner_margin(20).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.heading(RichText::new("Lyfe Music").size(30.0).strong());
                        ui.separator();
                        let project = self.file.as_ref().and_then(|path| path.file_stem()).map(|name| name.to_string_lossy()).unwrap_or_else(|| "Untitled beat".into());
                        ui.label(format!("{project}{}", if self.dirty { " •" } else { "" }));
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("New project").clicked() { self.new_project(); }
                        if ui.button("Open project").clicked() { self.open(); }
                        if ui.button("Save").on_hover_text("Save patterns and their samples together (Ctrl/Cmd+S)").clicked() { self.save(false); }
                        if ui.button("Save as").clicked() { self.save(true); }
                        if ui.add_enabled(self.export_job.is_none(), egui::Button::new(if self.beat.song { "Export song WAV" } else { "Export pattern WAV" })).clicked() { self.export(); }
                        if ui.button("Export MIDI").on_hover_text("Export notes and drum hits for another DAW").clicked() { self.export_midi(); }
                        if ui.add_enabled(self.export_job.is_none(), egui::Button::new("Export stems")).on_hover_text("Export a separate WAV for each drum and instrument, before master effects").clicked() { self.export_stems(); }
                        if ui.button(if self.light { "Dark theme" } else { "Light theme" }).clicked() {
                            self.light = !self.light;
                            set_theme(&ctx, self.light);
                        }
                        ui.toggle_value(&mut self.guided, "First beat guide");
                    });
                    ui.add_space(12.0);
                    card(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let playing = self.playback.is_some();
                            let transport = if playing { egui::Button::new("■ Stop") }
                                else { egui::Button::new(RichText::new("▶ Play").color(INK).strong()).fill(ACCENT) };
                            if ui.add_sized([94.0, 32.0], transport).on_hover_text("Play or stop (Space)").clicked() {
                                self.toggle_playback();
                            }
                            ui.label("Tempo");
                            edited |= ui.add(egui::DragValue::new(&mut self.beat.bpm).range(MIN_BPM..=MAX_BPM).suffix(" BPM")).changed();
                            ui.separator();
                            ui.label("Play and export");
                            ui.selectable_value(&mut self.beat.song, false, "Pattern");
                            ui.selectable_value(&mut self.beat.song, true, "Song");
                        });
                    });
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        for (page, label) in [(Page::Beat, "Beat"), (Page::Piano, "Piano roll"), (Page::Arrange, "Arrange"), (Page::Mix, "Mix")] {
                            ui.selectable_value(&mut self.page, page, label);
                        }
                    });
                    if self.guided {
                        ui.add_space(8.0);
                        ui.label(match self.page {
                            Page::Beat => "Press Play. Click squares to add or remove hits. Duplicate the pattern to make a variation.",
                            Page::Piano => "Choose an instrument and click the grid to draw notes. Click a note to edit it or right-click to remove it.",
                            Page::Arrange => "Add patterns as bars. Choose Song above to hear or export them in order.",
                            Page::Mix => "Adjust how loud each sound is and where it sits in stereo. Mute a track to hear the rest on their own.",
                        });
                    }
                    ui.add_space(14.0);
                    let position = self.playback.as_ref().map(Playback::step);
                    edited |= match self.page {
                        Page::Beat => self.beat_panel(ui, position),
                        Page::Piano => {
                            let event = self.piano.show(ui, &mut self.beat, position);
                            if let Some((sound, pitch)) = event.audition { self.audition(sound, pitch); }
                            event.edited
                        }
                        Page::Arrange => self.arrange_panel(ui, position),
                        Page::Mix => self.mix_panel(ui),
                    };
                    if let Some((message, error)) = &self.status {
                        ui.add_space(10.0);
                        if *error { ui.colored_label(ui.visuals().error_fg_color, message); }
                        else { ui.label(message); }
                    }
                });
            });
        });
        if edited {
            self.dirty = true;
        }
        if let Some(playback) = &self.playback
            && (edited || selected != self.beat.selected || song != self.beat.song)
        {
            playback.update(&self.beat);
        }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1130.0, 655.0])
            .with_min_inner_size([755.0, 470.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Lyfe Music",
        options,
        Box::new(|creation| {
            set_theme(&creation.egui_ctx, false);
            Ok(Box::new(MusicApp::default()))
        }),
    )
}
