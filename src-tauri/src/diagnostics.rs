//! Rotating, redacted diagnostics the user can export (plan 0.6.0 hardening).
//!
//! Only fixed text is ever written: a category and a message chosen from the
//! `&'static str` constants in this app. No tokens, URLs, prompts, notification
//! subjects, file names, document contents or organisation names, so nothing a
//! caller passes at run time can reach the file. The log is capped at `MAX_BYTES`
//! and rotated once, so at most two files exist.
//! **Help › Export Diagnostics…** writes a summary plus both files to a place the
//! user chooses, and shows it in Finder, so it can be read before it is shared.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager};

const MAX_BYTES: u64 = 256 * 1024;
const CURRENT: &str = "diagnostics.log";
const PREVIOUS: &str = "diagnostics.1.log";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Auth,
    Notifications,
    Downloads,
    Updates,
}

impl Category {
    fn name(self) -> &'static str {
        match self {
            Self::Auth => "auth",
            Self::Notifications => "notifications",
            Self::Downloads => "downloads",
            Self::Updates => "updates",
        }
    }
}

static DIR: OnceLock<PathBuf> = OnceLock::new();
static WRITE: Mutex<()> = Mutex::new(());

/// Where the log lives; set once at launch. Until then, records are dropped.
pub fn install(app: &AppHandle) {
    if let Ok(dir) = app.path().app_log_dir() {
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = DIR.set(dir);
        }
    }
}

/// Appends one line. Best effort: a failure is never reported or retried.
pub fn record(category: Category, message: &'static str) {
    let Some(dir) = DIR.get() else {
        return;
    };
    let _guard = WRITE.lock();
    let _ = append(dir, &line(chrono::Utc::now(), category, message));
}

fn line(at: chrono::DateTime<chrono::Utc>, category: Category, message: &'static str) -> String {
    format!(
        "{} {} {}\n",
        at.format("%Y-%m-%dT%H:%M:%SZ"),
        category.name(),
        message
    )
}

fn append(dir: &Path, line: &str) -> std::io::Result<()> {
    let current = dir.join(CURRENT);
    if std::fs::metadata(&current).is_ok_and(|m| m.len() + line.len() as u64 > MAX_BYTES) {
        std::fs::rename(&current, dir.join(PREVIOUS))?;
    }
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(current)?
        .write_all(line.as_bytes())
}

/// The exported text: counts and versions only, then the older and newer log.
fn report(dir: Option<&Path>, header: &[(&str, String)]) -> String {
    let mut text = String::from("MoodBuro diagnostics\n");
    for (key, value) in header {
        text.push_str(&format!("{key}: {value}\n"));
    }
    for name in [PREVIOUS, CURRENT] {
        let content = dir
            .and_then(|dir| std::fs::read_to_string(dir.join(name)).ok())
            .unwrap_or_default();
        text.push_str(&format!("\n--- {name} ---\n{content}"));
    }
    text
}

fn header(app: &AppHandle) -> Vec<(&'static str, String)> {
    let state = app.state::<crate::AppState>();
    let organisations = state
        .store
        .lock()
        .ok()
        .and_then(|store| store.sites().ok())
        .map_or(0, |sites| sites.len());
    let permission = match crate::notification_permission::current() {
        crate::notification_permission::Permission::On => "on",
        crate::notification_permission::Permission::Off => "off",
        crate::notification_permission::Permission::Unknown => "unknown",
    };
    vec![
        ("Version", app.package_info().version.to_string()),
        (
            "System",
            format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        ),
        ("Organisations", organisations.to_string()),
        ("Notification permission", permission.to_owned()),
    ]
}

/// Asks where to save, writes the report and shows it in Finder.
pub fn export(app: &AppHandle) {
    use tauri_plugin_dialog::DialogExt;
    let text = report(DIR.get().map(PathBuf::as_path), &header(app));
    let handle = app.clone();
    app.dialog()
        .file()
        .set_file_name("MoodBuro Diagnostics.txt")
        .add_filter("Text", &["txt"])
        .save_file(move |path| {
            let Some(path) = path.and_then(|p| p.into_path().ok()) else {
                return;
            };
            let result = std::fs::write(&path, text)
                .map_err(|_| "Could not save the diagnostics file.".to_owned())
                .and_then(|()| {
                    use tauri_plugin_opener::OpenerExt;
                    handle
                        .opener()
                        .reveal_item_in_dir(&path)
                        .map_err(|_| "Could not show the diagnostics file.".to_owned())
                });
            if let Err(error) = result {
                crate::tray::show(&handle);
                let _ = handle.emit_to("shell", "shell://error", error);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("moodburo-diag-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn lines_hold_only_time_category_and_fixed_text() {
        let at = chrono::DateTime::from_timestamp(0, 0).unwrap();
        assert_eq!(
            line(at, Category::Notifications, "check failed: offline"),
            "1970-01-01T00:00:00Z notifications check failed: offline\n"
        );
    }

    #[test]
    fn the_log_rotates_once_and_stays_bounded() {
        let dir = temp();
        let entry = line(
            chrono::Utc::now(),
            Category::Auth,
            "sign-in window requested",
        );
        let lines = (MAX_BYTES as usize / entry.len()) * 3;
        for _ in 0..lines {
            append(&dir, &entry).unwrap();
        }
        let current = std::fs::metadata(dir.join(CURRENT)).unwrap().len();
        let previous = std::fs::metadata(dir.join(PREVIOUS)).unwrap().len();
        assert!(current <= MAX_BYTES && previous <= MAX_BYTES);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_report_lists_the_header_then_older_and_newer_logs() {
        let dir = temp();
        std::fs::write(dir.join(PREVIOUS), "old\n").unwrap();
        std::fs::write(dir.join(CURRENT), "new\n").unwrap();
        let text = report(Some(&dir), &[("Organisations", "2".into())]);
        assert!(text.starts_with("MoodBuro diagnostics\nOrganisations: 2\n"));
        let old = text.find("old").unwrap();
        assert!(old < text.find("new").unwrap());
        // No log yet: the report still has its sections.
        assert!(report(None, &[]).contains("--- diagnostics.log ---"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
