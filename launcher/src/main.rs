//! Lyfe Studio: the one program people download. It installs itself, then installs, opens and
//! removes the Lyfe Studio apps (Lyfe Write, Lyfe PDF, Lyfe Film, Lyfe Mail).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agreement;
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
    if args.first().map(String::as_str) == Some("--versions") {
        return Some(match install::latest(&brand::load().suite) {
            Ok(l) => {
                println!("{:?}", l.versions);
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        });
    }
    let (verb, id) = match args.as_slice() {
        [v, id] if v == "--install" || v == "--uninstall" => (v.as_str(), id.as_str()),
        _ => return None,
    };
    let brand = brand::load();
    let Some(app) = brand.apps.iter().find(|a| a.id == id) else {
        eprintln!("No app called {id}. Apps: {}", brand.apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>().join(", "));
        return Some(2);
    };
    if app.web {
        eprintln!("{} opens in your browser from Lyfe Studio.", app.name);
        return Some(2);
    }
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
    install::clean_old_launcher();
    // Opened with a file (Lyfe Studio chosen in "Open with"): hand it to the app for that file type.
    let mut pending: Option<String> = None;
    if let Some(arg) = std::env::args_os().nth(1) {
        let path = std::path::PathBuf::from(arg);
        // Files only go straight to an app once this PC has agreed to the license; otherwise the window opens first.
        if path.is_file() && agreement::accepted() {
            let brand = brand::load();
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            match install::app_for_file(&brand.apps, &path) {
                Some(app) if install::installed(app).is_some() => match install::open_file(app, &path) {
                    Ok(()) => return Ok(()),
                    Err(e) => pending = Some(format!("Couldn't open {name} in {}: {e}", app.name)),
                },
                Some(app) => pending = Some(format!("Install {} to open {name}.", app.name)),
                None => pending = Some(format!("No Lyfe Studio app opens {name} yet.")),
            }
        }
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
    eframe::run_native("Lyfe Studio", options, Box::new(move |cc| Ok(Box::new(Launcher::new(&cc.egui_ctx, pending)))))
}

struct Launcher {
    brand: Brand,
    logo: TextureHandle,
    icons: HashMap<String, TextureHandle>,
    jobs: Arc<Mutex<HashMap<String, Progress>>>,
    banner: Option<(String, bool)>,
    installed_launcher: bool,
    /// Newest versions on GitHub (versions.json), once the background check answers.
    latest: Arc<Mutex<HashMap<String, String>>>,
    /// The license boxes while this PC has not agreed yet; `None` once it has.
    agree: Option<[bool; 3]>,
}

/// The job key (and versions.json key) for the launcher itself.
const LAUNCHER_JOB: &str = "lyfe-studio";

fn texture(ctx: &egui::Context, name: &str, png: &[u8]) -> TextureHandle {
    let img = image::load_from_memory(png).expect("icon").into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), egui::TextureOptions::LINEAR)
}

impl Launcher {
    fn new(ctx: &egui::Context, pending: Option<String>) -> Self {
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

        // In the background: tell Windows which file types the installed apps open (so apps installed
        // before this existed show up under "Open with" too), then ask GitHub what's newest.
        let latest: Arc<Mutex<HashMap<String, String>>> = Arc::default();
        {
            let (apps, suite, latest, ctx) = (brand.apps.clone(), brand.suite.clone(), latest.clone(), ctx.clone());
            std::thread::spawn(move || {
                match install::latest(&suite) {
                    Ok(l) => {
                        *latest.lock().unwrap() = l.versions;
                        ctx.request_repaint();
                    }
                    Err(e) => eprintln!("update check: {e}"),
                }
                for app in apps.iter().filter(|a| install::installed(a).is_some()) {
                    let _ = install::register_files(app);
                }
            });
        }
        Self {
            logo: texture(ctx, "logo", brand::LOGO_PNG),
            icons,
            brand,
            jobs: Arc::default(),
            banner: pending.map(|m| (m, false)),
            installed_launcher: install::launcher_is_installed(),
            latest,
            agree: (!agreement::accepted()).then_some([false; 3]),
        }
    }

