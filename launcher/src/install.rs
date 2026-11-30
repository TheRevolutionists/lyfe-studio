//! Where the apps live and how they get there.
//!
//! Layout under `%LOCALAPPDATA%\Programs\Lyfe Studio`:
//!   Lyfe Studio.exe          this launcher, once installed
//!   apps\<id>\               one folder per app: its exe, licence files, install.json
//!   settings.json            where the bundled packages folder was (for offline installs)
//!
//! A package is `<id>-windows-x64.zip` holding the app's files at the top level. It comes from,
//! in order: a `packages` folder next to the launcher (the offline bundle), the packages folder
//! remembered when the launcher was installed, or the latest GitHub release of `<owner>/<id>`.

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
    app_dir(app).join(format!("{}.exe", app.upstream))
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
    serde_json::from_str(&text).ok()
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
    let exe_name = format!("{}.exe", app.upstream);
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
    Ok(())
}

pub fn uninstall(app: &App) -> Result<(), String> {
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

fn fetch_package(app: &App, suite: &Suite, report: &dyn Fn(Progress)) -> Result<(Vec<u8>, String, String), String> {
    if let Some(path) = local_package(app) {
        let bytes = fs::read(&path).map_err(|e| e.to_string())?;
        let version = zip_text(&bytes, "version.txt").unwrap_or_else(|| "local".into());
        return Ok((bytes, version.trim().to_string(), path.display().to_string()));
    }

    let repo = format!("{}/{}", suite.owner(), app.id);
    report(Progress::Working(format!("Checking {repo} for a release…")));
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let release: serde_json::Value = match http().get(&url).header("Accept", "application/vnd.github+json").call() {
        Ok(mut r) => r.body_mut().read_json().map_err(|e| e.to_string())?,
        Err(ureq::Error::StatusCode(404)) => {
            return Err(format!("{} hasn't been released yet. (No release at github.com/{repo}.)", app.name));
        }
        Err(e) => return Err(format!("Couldn't reach GitHub: {e}")),
    };
    let tag = release["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    let assets = release["assets"].as_array().cloned().unwrap_or_default();
    let name = package_name(app);
    let find = |n: &str| assets.iter().find(|a| a["name"].as_str() == Some(n)).and_then(|a| a["browser_download_url"].as_str()).map(str::to_string);
    let zip_url = find(&name).ok_or_else(|| format!("The latest {} release has no {name}.", app.name))?;
    let sum_url = find(&format!("{name}.sha256"));

    report(Progress::Working(format!("Downloading {} {tag}…", app.name)));
    let bytes = download(&zip_url, report)?;
    if let Some(sum_url) = sum_url {
        let expected = http().get(&sum_url).call().map_err(|e| e.to_string())?.body_mut().read_to_string().map_err(|e| e.to_string())?;
        let expected = expected.split_whitespace().next().unwrap_or("").to_lowercase();
        let actual = hex(&Sha256::digest(&bytes));
        if expected != actual {
            return Err("The download didn't match its checksum, so it wasn't installed.".into());
        }
    }
    Ok((bytes, tag, zip_url))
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
