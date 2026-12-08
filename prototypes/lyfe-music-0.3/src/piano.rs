use eframe::egui::{self, Color32, RichText, Ui};

use crate::{
    ACCENT, INK,
    beat::{Beat, STEPS},
    instrument::{Instrument, LANES, MAX_NOTES, MAX_PITCH, MIN_PITCH, Note, pitch_name},
    pattern_picker,
};

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Scale {
    #[default]
    Chromatic,
    Major,
    Minor,
}

impl Scale {
    fn includes(self, pitch: u8, root: u8) -> bool {
        let interval = (pitch % 12 + 12 - root) % 12;
        match self {
            Self::Chromatic => true,
            Self::Major => matches!(interval, 0 | 2 | 4 | 5 | 7 | 9 | 11),
            Self::Minor => matches!(interval, 0 | 2 | 3 | 5 | 7 | 8 | 10),
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Stamp {
    #[default]
    Note,
    Major,
    Minor,
}

impl Stamp {
    fn intervals(self) -> &'static [u8] {
        match self {
            Self::Note => &[0],
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
        }
    }
}

pub struct Piano {
    lane: usize,
    octave: u8,
    selection: Option<(u8, u8)>,
    length: u8,
    velocity: u8,
    scale: Scale,
    root: u8,
    snap: bool,
    stamp: Stamp,
    ghosts: bool,
}

impl Default for Piano {
    fn default() -> Self {
        Self {
            lane: 0,
            octave: 4,
            selection: None,
            length: 2,
            velocity: 80,
            scale: Scale::default(),
            root: 0,
            snap: false,
            stamp: Stamp::default(),
            ghosts: true,
        }
    }
}

#[derive(Default)]
pub struct PianoEvent {
    pub edited: bool,
    pub audition: Option<(Instrument, u8)>,
}

enum GridAction {
    Play(u8),
    Draw(u8, u8),
    Erase(u8, u8),
}

fn overlaps(a: Note, b: Note) -> bool {
    a.pitch == b.pitch && a.start < b.start + b.length && b.start < a.start + a.length
}

impl Piano {
    pub fn show(&mut self, ui: &mut Ui, beat: &mut Beat, head: Option<usize>) -> PianoEvent {
        let mut result = PianoEvent::default();
        ui.horizontal_wrapped(|ui| {
            ui.heading("Piano roll");
            ui.separator();
            let previous = beat.selected;
            pattern_picker(
                ui,
                "melody-pattern",
                &mut beat.selected,
                beat.patterns.len(),
            );
            if beat.selected != previous {
                self.selection = None;
            }
            for index in 0..LANES {
                if ui
                    .selectable_label(self.lane == index, format!("Instrument {}", index + 1))
                    .clicked()
                {
                    self.lane = index;
                    self.selection = None;
                }
            }
            let lane = &mut beat.instruments[self.lane];
            let previous = lane.instrument;
            egui::ComboBox::from_id_salt("instrument-sound")
                .selected_text(lane.instrument.name())
                .show_ui(ui, |ui| {
                    for sound in Instrument::ALL {
                        ui.selectable_value(&mut lane.instrument, sound, sound.name());
                    }
                });
            if previous != lane.instrument {
                result.edited = true;
                result.audition = Some((lane.instrument, 60));
            }
        });
        let sound = beat.instruments[self.lane].instrument;
        ui.horizontal_wrapped(|ui| {
            ui.label("Octave");
            ui.add(egui::DragValue::new(&mut self.octave).range(1..=5));
            egui::ComboBox::from_id_salt("scale")
                .selected_text(match self.scale {
                    Scale::Chromatic => "Chromatic",
                    Scale::Major => "Major scale",
                    Scale::Minor => "Minor scale",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.scale, Scale::Chromatic, "Chromatic");
                    ui.selectable_value(&mut self.scale, Scale::Major, "Major scale");
                    ui.selectable_value(&mut self.scale, Scale::Minor, "Minor scale");
                });
            if self.scale != Scale::Chromatic {
                egui::ComboBox::from_id_salt("scale-root")
                    .selected_text(pitch_name(60 + self.root).trim_end_matches('4'))
                    .show_ui(ui, |ui| {
                        for pitch in 0..12 {
                            let name = pitch_name(60 + pitch);
                            ui.selectable_value(&mut self.root, pitch, name.trim_end_matches('4'));
                        }
                    });
                ui.checkbox(&mut self.snap, "Scale notes only");
            }
            egui::ComboBox::from_id_salt("stamp")
                .selected_text(match self.stamp {
                    Stamp::Note => "Single note",
                    Stamp::Major => "Major chord",
                    Stamp::Minor => "Minor chord",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.stamp, Stamp::Note, "Single note");
                    ui.selectable_value(&mut self.stamp, Stamp::Major, "Major chord");
                    ui.selectable_value(&mut self.stamp, Stamp::Minor, "Minor chord");
                });
            ui.checkbox(&mut self.ghosts, "Ghost notes")
                .on_hover_text("Show notes from the other instruments");
        });
        let active_pattern = if beat.song {
            head.and_then(|step| beat.arrangement.get(step / STEPS).copied())
        } else {
            Some(beat.selected)
        };
        let playhead = head
            .filter(|_| active_pattern == Some(beat.selected))
            .map(|step| step % STEPS);
        let lanes = &mut beat.patterns[beat.selected].melody;
        let selected = self.selection.and_then(|(pitch, start)| {
            lanes[self.lane]
                .iter()
                .position(|n| n.pitch == pitch && n.start == start)
        });
        let mut pending = None;
        let mut erase = false;
        ui.horizontal_wrapped(|ui| {
            if let Some(index) = selected {
                let original = lanes[self.lane][index];
                let mut note = original;
                ui.label(format!(
                    "Selected {} · step {}",
                    pitch_name(note.pitch),
                    note.start + 1
                ));
                ui.add(
                    egui::DragValue::new(&mut note.length)
                        .range(1..=STEPS as u8 - note.start)
                        .prefix("Length ")
                        .suffix(" steps"),
                );
                ui.add(
                    egui::DragValue::new(&mut note.velocity)
                        .range(1..=100)
                        .prefix("Velocity "),
                );
                if ui
                    .add_enabled(note.pitch > MIN_PITCH, egui::Button::new("− Semitone"))
                    .clicked()
                {
                    note.pitch -= 1;
                }
                if ui
                    .add_enabled(note.pitch < MAX_PITCH, egui::Button::new("+ Semitone"))
                    .clicked()
                {
                    note.pitch += 1;
                }
                if note != original
                    && !lanes[self.lane]
                        .iter()
                        .enumerate()
                        .any(|(i, other)| i != index && overlaps(note, *other))
                {
                    pending = Some(note);
                }
                erase = ui.button("Delete note").clicked();
            } else {
                ui.label("New notes");
                ui.add(
                    egui::DragValue::new(&mut self.length)
                        .range(1..=STEPS as u8)
                        .prefix("Length ")
                        .suffix(" steps"),
                );
                ui.add(
                    egui::DragValue::new(&mut self.velocity)
                        .range(1..=100)
                        .prefix("Velocity "),
                );
            }
        });
        if let Some(index) = selected {
            if erase {
                lanes[self.lane].remove(index);
                self.selection = None;
                result.edited = true;
            } else if let Some(note) = pending {
                if note.pitch != lanes[self.lane][index].pitch {
                    result.audition = Some((sound, note.pitch));
                }
                lanes[self.lane][index] = note;
                self.selection = Some((note.pitch, note.start));
                result.edited = true;
            }
        }
        let low = (self.octave + 1) * 12;
        let high = (low + 23).min(MAX_PITCH);
        let cell = ((ui.available_width() - 74.0) / STEPS as f32).clamp(23.0, 63.0);
        let mut action = None;
        egui::ScrollArea::both()
            .id_salt("piano-grid")
            .max_height(430.0)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0);
                ui.horizontal(|ui| {
                    ui.add_space(58.0);
                    for step in 0..STEPS {
                        ui.add_sized(
                            [cell, 21.0],
                            egui::Label::new(
                                RichText::new(if step % 4 == 0 {
                                    (step / 4 + 1).to_string()
                                } else {
                                    "·".into()
                                })
                                .monospace(),
                            ),
                        );
                    }
                });
                for pitch in (low..=high).rev() {
                    ui.horizontal(|ui| {
                        let in_scale = self.scale.includes(pitch, self.root);
                        let label = pitch_name(pitch);
                        if ui
                            .add_sized([58.0, 22.0], egui::Button::new(&label))
                            .on_hover_text("Press to hear this note")
                            .clicked()
                        {
                            action = Some(GridAction::Play(pitch));
                        }
                        for step in 0..STEPS as u8 {
                            let note = lanes[self.lane]
                                .iter()
                                .find(|note| note.covers(pitch, step));
                            let selected =
                                note.is_some_and(|n| self.selection == Some((n.pitch, n.start)));
                            let ghost = self.ghosts
                                && lanes.iter().enumerate().any(|(i, notes)| {
                                    i != self.lane && notes.iter().any(|n| n.covers(pitch, step))
                                });
                            let color = if selected {
                                ACCENT
                            } else if note.is_some() {
                                Color32::from_rgb(161, 204, 250)
                            } else if ghost {
                                ui.visuals().selection.bg_fill
                            } else if in_scale && step % 8 < 4 {
                                ui.visuals().widgets.inactive.bg_fill
                            } else {
                                ui.visuals().faint_bg_color
                            };
                            let text = if note.is_some_and(|n| n.start == step) {
                                RichText::new("●").color(INK)
                            } else {
                                RichText::new(" ")
                            };
                            let mut button = egui::Button::new(text).fill(color);
                            if playhead == Some(usize::from(step)) {
                                button = button
                                    .stroke(egui::Stroke::new(1.0, ui.visuals().text_color()));
                            }
                            let caption = format!("{label}, step {}", step + 1);
                            let response =
                                ui.add_sized([cell, 22.0], button).on_hover_text(&caption);
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::Role::Button,
                                    true,
                                    note.is_some(),
                                    &caption,
                                )
                            });
                            if response.secondary_clicked() {
                                action = Some(GridAction::Erase(pitch, step));
                            } else if response.clicked() {
                                action = Some(GridAction::Draw(pitch, step));
                            }
                        }
                    });
                }
            });
        if let Some(action) = action {
            let notes = &mut lanes[self.lane];
            match action {
                GridAction::Play(pitch) => result.audition = Some((sound, pitch)),
                GridAction::Erase(pitch, step) => {
                    if let Some(index) = notes.iter().position(|note| note.covers(pitch, step)) {
                        notes.remove(index);
                        self.selection = None;
                        result.edited = true;
                    }
                }
                GridAction::Draw(pitch, step) => {
                    if let Some(note) = notes.iter().find(|note| note.covers(pitch, step)) {
                        self.selection = Some((pitch, note.start));
                    } else if !self.snap || self.scale.includes(pitch, self.root) {
                        let new = self
                            .stamp
                            .intervals()
                            .iter()
                            .map(|offset| Note {
                                pitch: pitch + offset,
                                start: step,
                                length: self.length.min(STEPS as u8 - step),
                                velocity: self.velocity,
                            })
                            .collect::<Vec<_>>();
                        if notes.len() + new.len() <= MAX_NOTES
                            && new.iter().all(|note| {
                                note.valid()
                                    && (!self.snap || self.scale.includes(note.pitch, self.root))
                                    && notes.iter().all(|other| !overlaps(*note, *other))
                            })
                        {
                            notes.extend(new);
                            self.selection = Some((pitch, step));
                            result.edited = true;
                        }
                    }
                    result.audition = Some((sound, pitch));
                }
            }
        }
        result
    }
}
