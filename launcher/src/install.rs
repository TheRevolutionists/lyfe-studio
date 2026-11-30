//! Where the apps live and how they get there.
//!
//! Layout under `%LOCALAPPDATA%\Programs\Lyfe Studio`:
//!   Lyfe Studio.exe          this launcher, once installed
//!   apps\<id>\               one folder per app: its exe, licence files, install.json
//!   settings.json            where the bundled packages folder was (for offline installs)
//!
//! Everything is published as one GitHub release of the suite repo (`releases_repo`):
//!   LyfeStudioSetup.exe        this launcher (the only thing people download)
//!   <id>-windows-x64.zip       each app, which the launcher downloads itself
//!   versions.json              {"lyfe-studio": "0.2.0", "lyfe-pdf": "0.23.1", ...}: what's newest
//! Each file has a `.sha256` beside it. A `packages` folder next to the launcher (developer
//! builds from tools/package.py) is used instead of downloading when it's there.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::brand::{App, Suite};

pub const LAUNCHER_EXE: &str = "Lyfe Studio.exe";

pub fn root() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Programs").join("Lyfe Studio")
}

fn apps_dir() -> PathBuf {
    root().join("apps")
}

pub fn app_dir(app: &App) -> PathBuf {
    apps_dir().join(&app.id)
}

pub fn app_exe(app: &App) -> PathBuf {
    // Copies installed before the programs were renamed still have <upstream>.exe (wordcraft.exe);
    // they keep working, and updating replaces them with the new name.
    let new = app_dir(app).join(format!("{}.exe", app.exe));
    let old = app_dir(app).join(format!("{}.exe", app.upstream));
    if !new.exists() && old.exists() { old } else { new }
}

fn start_menu_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\Lyfe Studio"))
}

fn desktop_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Desktop"))
}

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Installed {
    pub version: String,
    pub source: String,
}

