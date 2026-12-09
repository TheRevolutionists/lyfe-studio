//! The license agreement people accept before using Lyfe Studio. Acceptance is saved next to the
//! installed apps; bumping `VERSION` (when the Terms change) asks everyone to agree again.

use std::path::PathBuf;

/// Matches `TERMS_VERSION` on lyfesynch.com.
pub const VERSION: &str = "2026-12-09";
pub const COMPANY: &str = "Lyfe Synch LLC";
pub const TERMS_URL: &str = "https://lyfesynch.com/terms";
pub const PRIVACY_URL: &str = "https://lyfesynch.com/privacy";

/// The three boxes, in order. All must be ticked.
pub const BOXES: [&str; 3] = [
    "I am 18 years of age or older.",
    "I have read and agree to the Lyfe Synch Terms of Service, including binding individual arbitration and the waiver of class actions, and the Privacy Policy.",
    "I understand Lyfe Studio and its apps are provided \"as is\", that I should back up my files and projects, and that I use this software at my own risk.",
];

fn file() -> PathBuf {
    crate::install::root().join("agreement.txt")
}

/// True when this PC already agreed to the current version.
pub fn accepted() -> bool {
    std::fs::read_to_string(file()).is_ok_and(|s| s.lines().next() == Some(VERSION))
}

/// Records acceptance: the version, then when it happened (seconds since 1970).
pub fn accept() -> std::io::Result<()> {
    let path = file();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    std::fs::write(path, format!("{VERSION}\naccepted_at={secs}\n"))
}
