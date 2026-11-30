//! Lyfe Studio: the one program people download. It installs itself, then installs, opens and
//! removes the Lyfe Studio apps (Lyfe Write, Lyfe PDF, Lyfe Film, Lyfe Mail).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod brand;
mod install;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, TextureHandle, Vec2};

use brand::{App, Brand};
use install::Progress;

const BG: Color32 = Color32::from_rgb(0x0b, 0x0b, 0x0e);
const CARD: Color32 = Color32::from_rgb(0x16, 0x16, 0x1d);
const CARD_EDGE: Color32 = Color32::from_rgb(0x26, 0x26, 0x31);
const TEXT: Color32 = Color32::from_rgb(0xf4, 0xf3, 0xf9);
const DIM: Color32 = Color32::from_rgb(0x9a, 0x98, 0xa8);
const ACCENT: Color32 = Color32::from_rgb(0x6c, 0x4f, 0xe0);
const DANGER: Color32 = Color32::from_rgb(0xf0, 0x6a, 0x7a);

/// `--install <id>` / `--uninstall <id>`: do it without a window (silent installs, testing).
fn command_line() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (verb, id) = match args.as_slice() {
        [v, id] if v == "--install" || v == "--uninstall" => (v.as_str(), id.as_str()),
        _ => return None,
    };
    let brand = brand::load();
    let Some(app) = brand.apps.iter().find(|a| a.id == id) else {
        eprintln!("No app called {id}. Apps: {}", brand.apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>().join(", "));
        return Some(2);
    };
    let report = |p: Progress| {
        if let Progress::Working(m) = p {
            println!("{m}");
        }
    };
    let result = if verb == "--install" { install::install(app, &brand.suite, &report) } else { install::uninstall(app) };
    match result {
        Ok(()) => {
            println!("{} {}: done", app.name, if verb == "--install" { "installed" } else { "removed" });
            Some(0)
        }
        Err(e) => {
            eprintln!("{e}");
            Some(1)
        }
    }
}

fn main() -> eframe::Result {
    if let Some(code) = command_line() {
        std::process::exit(code);
    }
    let icon = image::load_from_memory(brand::LOGO_PNG).ok().map(|i| {
        let i = i.into_rgba8();
        egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() }
    });
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Lyfe Studio")
        .with_inner_size([940.0, 640.0])
        .with_min_inner_size([620.0, 480.0]);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("Lyfe Studio", options, Box::new(|cc| Ok(Box::new(Launcher::new(&cc.egui_ctx)))))
}

struct Launcher {
    brand: Brand,
    logo: TextureHandle,
    icons: HashMap<String, TextureHandle>,
    jobs: Arc<Mutex<HashMap<String, Progress>>>,
    banner: Option<(String, bool)>,
    installed_launcher: bool,
}

fn texture(ctx: &egui::Context, name: &str, png: &[u8]) -> TextureHandle {
    let img = image::load_from_memory(png).expect("icon").into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), egui::TextureOptions::LINEAR)
}