pub fn installed(app: &App) -> Option<Installed> {
    if !app_exe(app).exists() {
        return None;
    }
    let text = fs::read_to_string(app_dir(app).join("install.json")).ok()?;
    // Tolerate a UTF-8 byte-order mark (Notepad and PowerShell 5 write one).
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

#[derive(Serialize, Deserialize, Default)]
struct Settings {
    packages_dir: Option<PathBuf>,
}

fn settings() -> Settings {
    fs::read_to_string(root().join("settings.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn current_exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

/// The launcher is running from its installed place (not from Downloads or a build folder).
pub fn launcher_is_installed() -> bool {
    let (Ok(me), Ok(home)) = (std::env::current_exe(), root().join(LAUNCHER_EXE).canonicalize()) else { return false };
    me.canonicalize().map(|m| m == home).unwrap_or(false)
}

/// Copy this launcher into place, add Start menu and desktop shortcuts, and remember the bundled
/// packages folder (if the launcher came with one) so offline installs keep working.
pub fn install_launcher() -> Result<PathBuf, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    fs::create_dir_all(root()).map_err(|e| format!("Couldn't create {}: {e}", root().display()))?;
    let target = root().join(LAUNCHER_EXE);
    fs::copy(&me, &target).map_err(|e| format!("Couldn't copy the launcher: {e}"))?;
    let packages = current_exe_dir().map(|d| d.join("packages")).filter(|p| p.is_dir());
    let s = Settings { packages_dir: packages };
    fs::write(root().join("settings.json"), serde_json::to_string_pretty(&s).unwrap()).map_err(|e| e.to_string())?;
    if let Some(dir) = start_menu_dir() {
        shortcut(&dir.join("Lyfe Studio.lnk"), &target)?;
    }
    if let Some(dir) = desktop_dir() {
        shortcut(&dir.join("Lyfe Studio.lnk"), &target)?;
    }
    Ok(target)
}

/// What a running job reports to the UI.
#[derive(Clone, Debug)]
pub enum Progress {
    Working(String),
    Failed(String),
    Done,
}

pub fn install(app: &App, suite: &Suite, report: &dyn Fn(Progress)) -> Result<(), String> {
    report(Progress::Working("Finding the package…".into()));
    let (zip_bytes, version, source) = fetch_package(app, suite, report)?;

    report(Progress::Working("Unpacking…".into()));
    let dest = app_dir(app);
    let staging = apps_dir().join(format!("{}.new", app.id));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    unzip(&zip_bytes, &staging)?;
    let exe_name = format!("{}.exe", app.exe);
    if !staging.join(&exe_name).exists() {
        let _ = fs::remove_dir_all(&staging);
        return Err(format!("The package has no {exe_name}."));
    }
    let info = Installed { version, source };
    fs::write(staging.join("install.json"), serde_json::to_string_pretty(&info).unwrap()).map_err(|e| e.to_string())?;
    if dest.exists() {
        fs::remove_dir_all(&dest).map_err(|e| format!("Close {} first, then try again. ({e})", app.name))?;
    }
    fs::rename(&staging, &dest).map_err(|e| e.to_string())?;

    report(Progress::Working("Adding to the Start menu…".into()));
    if let Some(dir) = start_menu_dir() {
        shortcut(&dir.join(format!("{}.lnk", app.name)), &app_exe(app))?;
    }
    register_files(app).map_err(|e| format!("Installed, but Windows didn't take its file types: {e}"))?;
    Ok(())
}

pub fn uninstall(app: &App) -> Result<(), String> {
    unregister_files(app);
    fs::remove_dir_all(app_dir(app)).map_err(|e| format!("Close {} first, then try again. ({e})", app.name))?;
    if let Some(dir) = start_menu_dir() {
        let _ = fs::remove_file(dir.join(format!("{}.lnk", app.name)));
    }
    Ok(())
}

pub fn open(app: &App) -> Result<(), String> {
    Command::new(app_exe(app)).current_dir(app_dir(app)).spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn package_name(app: &App) -> String {
    format!("{}-windows-x64.zip", app.id)
}

fn local_package(app: &App) -> Option<PathBuf> {
    let name = package_name(app);
    let mut dirs: Vec<PathBuf> = current_exe_dir().map(|d| d.join("packages")).into_iter().collect();
    dirs.extend(settings().packages_dir);
    dirs.into_iter().map(|d| d.join(&name)).find(|p| p.is_file())
}

/// The latest suite release: its files by name, and versions.json.
pub struct Latest {
    assets: Vec<(String, String)>,
    pub versions: std::collections::HashMap<String, String>,
}

impl Latest {
    fn url(&self, name: &str) -> Option<&str> {
        self.assets.iter().find(|(n, _)| n == name).map(|(_, u)| u.as_str())
    }
}

/// Ask GitHub for the newest Lyfe Studio release.
pub fn latest(suite: &Suite) -> Result<Latest, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", suite.releases_repo);
    let release: serde_json::Value = match http().get(&url).header("Accept", "application/vnd.github+json").call() {
        Ok(mut r) => r.body_mut().read_json().map_err(|e| e.to_string())?,
        Err(ureq::Error::StatusCode(404)) => return Err("Lyfe Studio hasn't been released yet.".into()),
        Err(e) => return Err(format!("Couldn't reach GitHub: {e}")),
    };
    let assets: Vec<(String, String)> = release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| Some((a["name"].as_str()?.to_string(), a["browser_download_url"].as_str()?.to_string())))
        .collect();
    let mut latest = Latest { assets, versions: Default::default() };
    if let Some(u) = latest.url("versions.json") {
        let text = http().get(u).call().map_err(|e| e.to_string())?.body_mut().read_to_string().map_err(|e| e.to_string())?;
        latest.versions = serde_json::from_str(&text).unwrap_or_default();
    }
    Ok(latest)
}

/// `a` is a newer version than `b` (dotted numbers: 0.23.1 > 0.9.0).
pub fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| v.trim_start_matches('v').split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    parts(a) > parts(b)
}

/// Download `name` from the release and check it against `name.sha256`.
fn fetch_asset(latest: &Latest, name: &str, label: &str, report: &dyn Fn(Progress)) -> Result<(Vec<u8>, String), String> {
    let url = latest.url(name).ok_or_else(|| format!("The latest Lyfe Studio release has no {name}."))?.to_string();
    report(Progress::Working(format!("Downloading {label}…")));
    let bytes = download(&url, report)?;
    if let Some(sum_url) = latest.url(&format!("{name}.sha256")) {
        let expected = http().get(sum_url).call().map_err(|e| e.to_string())?.body_mut().read_to_string().map_err(|e| e.to_string())?;
        let expected = expected.split_whitespace().next().unwrap_or("").to_lowercase();
        if expected != hex(&Sha256::digest(&bytes)) {
            return Err("The download didn't match its checksum, so it wasn't installed.".into());
        }
    }
    Ok((bytes, url))
}

fn fetch_package(app: &App, suite: &Suite, report: &dyn Fn(Progress)) -> Result<(Vec<u8>, String, String), String> {
    if let Some(path) = local_package(app) {
        let bytes = fs::read(&path).map_err(|e| e.to_string())?;
        let version = zip_text(&bytes, "version.txt").unwrap_or_else(|| "local".into());
        return Ok((bytes, version.trim().to_string(), path.display().to_string()));
    }
    report(Progress::Working("Checking for the latest version…".into()));
    let latest = latest(suite)?;
    let (bytes, url) = fetch_asset(&latest, &package_name(app), &app.name, report)?;
    let version = zip_text(&bytes, "version.txt")
        .map(|v| v.trim().to_string())
        .or_else(|| latest.versions.get(&app.id).cloned())
        .unwrap_or_default();
    Ok((bytes, version, url))
}

/// Replace this launcher with the newest LyfeStudioSetup.exe. Windows lets a running program be
/// renamed, so the old one steps aside as `.old` (deleted on the next start).
pub fn update_launcher(suite: &Suite, report: &dyn Fn(Progress)) -> Result<PathBuf, String> {
    let latest = latest(suite)?;
    let (bytes, _) = fetch_asset(&latest, "LyfeStudioSetup.exe", "Lyfe Studio", report)?;
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let new = me.with_extension("new");
    let old = me.with_extension("old");
    fs::write(&new, &bytes).map_err(|e| format!("Couldn't save the update: {e}"))?;
    let _ = fs::remove_file(&old);
    fs::rename(&me, &old).map_err(|e| format!("Couldn't replace Lyfe Studio: {e}"))?;
    if let Err(e) = fs::rename(&new, &me) {
        let _ = fs::rename(&old, &me);
        return Err(format!("Couldn't replace Lyfe Studio: {e}"));
    }
    Ok(me)
}

/// Remove what a previous self-update left behind.
pub fn clean_old_launcher() {
    if let Ok(me) = std::env::current_exe() {
        let _ = fs::remove_file(me.with_extension("old"));
    }
}

/// The app that opens files like `path`, by extension.
pub fn app_for_file<'a>(apps: &'a [App], path: &Path) -> Option<&'a App> {
    let ext = format!(".{}", path.extension()?.to_str()?.to_lowercase());
    apps.iter().find(|a| a.extensions.iter().any(|e| *e == ext))
}