    /// The license agreement shown instead of the apps until every box is ticked and accepted.
    fn agreement(&mut self, ui: &mut egui::Ui) {
        let Some(mut boxes) = self.agree else { return };
        let mut accepted = false;
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Frame::new()
                .fill(CARD)
                .stroke(Stroke::new(1.0, CARD_EDGE))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(22))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("License agreement").size(20.0).strong().color(TEXT));
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "Lyfe Studio is made by {}. Before you install or use any Lyfe Studio app, please read the Terms of Service and Privacy Policy and tick each box.",
                                agreement::COMPANY
                            ))
                            .color(DIM),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.hyperlink_to("Terms of Service", agreement::TERMS_URL);
                        ui.label(RichText::new("·").color(DIM));
                        ui.hyperlink_to("Privacy Policy", agreement::PRIVACY_URL);
                    });
                    ui.add_space(14.0);
                    for (ticked, text) in boxes.iter_mut().zip(agreement::BOXES) {
                        ui.horizontal_top(|ui| {
                            ui.checkbox(ticked, "");
                            ui.add(egui::Label::new(RichText::new(text).color(TEXT)).wrap());
                        });
                        ui.add_space(8.0);
                    }
                    ui.add_space(8.0);
                    let all = boxes.iter().all(|b| *b);
                    ui.horizontal(|ui| {
                        let agree = egui::Button::new(RichText::new("Agree and continue").color(Color32::WHITE)).fill(ACCENT);
                        if ui.add_enabled(all, agree).clicked() {
                            match agreement::accept() {
                                Ok(()) => accepted = true,
                                Err(e) => self.banner = Some((format!("Couldn't save your agreement: {e}"), true)),
                            }
                        }
                        if ui.button("I don't agree — quit").clicked() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
        });
        self.agree = (!accepted).then_some(boxes);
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

    fn newest(&self, id: &str) -> Option<String> {
        self.latest.lock().unwrap().get(id).cloned()
    }

    /// "Lyfe Studio X is available": replaces this launcher with the newest one and restarts it.
    fn update_banner(&mut self, ui: &mut egui::Ui) {
        let Some(v) = self.newest(LAUNCHER_JOB).filter(|v| install::newer(v, env!("CARGO_PKG_VERSION"))) else { return };
        let job = self.jobs.lock().unwrap().get(LAUNCHER_JOB).cloned();
        let busy = matches!(job, Some(Progress::Working(_)));
        egui::Frame::new()
            .fill(Color32::from_rgb(0x1d, 0x17, 0x38))
            .stroke(Stroke::new(1.0, ACCENT))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(format!("Lyfe Studio {v} is available")).strong().color(TEXT));
                        let note = match &job {
                            Some(Progress::Working(m)) | Some(Progress::Failed(m)) => m.clone(),
                            _ => format!("You have {}. Updating takes a few seconds.", env!("CARGO_PKG_VERSION")),
                        };
                        ui.label(RichText::new(note).color(DIM));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let button = egui::Button::new(RichText::new("Update").color(Color32::WHITE)).fill(ACCENT);
                        if ui.add_enabled(!busy, button).clicked() {
                            let (jobs, ctx, suite) = (self.jobs.clone(), ui.ctx().clone(), self.brand.suite.clone());
                            jobs.lock().unwrap().insert(LAUNCHER_JOB.into(), Progress::Working("Starting…".into()));
                            std::thread::spawn(move || {
                                let report = |p: Progress| {
                                    jobs.lock().unwrap().insert(LAUNCHER_JOB.into(), p);
                                    ctx.request_repaint();
                                };
                                match install::update_launcher(&suite, &report) {
                                    Ok(exe) => {
                                        let _ = std::process::Command::new(exe).spawn();
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                    Err(e) => report(Progress::Failed(e)),
                                }
                            });
                        }
                    });
                });
            });
        ui.add_space(14.0);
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
        let update = installed.as_ref().and_then(|i| self.newest(&app.id).filter(|v| install::newer(v, &i.version)));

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

                if app.web {
                    ui.label(RichText::new("Web app").size(13.0).color(DIM));
                    ui.add_space(10.0);
                    if ui.add(egui::Button::new(RichText::new("Open in browser").color(Color32::WHITE)).fill(accent)).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(&self.brand.suite.website));
                    }
                    return;
                }

                let status = match (&job, &installed) {
                    (Some(Progress::Working(msg)), _) => RichText::new(msg).color(accent),
                    (Some(Progress::Failed(msg)), _) => RichText::new(msg).color(DANGER),
                    (_, Some(i)) => match &update {
                        Some(v) => RichText::new(format!("Version {v} is available (you have {})", i.version)).color(accent),
                        None => RichText::new(format!("Installed · version {}", i.version)).color(DIM),
                    },
                    (_, None) => RichText::new("Not installed").color(DIM),
                };
                ui.add(egui::Label::new(status.size(13.0)).wrap());
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!busy, |ui| {
                        if installed.is_some() {
                            if let Some(v) = &update
                                && ui.add(egui::Button::new(RichText::new(format!("Update to {v}")).color(Color32::WHITE)).fill(accent)).clicked()
                            {
                                self.start(ui.ctx(), app, false);
                            }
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
                if self.agree.is_some() {
                    if let Some((msg, error)) = &self.banner {
                        ui.colored_label(if *error { DANGER } else { DIM }, msg);
                        ui.add_space(8.0);
                    }
                    self.agreement(ui);
                    return;
                }
                self.update_banner(ui);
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
                });
            });
        if self.jobs.lock().unwrap().values().any(|p| matches!(p, Progress::Working(_))) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
}