impl Launcher {
    fn new(ctx: &egui::Context) -> Self {
        let mut style = (*ctx.global_style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = BG;
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.selection.bg_fill = ACCENT;
        style.spacing.button_padding = Vec2::new(14.0, 7.0);
        ctx.set_global_style(style);

        let brand = brand::load();
        let icons = brand.apps.iter().map(|a| (a.id.clone(), texture(ctx, &a.id, a.icon_png()))).collect();
        Self {
            logo: texture(ctx, "logo", brand::LOGO_PNG),
            icons,
            brand,
            jobs: Arc::default(),
            banner: None,
            installed_launcher: install::launcher_is_installed(),
        }
    }

    fn start(&self, ctx: &egui::Context, app: &App, uninstall: bool) {
        let jobs = self.jobs.clone();
        let ctx = ctx.clone();
        let app = app.clone();
        let suite = self.brand.suite.clone();
        jobs.lock().unwrap().insert(app.id.clone(), Progress::Working("Starting…".into()));
        std::thread::spawn(move || {
            let report = |p: Progress| {
                jobs.lock().unwrap().insert(app.id.clone(), p);
                ctx.request_repaint();
            };
            let result = if uninstall { install::uninstall(&app) } else { install::install(&app, &suite, &report) };
            report(match result {
                Ok(()) => Progress::Done,
                Err(e) => Progress::Failed(e),
            });
        });
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(&self.logo).fit_to_exact_size(Vec2::splat(52.0)));
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.add_space(4.0);
                ui.label(RichText::new(&self.brand.suite.name).size(26.0).strong().color(TEXT));
                ui.label(RichText::new(format!("Creative apps by {}", self.brand.suite.publisher)).color(DIM));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.hyperlink_to(RichText::new("lyfesynch.com").color(DIM), &self.brand.suite.website);
            });
        });
    }

    fn install_banner(&mut self, ui: &mut egui::Ui) {
        if self.installed_launcher {
            return;
        }
        egui::Frame::new()
            .fill(Color32::from_rgb(0x1d, 0x17, 0x38))
            .stroke(Stroke::new(1.0, ACCENT))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Install Lyfe Studio on this PC").strong().color(TEXT));
                        ui.label(RichText::new("Adds Lyfe Studio to your Start menu and desktop, so you can find your apps any time.").color(DIM));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(RichText::new("Install").color(Color32::WHITE)).fill(ACCENT)).clicked() {
                            match install::install_launcher() {
                                Ok(path) => {
                                    let _ = std::process::Command::new(&path).spawn();
                                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                                Err(e) => self.banner = Some((e, true)),
                            }
                        }
                    });
                });
            });
        ui.add_space(14.0);
    }

    fn card(&mut self, ui: &mut egui::Ui, app: &App, width: f32) {
        let accent = { let [r, g, b] = app.accent(); Color32::from_rgb(r, g, b) };
        let installed = install::installed(app);
        let job = self.jobs.lock().unwrap().get(&app.id).cloned();
        let busy = matches!(job, Some(Progress::Working(_)));

        egui::Frame::new()
            .fill(CARD)
            .stroke(Stroke::new(1.0, CARD_EDGE))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(18))
            .show(ui, |ui| {
                ui.set_width(width - 38.0);
                ui.horizontal(|ui| {
                    if let Some(tex) = self.icons.get(&app.id) {
                        ui.add(egui::Image::new(tex).fit_to_exact_size(Vec2::splat(64.0)));
                    }
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.add_space(6.0);
                        ui.label(RichText::new(&app.name).size(20.0).strong().color(TEXT));
                        ui.label(RichText::new(&app.tagline).color(DIM));
                    });
                });
                ui.add_space(10.0);

                let status = match (&job, &installed) {
                    (Some(Progress::Working(msg)), _) => RichText::new(msg).color(accent),
                    (Some(Progress::Failed(msg)), _) => RichText::new(msg).color(DANGER),
                    (_, Some(i)) => RichText::new(format!("Installed · version {}", i.version)).color(DIM),
                    (_, None) => RichText::new("Not installed").color(DIM),
                };
                ui.add(egui::Label::new(status.size(13.0)).wrap());
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!busy, |ui| {
                        if installed.is_some() {
                            if ui.add(egui::Button::new(RichText::new("Open").color(Color32::WHITE)).fill(accent)).clicked() {
                                if let Err(e) = install::open(app) {
                                    self.jobs.lock().unwrap().insert(app.id.clone(), Progress::Failed(e));
                                }
                            }
                            if ui.button("Reinstall").clicked() {
                                self.start(ui.ctx(), app, false);
                            }
                            if ui.button(RichText::new("Uninstall").color(DANGER)).clicked() {
                                self.start(ui.ctx(), app, true);
                            }
                        } else if ui.add(egui::Button::new(RichText::new("Install").color(Color32::WHITE)).fill(accent)).clicked() {
                            self.start(ui.ctx(), app, false);
                        }
                    });
                    if busy {
                        ui.spinner();
                    }
                });
                ui.add_space(6.0);
                ui.label(RichText::new(format!("Based on the open-source {}", app.upstream_name)).size(11.0).color(DIM));
            });
    }
}

impl eframe::App for Launcher {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(Margin::same(24)))
            .show(ui, |ui| {
                self.header(ui);
                ui.add_space(18.0);
                self.install_banner(ui);
                if let Some((msg, error)) = &self.banner {
                    ui.colored_label(if *error { DANGER } else { DIM }, msg);
                    ui.add_space(8.0);
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let gap = 16.0;
                    let cols = if ui.available_width() > 760.0 { 2 } else { 1 };
                    let width = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
                    let apps = self.brand.apps.clone();
                    for row in apps.chunks(cols) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for app in row {
                                ui.vertical(|ui| {
                                    ui.set_width(width);
                                    self.card(ui, app, width);
                                });
                            }
                        });
                        ui.add_space(gap);
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Lyfe Studio apps are built on open-source projects used under the MIT and Apache 2.0 licences. \
                             Each app's NOTICE file credits the original authors.",
                        )
                        .size(11.0)
                        .color(DIM),
                    );
                });
            });
        if self.jobs.lock().unwrap().values().any(|p| matches!(p, Progress::Working(_))) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
}