pub fn open_file(app: &App, path: &Path) -> Result<(), String> {
    Command::new(app_exe(app)).arg(path).current_dir(app_dir(app)).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Tell Windows this app can open its file types, so it's listed under "Open with" and in
/// Settings > Default apps. It never takes the default from another program: Windows only lets
/// the user choose that. Per-user (HKCU), so no admin rights are needed.
#[cfg(windows)]
pub fn register_files(app: &App) -> std::io::Result<()> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    if app.extensions.is_empty() {
        return Ok(());
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let exe = app_exe(app).display().to_string();
    let command = format!("\"{exe}\" \"%1\"");
    let prog_id = format!("LyfeStudio.{}", app.id);

    let (prog, _) = hkcu.create_subkey(format!(r"Software\Classes\{prog_id}"))?;
    prog.set_value("", &format!("{} ({})", app.file_kind, app.name))?;
    prog.create_subkey("DefaultIcon")?.0.set_value("", &format!("\"{exe}\",0"))?;
    prog.create_subkey(r"shell\open\command")?.0.set_value("", &command)?;

    let exe_name = app_exe(app).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    if exe_name != format!("{}.exe", app.upstream) {
        // Renamed program: drop the entry the old name left.
        let _ = hkcu.delete_subkey_all(format!(r"Software\Classes\Applications\{}.exe", app.upstream));
    }
    let (application, _) = hkcu.create_subkey(format!(r"Software\Classes\Applications\{exe_name}"))?;
    application.set_value("FriendlyAppName", &app.name)?;
    application.create_subkey(r"shell\open\command")?.0.set_value("", &command)?;
    let (types, _) = application.create_subkey("SupportedTypes")?;

    let caps_path = format!(r"Software\Lyfe Studio\{}\Capabilities", app.id);
    let (caps, _) = hkcu.create_subkey(&caps_path)?;
    caps.set_value("ApplicationName", &app.name)?;
    caps.set_value("ApplicationDescription", &app.tagline)?;
    let (assoc, _) = caps.create_subkey("FileAssociations")?;

    for ext in &app.extensions {
        hkcu.create_subkey(format!(r"Software\Classes\{ext}\OpenWithProgids"))?.0.set_value(&prog_id, &"")?;
        types.set_value(ext, &"")?;
        assoc.set_value(ext, &prog_id)?;
    }
    hkcu.create_subkey(r"Software\RegisteredApplications")?.0.set_value(&app.name, &caps_path)?;
    notify_shell();
    Ok(())
}

#[cfg(windows)]
pub fn unregister_files(app: &App) {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_ALL_ACCESS};
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let prog_id = format!("LyfeStudio.{}", app.id);
    let _ = hkcu.delete_subkey_all(format!(r"Software\Classes\{prog_id}"));
    for stem in [&app.exe, &app.upstream] {
        let _ = hkcu.delete_subkey_all(format!(r"Software\Classes\Applications\{stem}.exe"));
    }
    let _ = hkcu.delete_subkey_all(format!(r"Software\Lyfe Studio\{}", app.id));
    if let Ok(k) = hkcu.open_subkey_with_flags(r"Software\RegisteredApplications", KEY_ALL_ACCESS) {
        let _ = k.delete_value(&app.name);
    }
    for ext in &app.extensions {
        if let Ok(k) = hkcu.open_subkey_with_flags(format!(r"Software\Classes\{ext}\OpenWithProgids"), KEY_ALL_ACCESS) {
            let _ = k.delete_value(&prog_id);
        }
    }
    notify_shell();
}

