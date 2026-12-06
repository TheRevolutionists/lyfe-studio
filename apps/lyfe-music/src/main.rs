#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod beat;
mod playback;

use std::time::Duration;

use eframe::egui::{self, Color32, RichText, Ui, Vec2};

use beat::{Beat, MAX_BPM, MIN_BPM, STEPS, Sample, Track};
use playback::Playback;

const BACKGROUND: Color32 = Color32::from_rgb(16, 19, 24);
const PANEL: Color32 = Color32::from_rgb(25, 30, 37);
const INK: Color32 = Color32::from_rgb(230, 237, 242);
const MUTED: Color32 = Color32::from_rgb(155, 169, 181);
const ACCENT: Color32 = Color32::from_rgb(155, 231, 177);
const TRACK_NAMES: [&str; 4] = ["Kick", "Snare", "Hi-hat", "Percussion"];
const TRACK_COLORS: [Color32; 4] = [
    Color32::from_rgb(155, 231, 177),
    Color32::from_rgb(247, 172, 143),
    Color32::from_rgb(144, 203, 250),
    Color32::from_rgb(227, 178, 247),
];

#[derive(Default)]
struct MusicApp {
    beat: Beat,
    playback: Option<Playback>,
    status: Option<(String, bool)>,
}

impl MusicApp {
    fn toggle_playback(&mut self) {
        if self.playback.take().is_none() {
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

    fn export(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Export beat as WAV")
            .add_filter("WAV audio", &["wav"])
            .set_file_name("Lyfe Beat.wav")
            .save_file()
        {
            self.status = Some(match beat::export(&self.beat, &path) {
                Ok(()) => (format!("Exported {}", path.display()), false),
                Err(error) => (format!("Could not export WAV. {error}"), true),
            });
        }
    }
}

impl eframe::App for MusicApp {
    fn ui(&mut self, root: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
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

        egui::CentralPanel::default().show(root, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::same(24))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading(RichText::new("Lyfe Music").size(30.0).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_sized([120.0, 34.0], egui::Button::new("Export WAV"))
                                .clicked()
                            {
                                self.export();
                            }
                        });
                    });
                    ui.add_space(15.0);
                    let mut changed = false;
                    ui.horizontal(|ui| {
                        let (label, fill, text) = if self.playback.is_some() {
                            ("■  Stop", PANEL, INK)
                        } else {
                            ("▶  Play", ACCENT, BACKGROUND)
                        };
                        if ui
                            .add_sized(
                                [96.0, 34.0],
                                egui::Button::new(RichText::new(label).color(text).strong())
                                    .fill(fill),
                            )
                            .on_hover_text("Play or stop the loop (Space)")
                            .clicked()
                        {
                            self.toggle_playback();
                        }
                        ui.add_space(8.0);
                        ui.label("Tempo");
                        changed |= ui
                            .add(
                                egui::DragValue::new(&mut self.beat.bpm)
                                    .range(MIN_BPM..=MAX_BPM)
                                    .suffix(" BPM"),
                            )
                            .changed();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button("Clear steps")
                                .on_hover_text("Clear all 16 steps on all four tracks")
                                .clicked()
                            {
                                for track in &mut self.beat.tracks {
                                    track.steps.fill(false);
                                }
                                changed = true;
                            }
                        });
                    });
                    ui.add_space(22.0);
                    ui.label(RichText::new("Drum sequencer").size(18.0).strong());
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new("One bar · 4/4 · Click steps to toggle hits").color(MUTED),
                    );
                    ui.add_space(12.0);

                    let current = self.playback.as_ref().map(Playback::step);
                    let cell = Vec2::new(
                        ((ui.available_width() - 330.0) / STEPS as f32).clamp(24.0, 54.0),
                        34.0,
                    );
                    egui::ScrollArea::horizontal().show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.horizontal(|ui| {
                            ui.add_space(169.0);
                            for step in 0..STEPS {
                                let color = if current == Some(step) { ACCENT } else { MUTED };
                                ui.add_sized(
                                    [cell.x, 18.0],
                                    egui::Label::new(
                                        RichText::new((step + 1).to_string())
                                            .color(color)
                                            .monospace(),
                                    ),
                                );
                            }
                        });
                        for (index, track) in self.beat.tracks.iter_mut().enumerate() {
                            egui::Frame::new()
                                .fill(PANEL)
                                .corner_radius(9)
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        changed |= track_row(
                                            ui,
                                            index,
                                            track,
                                            current,
                                            cell,
                                            &mut self.status,
                                        );
                                    });
                                });
                            ui.add_space(5.0);
                        }
                    });
                    if changed && let Some(playback) = &self.playback {
                        playback.update(&self.beat);
                    }
                    if let Some((message, error)) = &self.status {
                        ui.add_space(9.0);
                        ui.label(RichText::new(message).color(if *error {
                            TRACK_COLORS[1]
                        } else {
                            ACCENT
                        }));
                    }
                });
        });
    }
}