#[cfg(not(windows))]
pub fn register_files(_: &App) -> std::io::Result<()> {
    Ok(())
}

#[cfg(not(windows))]
pub fn unregister_files(_: &App) {}

/// Ask Explorer to reload file associations (SHChangeNotify with SHCNE_ASSOCCHANGED).
#[cfg(windows)]
fn notify_shell() {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHChangeNotify(event: i32, flags: u32, item1: *const core::ffi::c_void, item2: *const core::ffi::c_void);
    }
    // SAFETY: documented Win32 call; SHCNE_ASSOCCHANGED takes null items.
    // SHCNF_IDLIST | SHCNF_FLUSHNOWAIT: don't wait for every window to answer.
    unsafe { SHChangeNotify(0x0800_0000, 0x2000, std::ptr::null(), std::ptr::null()) };
}

fn http() -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent(concat!("lyfe-studio/", env!("CARGO_PKG_VERSION")))
        .timeout_global(Some(std::time::Duration::from_secs(600)))
        .http_status_as_error(true)
        .build()
        .into()
}

fn download(url: &str, report: &dyn Fn(Progress)) -> Result<Vec<u8>, String> {
    let mut resp = http().get(url).call().map_err(|e| format!("Download failed: {e}"))?;
    let total: Option<u64> = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok());
    let mut reader = resp.body_mut().with_config().limit(2 << 30).reader();
    let mut out = Vec::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut last = 0;
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Download failed: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        let mb = out.len() / (1 << 20);
        if mb != last {
            last = mb;
            report(Progress::Working(match total {
                Some(t) => format!("Downloading… {mb} of {} MB", t / (1 << 20)),
                None => format!("Downloading… {mb} MB"),
            }));
        }
    }
    Ok(out)
}

fn zip_text(bytes: &[u8], name: &str) -> Option<String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let mut f = archive.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

fn unzip(bytes: &[u8], dest: &Path) -> Result<(), String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("Not a zip package: {e}"))?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        // enclosed_name refuses `..` and absolute paths, so a package can't write outside dest.
        let Some(rel) = entry.enclosed_name() else { return Err("The package has an unsafe file path.".into()) };
        let out = dest.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut file = fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A Windows shortcut, written by PowerShell's WScript.Shell (paths passed as environment
/// variables, so nothing in them is ever parsed as script).
fn shortcut(lnk: &Path, target: &Path) -> Result<(), String> {
    if let Some(parent) = lnk.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let script = "$s = (New-Object -ComObject WScript.Shell).CreateShortcut($env:LS_LNK); \
                  $s.TargetPath = $env:LS_TARGET; $s.WorkingDirectory = $env:LS_DIR; $s.Save()";
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .env("LS_LNK", lnk)
        .env("LS_TARGET", target)
        .env("LS_DIR", target.parent().unwrap_or(Path::new(".")));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let status = cmd.status().map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err(format!("Couldn't create the shortcut {}", lnk.display())) }
}