fn track_row(
    ui: &mut Ui,
    index: usize,
    track: &mut Track,
    current: Option<usize>,
    cell: Vec2,
    status: &mut Option<(String, bool)>,
) -> bool {
    let name = TRACK_NAMES[index];
    let color = TRACK_COLORS[index];
    let mut changed = false;
    ui.allocate_ui_with_layout(
        [92.0, 34.0].into(),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add(egui::Label::new(RichText::new(name).color(color).strong()).truncate());
            ui.add(
                egui::Label::new(RichText::new(&track.sample.name).size(10.0).color(MUTED))
                    .truncate(),
            )
            .on_hover_text(&track.sample.name);
        },
    );
    if ui
        .add_sized([59.0, 30.0], egui::Button::new("Load WAV"))
        .on_hover_text(format!("Load a sample for {name}"))
        .clicked()
        && let Some(path) = rfd::FileDialog::new()
            .set_title(format!("Load {name} sample"))
            .add_filter("WAV audio", &["wav"])
            .pick_file()
    {
        match Sample::load(&path) {
            Ok(sample) => {
                track.load(sample);
                *status = None;
                changed = true;
            }
            Err(error) => *status = Some((format!("Could not load sample. {error}"), true)),
        }
    }
    for (step, active) in track.steps.iter_mut().enumerate() {
        let fill = if *active {
            color
        } else if step / 4 % 2 == 0 {
            Color32::from_rgb(48, 58, 69)
        } else {
            Color32::from_rgb(37, 45, 54)
        };
        let stroke = if current == Some(step) {
            egui::Stroke::new(2.0, INK)
        } else {
            egui::Stroke::NONE
        };
        let button = egui::Button::new(if *active {
            RichText::new("•").color(BACKGROUND).size(19.0)
        } else {
            RichText::new(" ")
        })
        .fill(fill)
        .stroke(stroke);
        if ui
            .add_sized(cell, button)
            .on_hover_text(format!(
                "{name}, step {} ({})",
                step + 1,
                if *active { "on" } else { "off" }
            ))
            .clicked()
        {
            *active = !*active;
            changed = true;
        }
    }
    changed |= ui
        .add(
            egui::DragValue::new(&mut track.gain)
                .range(0.0..=1.0)
                .speed(0.01)
                .max_decimals(2),
        )
        .on_hover_text(format!("{name} volume"))
        .changed();
    if ui
        .selectable_label(track.muted, "Mute")
        .on_hover_text(format!("Mute {name}"))
        .clicked()
    {
        track.muted = !track.muted;
        changed = true;
    }
    changed
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1110.0, 535.0])
            .with_min_inner_size([820.0, 490.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Lyfe Music",
        options,
        Box::new(|creation| {
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = BACKGROUND;
            visuals.override_text_color = Some(INK);
            visuals.widgets.inactive.bg_fill = PANEL;
            visuals.selection.bg_fill = Color32::from_rgb(40, 78, 57);
            creation.egui_ctx.set_visuals(visuals);
            Ok(Box::new(MusicApp::default()))
        }),
    )
}
