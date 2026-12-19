//! WebKit owns the authenticated transfer. Rust selects its staging destination,
//! remembers macOS's missing completion path, and publishes without overwriting.
use crate::AppState;
use md_os::downloads as policy;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
use tauri::{webview::DownloadEvent, AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// Shell-only transfer status: no source URL, destination path or credentials.
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Feedback {
    id: String,
    site_id: String,
    user_id: i64,
    filename: String,
    state: &'static str,
}

pub type Transfers = HashMap<(String, String), Transfer>;
#[derive(Clone)]
pub struct Transfer {
    origin: Option<Origin>,
    source: String,
    cancelled: bool,
    ambiguous: bool,
    finished: bool,
    user_id: i64,
    id: String,
    staged: PathBuf,
    folder: PathBuf,
    filename: String,
    /// Started by the "save and open" preference for a PDF or image.
    open_after: bool,
}
fn active_source(transfers: &Transfers, site: &str, user: i64, source: &str) -> bool {
    transfers.iter().any(|((owner, _), t)| {
        owner == site && t.user_id == user && !t.finished && t.source == source
    })
}
fn finish_transfer(
    transfers: &mut Transfers,
    key: &(String, String),
    success: bool,
) -> Option<Transfer> {
    let transfer = transfers.get_mut(key)?;
    // Native attempts have unique keys. A late callback cannot match a retry.
    if transfer.origin.is_some() {
        return transfers.remove(key);
    }
    if transfer.cancelled {
        if transfer.finished {
            return None;
        }
        transfer.ambiguous = true;
        transfer.finished = true;
        return Some(transfer.clone());
    }
    if transfer.ambiguous {
        if !success || transfer.finished {
            return None;
        }
        transfer.finished = true;
        // Retain a tombstone: a late failure from the rejected request cannot
        // be mistaken for a subsequent transfer of the same URL.
        Some(transfer.clone())
    } else {
        transfers.remove(key)
    }
}
pub(crate) fn folder(
    app: &AppHandle,
    site: &md_store::Site,
    course: Option<&md_store::Course>,
) -> Result<PathBuf, String> {
    let root = app
        .path()
        .home_dir()
        .map_err(|_| "Download folder unavailable.")?
        .join("Moodle");
    policy::directory(&root).map_err(|_| "Download folder unavailable.")?;
    let id = uuid::Uuid::parse_str(&site.id).map_err(|_| "Invalid site identifier.")?;
    let site_dir = root.join(format!("{}-{}", policy::safe_name(&site.name), id));
    policy::directory(&site_dir).map_err(|_| "Download folder unavailable.")?;
    let folder = site_dir.join(match course {
        Some(course) => format!(
            "{}-{}",
            policy::safe_name(if course.short_name.is_empty() {
                &course.name
            } else {
                &course.short_name
            }),
            course.id
        ),
        None => "Downloads".into(),
    });
    policy::directory(&folder).map_err(|_| "Download folder unavailable.")?;
    Ok(folder)
}
struct Staged {
    identity: String,
    hash: Option<String>,
}
impl Staged {
    /// Hash the private payload on the worker before taking the account lock.
    fn read(root: &Path, path: &Path) -> Option<Self> {
        md_os::offline::managed_path(root, path).ok()?;
        let identity = crate::publication::identity(path).ok()?;
        let hash = md_os::offline::hash(path).ok();
        Some(Self { identity, hash })
    }
}
/// Completion and lookup share the account lock with offline publication/removal.
fn complete(
    store: &md_store::Store,
    root: &Path,
    site: &str,
    transfer: &Transfer,
    staged: Staged,
) -> Option<PathBuf> {
    let item = store.download(&transfer.id).ok()??;
    if item.site_id != site
        || !store
            .sites()
            .ok()?
            .iter()
            .any(|s| s.id == site && s.user_id == transfer.user_id)
    {
        return None;
    }
    md_os::offline::managed_path(root, &transfer.staged).ok()?;
    if crate::publication::identity(&transfer.staged).ok()? != staged.identity {
        return None;
    }
    let hash = staged.hash;
    let reused = hash.as_ref().and_then(|hash| {
        let files = store
            .shared_files(&md_store::FileIdentity {
                site,
                user: transfer.user_id,
                course: item.course_id?,
                filename: &transfer.filename,
                sha256: hash,
            })
            .ok()?;
        md_os::offline::reusable(root, &files, hash)
    });
    let published_new = reused.is_none();
    let path = if let Some(path) = reused {
        store
            .download_finish(&transfer.id, &path.to_string_lossy(), "complete")
            .ok()?;
        if let Some(hash) = hash {
            let _ = store.fingerprint_download(&transfer.id, transfer.user_id, &hash);
        }
        path
    } else {
        let path = crate::publication::Intent {
            store,
            site,
            user: transfer.user_id,
            id: &transfer.id,
            hash: hash.as_deref(),
            copy: None,
        }
        .publish(&transfer.staged, &transfer.folder, &transfer.filename)
        .ok()?;
        if store.index_publication(&transfer.id).is_err() {
            crate::diagnostics::record(
                crate::diagnostics::Category::Downloads,
                "saved file awaiting index recovery",
            );
            return None;
        }
        path
    };
    if let Some(site) = store
        .sites()
        .unwrap_or_default()
        .into_iter()
        .find(|s| s.id == item.site_id)
    {
        if let Ok(base) = md_moodle::normalize_site(&site.wwwroot) {
            let source = match item.course_id {
                Some(id) => md_moodle::page_url(&base, md_moodle::Page::Course(id)).ok(),
                None => base.join("my/").ok(),
            };
            if let Some(source) = source {
                let metadata = if published_new {
                    Some(md_os::metadata::annotate(
                        &path,
                        source.as_str(),
                        item.course_name.as_deref(),
                    ))
                } else {
                    None
                };
                if let Ok(file) = std::fs::metadata(&path) {
                    let _ = store.save_download_details(
                        &transfer.id,
                        transfer.user_id,
                        &md_store::DownloadDetails {
                            bytes: file.len(),
                            source_page: source.to_string(),
                            metadata_applied: metadata,
                        },
                    );
                }
            }
        }
    }
    Some(path)
}
fn changed(app: &AppHandle) {
    let _ = app.emit_to("shell", "downloads://changed", ());
    let _ = crate::tray::refresh(app, &crate::notifications::statuses(app));
}
#[derive(Clone)]
pub struct Origin {
    pub token: String,
    pub label: String,
    pub open_after: bool,
}
impl Origin {
    pub fn new(label: &str, open_after: bool) -> Self {
        Self {
            token: uuid::Uuid::new_v4().to_string(),
            label: label.into(),
            open_after,
        }
    }
    pub(crate) fn popup(&self) -> Option<String> {
        self.label
            .starts_with("popup-")
            .then(|| format!("chrome-{}", self.label))
    }
}
pub fn report_error(app: &AppHandle, origin: Option<&Origin>, error: &str) {
    let target = origin
        .and_then(Origin::popup)
        .filter(|label| app.get_webview(label).is_some())
        .unwrap_or_else(|| "shell".into());
    let _ = app.emit_to(&target, "shell://error", error);
}
fn feedback(app: &AppHandle, origin: Option<&Origin>, value: Feedback) {
    if let Some(target) = origin.and_then(Origin::popup) {
        let _ = app.emit_to(&target, "downloads://feedback", &value);
    }
    let _ = app.emit_to("shell", "downloads://feedback", value);
}
pub fn handle_for_user(
    app: &AppHandle,
    site_id: &str,
    event: DownloadEvent<'_>,
    expected_user: Option<i64>,
) -> bool {
    handle_attempt(app, site_id, event, expected_user, None)
}
pub fn handle_attempt(
    app: &AppHandle,
    site_id: &str,
    event: DownloadEvent<'_>,
    expected_user: Option<i64>,
    origin: Option<&Origin>,
) -> bool {
    let key_for = |url: &url::Url| {
        (
            site_id.to_owned(),
            origin
                .map(|o| o.token.clone())
                .unwrap_or_else(|| url.to_string()),
        )
    };
    match event {
        DownloadEvent::Requested { url, destination } => {
            let result = (|| -> Result<Feedback, String> {
                let state = app.state::<AppState>();
                let mut transfers = state
                    .downloads
                    .lock()
                    .map_err(|_| "Download unavailable.")?;
                let open_after = origin.is_some_and(|o| o.open_after);
                let key = key_for(&url);
                let site = state
                    .store
                    .lock()
                    .map_err(|_| "Site storage unavailable.")?
                    .sites()
                    .map_err(|_| "Could not read sites.")?
                    .into_iter()
                    .find(|s| s.id == site_id)
                    .ok_or("Unknown site.")?;
                if expected_user.is_some_and(|user| user != site.user_id) {
                    return Err("This download is unavailable.".into());
                }
                let base = md_moodle::normalize_site(&site.wwwroot).map_err(|e| e.to_string())?;
                if md_moodle::navigation(&base, &url) != md_moodle::Navigation::Allow {
                    return Err("This download is outside the organisation’s secure site.".into());
                }
                if let Some(transfer) = transfers.get_mut(&key) {
                    transfer.ambiguous = true;
                    return Err("This file was requested twice. Restart MoodBuro before downloading it again.".into());
                }
                if active_source(&transfers, site_id, site.user_id, url.as_str())
                    || transfers.values().filter(|t| !t.finished).count() >= 10
                {
                    return Err(
                        "This file is already downloading or the download queue is full.".into(),
                    );
                }
                let course = md_moodle::file_context(&base, &url).and_then(|context| {
                    state
                        .store
                        .lock()
                        .ok()?
                        .course_for_context(site_id, context)
                        .ok()
                        .flatten()
                });
                let folder = folder(app, &site, course.as_ref())?;
                let staging = folder.join(".moodburo-staging");
                policy::directory(&staging).map_err(|_| "Download folder unavailable.")?;
                let id = uuid::Uuid::new_v4().to_string();
                let private = staging.join(&id);
                std::fs::create_dir(&private).map_err(|_| "Download folder unavailable.")?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(&private, std::fs::Permissions::from_mode(0o700))
                        .map_err(|_| "Download folder unavailable.")?;
                }
                let filename = policy::safe_name(
                    destination
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("download"),
                );
                let staged = private.join(&filename);
                let item = md_store::Download {
                    id: id.clone(),
                    site_id: site_id.into(),
                    filename: filename.clone(),
                    local_path: staged.to_string_lossy().into_owned(),
                    state: "downloading".into(),
                    course_id: course.as_ref().map(|c| c.id),
                    course_name: course.map(|c| c.name),
                    started_at: std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs() as i64,
                };
                if state
                    .store
                    .lock()
                    .map_err(|_| "Site storage unavailable.")?
                    .download_insert_for_user(&item, site.user_id)
                    .is_err()
                {
                    let _ = std::fs::remove_dir(&private);
                    return Err("Could not save download history.".into());
                }
                *destination = staged.clone();
                transfers.insert(
                    key,
                    Transfer {
                        origin: origin.cloned(),
                        source: url.to_string(),
                        id: id.clone(),
                        staged,
                        folder,
                        filename: filename.clone(),
                        cancelled: false,
                        ambiguous: false,
                        finished: false,
                        user_id: site.user_id,
                        open_after,
                    },
                );
                Ok(Feedback {
                    id,
                    site_id: site_id.into(),
                    user_id: site.user_id,
                    filename,
                    state: "downloading",
                })
            })();
            match result {
                Ok(value) => {
                    feedback(app, origin, value);
                }
                Err(error) => {
                    report_error(app, origin, &error);
                    return false;
                }
            }
            changed(app);
            true
        }
        DownloadEvent::Finished { url, success, .. } => {
            let state = app.state::<AppState>();
            let key = key_for(&url);
            let transfer = {
                let mut transfers = state.downloads.lock().expect("downloads");
                if let Some(item) = transfers
                    .get(&key)
                    .filter(|item| item.ambiguous && !item.finished && !success)
                {
                    // A rejected duplicate may emit a failure while the original
                    // is still writing. Keep its reservation and never publish on failure.
                    let _ = state.store.lock().expect("store").download_finish(
                        &item.id,
                        &item.staged.to_string_lossy(),
                        "failed",
                    );
                }
                finish_transfer(&mut transfers, &key, success)
            };
            changed(app);
            if let Some(transfer) = transfer {
                let handle = app.clone();
                let site = site_id.to_owned();
                tauri::async_runtime::spawn_blocking(move || {
                    finished(&handle, &site, transfer, success)
                });
            }
            true
        }
        _ => false,
    }
}

// Hashing completed payloads can be substantial. Keep it off WebKit's callback thread.
fn finished(app: &AppHandle, site_id: &str, transfer: Transfer, success: bool) {
    let state = app.state::<AppState>();
    // Account removal deletes its rows; never recreate them from a late callback.
    let prepared = if success && !transfer.cancelled {
        app.path().home_dir().ok().and_then(|home| {
            let root = home.join("Moodle");
            Staged::read(&root, &transfer.staged).map(|staged| (root, staged))
        })
    } else {
        None
    };
    let (saved, completed, pending) = {
        let store = state.store.lock().expect("store");
        let saved = store
            .sites()
            .unwrap_or_default()
            .iter()
            .any(|s| s.id == site_id && s.user_id == transfer.user_id);
        let completed = prepared
            .filter(|_| saved)
            .and_then(|(root, staged)| complete(&store, &root, site_id, &transfer, staged));
        let pending = completed.is_none() && store.awaiting_index(&transfer.id).unwrap_or(false);
        if completed.is_none() && !pending {
            crate::diagnostics::record(
                crate::diagnostics::Category::Downloads,
                if transfer.cancelled {
                    "transfer cancelled"
                } else {
                    "transfer failed or could not be published"
                },
            );
            let _ = store.download_finish(
                &transfer.id,
                &transfer.staged.to_string_lossy(),
                if transfer.cancelled {
                    "cancelled"
                } else {
                    "failed"
                },
            );
        }
        (saved, completed, pending)
    };
    let _ = std::fs::remove_file(&transfer.staged);
    if let Some(parent) = transfer.staged.parent() {
        let _ = std::fs::remove_dir(parent);
    }
    // The preference covers PDFs and images only. The path is revalidated and
    // the risky-type gate still applies, so nothing else ever opens by itself.
    if completed.is_some() && transfer.open_after && saved {
        if let Ok(path) = self::path(app, &transfer.id, false, true) {
            if policy::opens_after_save(&path) {
                use tauri_plugin_opener::OpenerExt;
                let _ = app.opener().open_path(path.to_string_lossy(), None::<&str>);
            }
        }
    }
    if saved {
        let filename = completed
            .as_deref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or(&transfer.filename)
            .to_owned();
        feedback(
            app,
            transfer.origin.as_ref(),
            Feedback {
                id: transfer.id.clone(),
                site_id: site_id.into(),
                user_id: transfer.user_id,
                filename,
                state: if pending {
                    "unindexed"
                } else if completed.is_some() {
                    "complete"
                } else if transfer.cancelled {
                    "cancelled"
                } else {
                    "failed"
                },
            },
        );
        if transfer.cancelled {
            changed(app);
            return;
        }
        let fr = crate::menus::french(app);
        let body = if pending {
            if fr {
                "Fichier enregistré. MoodBuro réessaiera de l’indexer au démarrage."
            } else {
                "File saved. MoodBuro will retry indexing at launch."
            }
        } else {
            match (completed.is_some(), fr) {
                (true, false) => "Download complete.",
                (true, true) => "Téléchargement terminé.",
                (false, false) => "Download failed. Please try again from Moodle.",
                (false, true) => "Échec du téléchargement. Réessayez depuis Moodle.",
            }
        };
        let mut notification = app
            .notification()
            .builder()
            .title("MoodBuro")
            .body(body)
            .extra("kind", "download")
            .extra("downloadId", &transfer.id);
        if completed.is_some() {
            use tauri_plugin_notification::{Action, ActionType};
            let category = if fr { "download-fr" } else { "download-en" };
            let _ = app
                .notification()
                .register_action_types(vec![ActionType::builder(category)
                    .actions(vec![
                        Action::builder("download-open", if fr { "Ouvrir" } else { "Open" })
                            .foreground(true)
                            .build(),
                        Action::builder(
                            "download-reveal",
                            if fr {
                                "Afficher dans le Finder"
                            } else {
                                "Show in Finder"
                            },
                        )
                        .foreground(true)
                        .build(),
                    ])
                    .build()]);
            notification = notification.action_type_id(category);
        }
        let _ = notification.show();
    }
    changed(app);
}

pub(crate) fn live_info(app: &AppHandle, site: &str, source: &str) -> Option<(String, i64)> {
    app.state::<AppState>()
        .downloads
        .lock()
        .ok()?
        .get(&(site.into(), source.into()))
        .filter(|t| !t.finished)
        .map(|t| (t.id.clone(), t.user_id))
}
pub async fn cancel(app: &AppHandle, id: &str) -> Result<(), String> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, id);
        Err("This download cannot be cancelled here. Return to Moodle.".into())
    }
    #[cfg(target_os = "macos")]
    {
        let state = app.state::<AppState>();
        let key = {
            let mut transfers = state
                .downloads
                .lock()
                .map_err(|_| "Download unavailable.")?;
            let (key, transfer) = transfers
                .iter_mut()
                .find(|(_, t)| t.id == id && !t.finished)
                .ok_or("This download is no longer running.")?;
            transfer.cancelled = true;
            key.clone()
        };
        if let Err(error) = crate::download_control::cancel(app, key.0.clone(), key.1.clone()).await
        {
            if let Ok(mut transfers) = state.downloads.lock() {
                if let Some(t) = transfers.get_mut(&key).filter(|t| t.id == id) {
                    t.cancelled = false;
                }
            }
            return Err(error);
        }
        let transfer = {
            let mut transfers = state
                .downloads
                .lock()
                .map_err(|_| "Download unavailable.")?;
            if transfers.get(&key).is_some_and(|t| t.id == id) {
                finish_transfer(&mut transfers, &key, true)
            } else {
                None
            }
        };
        if let Some(transfer) = transfer {
            let app = app.clone();
            let site = key.0;
            tauri::async_runtime::spawn_blocking(move || finished(&app, &site, transfer, false));
        }
        Ok(())
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    #[serde(flatten)]
    item: md_store::Download,
    needs_confirmation: bool,
    can_preview: bool,
    bytes: Option<u64>,
    metadata_applied: Option<bool>,
}
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    items: Vec<Summary>,
    total: u64,
}
pub const PAGE_SIZE: u32 = 25;
pub fn page(
    app: &AppHandle,
    query: &str,
    site_id: Option<&str>,
    state: Option<&str>,
    offset: u32,
    course_id: Option<i64>,
) -> Result<Page, String> {
    if !matches!(
        state,
        None | Some("downloading" | "complete" | "failed" | "cancelled" | "removed")
    ) || query.len() > 256
    {
        return Err("Unknown download filter.".into());
    }
    let filter = md_store::DownloadFilter {
        query,
        site_id,
        state,
        course_id,
    };
    let (items, total) = app
        .state::<AppState>()
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?
        .downloads_page(&filter, offset, PAGE_SIZE)
        .map_err(|_| "Could not read download history.")?;
    Ok(Page {
        items: items
            .into_iter()
            .map(|item| {
                let details = app
                    .state::<AppState>()
                    .store
                    .lock()
                    .ok()
                    .and_then(|s| s.download_details(&item.id).ok())
                    .flatten();
                Summary {
                    bytes: details.as_ref().map(|d| d.bytes),
                    metadata_applied: details.and_then(|d| d.metadata_applied),
                    can_preview: cfg!(target_os = "macos")
                        && crate::documents::supported(&item.filename),
                    needs_confirmation: policy::needs_confirmation(Path::new(&item.filename)),
                    item,
                }
            })
            .collect(),
        total,
    })
}
/// Forgets finished history rows; the files themselves are never touched.
pub fn clear(app: &AppHandle, site_id: Option<&str>) -> Result<(), String> {
    app.state::<AppState>()
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?
        .downloads_clear(site_id)
        .map_err(|_| "Could not clear download history.")?;
    changed(app);
    Ok(())
}
/// Puts the validated path on the pasteboard from Rust; it never crosses IPC.
pub fn copy_path(app: &AppHandle, id: &str) -> Result<(), String> {
    let path = path(app, id, false, false)?;
    #[cfg(target_os = "macos")]
    {
        use std::io::Write;
        let failed = || "Could not copy the file path.".to_owned();
        let mut child = std::process::Command::new("/usr/bin/pbcopy")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|_| failed())?;
        child
            .stdin
            .take()
            .ok_or_else(failed)?
            .write_all(path.to_string_lossy().as_bytes())
            .map_err(|_| failed())?;
        if child.wait().map_err(|_| failed())?.success() {
            Ok(())
        } else {
            Err(failed())
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Err("Could not copy the file path.".into())
    }
}
pub fn path(app: &AppHandle, id: &str, confirmed: bool, opening: bool) -> Result<PathBuf, String> {
    let item = app
        .state::<AppState>()
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?
        .download(id)
        .map_err(|_| "Could not read download history.")?
        .filter(|d| d.state == "complete" || (!opening && d.state == "removed"))
        .ok_or("This download is unavailable.")?;
    let path = PathBuf::from(&item.local_path);
    let root = app
        .path()
        .home_dir()
        .map_err(|_| "Download folder unavailable.")?
        .join("Moodle");
    // Reject moved/replaced files and symlinks escaping the managed folder.
    if std::fs::symlink_metadata(&root)
        .map_err(|_| "This download is unavailable.")?
        .file_type()
        .is_symlink()
    {
        return Err("This download is unavailable.".into());
    }
    let root = root
        .canonicalize()
        .map_err(|_| "This download is unavailable.")?;
    let actual = path
        .canonicalize()
        .map_err(|_| "This download is unavailable.")?;
    if !actual.starts_with(root)
        || !actual.is_file()
        || std::fs::symlink_metadata(&path)
            .map_err(|_| "This download is unavailable.")?
            .file_type()
            .is_symlink()
    {
        return Err("This download is unavailable.".into());
    }
    if opening && policy::needs_confirmation(&actual) && !confirmed {
        return Err("Confirm opening this file first.".into());
    }
    Ok(actual)
}

/// Explicit reversible file cleanup, independent of history clearing.
pub fn remove_file(app: &AppHandle, id: &str, confirmed: bool) -> Result<(), String> {
    if !confirmed {
        return Err("Confirm removing this downloaded file first.".into());
    }
    let state = app.state::<AppState>();
    let store = state
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?;
    let root = app
        .path()
        .home_dir()
        .map_err(|_| "Download folder unavailable.")?
        .join("Moodle");
    archive_file(&store, &root, id, None)?;
    drop(store);
    changed(app);
    Ok(())
}

/// Take the lock separately per file, rechecking the preference and row before each move.
pub fn archive_expired(app: AppHandle) {
    tauri::async_runtime::spawn_blocking(move || {
        let Ok(home) = app.path().home_dir() else {
            return;
        };
        let root = home.join("Moodle");
        let state = app.state::<AppState>();
        let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) else {
            return;
        };
        let (days, before, ids) = {
            let Ok(store) = state.store.lock() else {
                return;
            };
            let Ok(settings) = store.settings() else {
                return;
            };
            let days = settings.retention_days;
            if days == 0 {
                return;
            }
            let before = now.as_secs() as i64 - i64::from(days) * 86400;
            (
                days,
                before,
                store.expired_downloads(before).unwrap_or_default(),
            )
        };
        let mut archived = false;
        for id in ids {
            let Ok(store) = state.store.lock() else { break };
            if store.settings().map(|s| s.retention_days).ok() != Some(days) {
                break;
            }
            archived |= archive_file(&store, &root, &id, Some(before)).is_ok();
        }
        if archived {
            changed(&app);
        }
    });
}

fn archive_file(
    store: &md_store::Store,
    root: &Path,
    id: &str,
    before: Option<i64>,
) -> Result<(), String> {
    let item = store
        .download(id)
        .map_err(|_| "Could not read download history.")?
        .filter(|d| d.state == "complete")
        .ok_or("This download is unavailable.")?;
    if let Some(before) = before {
        let site = store
            .sites()
            .map_err(|_| "Site storage unavailable.")?
            .into_iter()
            .find(|s| s.id == item.site_id)
            .ok_or("Site unavailable.")?;
        let expected = root
            .join(format!("{}-{}", policy::safe_name(&site.name), site.id))
            .join("Downloads");
        let path = Path::new(&item.local_path);
        if item.course_id.is_some()
            || item.started_at <= 0
            || item.started_at >= before
            || path.parent() != Some(expected.as_path())
            || !path.is_file()
        {
            return Err("This download is unavailable.".into());
        }
    }
    if store
        .download_file_referenced(&item.local_path, id)
        .map_err(|_| "Could not read download history.")?
    {
        return Err(
            "This file is shared with another saved copy. Keep it or manage the copies first."
                .into(),
        );
    }
    let hash = store
        .download_hash(id)
        .map_err(|_| "Could not read download history.")?
        .ok_or("Local changes cannot be checked. Remove this file in Finder.")?;
    let archive = uuid::Uuid::new_v4().to_string();
    let result = md_os::offline::remove_copy(root, Path::new(&item.local_path), &hash, &archive)
        .map_err(|_| "Could not remove this downloaded file.")?;
    if result == md_os::offline::Removal::Kept {
        return Err("This file was edited or moved. Remove it in Finder.".into());
    }
    let path = if result == md_os::offline::Removal::Archived {
        root.join(".trash").join(archive).join(
            Path::new(&item.local_path)
                .file_name()
                .ok_or("This download is unavailable.")?,
        )
    } else {
        PathBuf::from(&item.local_path)
    };
    store
        .download_finish(id, &path.to_string_lossy(), "removed")
        .map_err(|_| "Could not update download history.")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retention_archives_only_old_unmodified_unshared_loose_downloads() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let folder = root.join("Example-s/Downloads");
        std::fs::create_dir_all(&folder).unwrap();
        let store = md_store::Store::open(":memory:").unwrap();
        assert_eq!(store.settings().unwrap().retention_days, 0);
        store
            .set_preferences(md_store::Change {
                retention_days: Some(30),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(store.settings().unwrap().retention_days, 30);
        store
            .insert(&md_store::Site {
                id: "s".into(),
                name: "Example".into(),
                wwwroot: "https://example.org".into(),
                user_id: 7,
                full_name: "Test".into(),
            })
            .unwrap();
        for id in [
            "old", "edited", "course", "boundary", "missing", "shared", "alias", "unknown",
            "outside",
        ] {
            let path = match id {
                "alias" => folder.join("shared"),
                "outside" => root.join("outside"),
                _ => folder.join(id),
            };
            std::fs::write(&path, "original").unwrap();
            store
                .download_insert(&md_store::Download {
                    id: id.into(),
                    site_id: "s".into(),
                    filename: id.into(),
                    local_path: path.to_string_lossy().into_owned(),
                    state: "complete".into(),
                    started_at: if id == "boundary" { 100 } else { 1 },
                    course_id: (id == "course").then_some(4),
                    course_name: None,
                })
                .unwrap();
            if id != "unknown" {
                store
                    .fingerprint_download(id, 7, &md_os::offline::hash(&path).unwrap())
                    .unwrap();
            }
        }
        std::fs::write(folder.join("edited"), "changed").unwrap();
        std::fs::rename(folder.join("missing"), root.join("moved")).unwrap();
        let ids = store.expired_downloads(100).unwrap();
        assert_eq!(ids.len(), 6);
        for id in ids {
            assert_eq!(
                archive_file(&store, &root, &id, Some(100)).is_ok(),
                id == "old",
                "{id}"
            );
        }
        let row = store.download("old").unwrap().unwrap();
        assert_eq!(row.state, "removed");
        assert_eq!(std::fs::read_to_string(row.local_path).unwrap(), "original");
        assert!(!folder.join("old").exists());
        for id in ["edited", "course", "boundary", "shared", "unknown"] {
            assert!(folder.join(id).exists());
        }
        assert!(root.join("moved").exists() && root.join("outside").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn completed_download_reuses_verified_offline_bytes_but_preserves_local_edits() {
        let root =
            std::env::temp_dir().join(format!("moodburo-shared-download-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let existing = root.join("notes.pdf");
        let staged = root.join("payload");
        std::fs::write(&existing, b"same bytes").unwrap();
        std::fs::write(&staged, b"same bytes").unwrap();
        let store = md_store::Store::open(":memory:").unwrap();
        let mut site = md_store::Site {
            id: "s".into(),
            wwwroot: "https://example.org/".into(),
            name: "Example".into(),
            user_id: 7,
            full_name: "Learner".into(),
        };
        store.insert(&site).unwrap();
        let hash = md_os::offline::hash(&existing).unwrap();
        store
            .save_offline_copy(
                &md_store::OfflineCopy {
                    id: "c".into(),
                    site_id: "s".into(),
                    course_id: 2,
                    resource_key: "a".repeat(64),
                    module_id: 42,
                    filename: "notes.pdf".into(),
                    section_name: "Week 1".into(),
                    local_path: existing.to_string_lossy().into_owned(),
                    sha256: hash.clone(),
                    bytes: 10,
                    saved_at: 1,
                    refreshed_at: 1,
                },
                7,
            )
            .unwrap();
        let mut transfer = Transfer {
            origin: None,
            source: String::new(),
            id: "one".into(),
            staged: staged.clone(),
            folder: root.clone(),
            filename: "notes.pdf".into(),
            cancelled: false,
            ambiguous: false,
            finished: false,
            user_id: 7,
            open_after: false,
        };
        let mut row = md_store::Download {
            id: "one".into(),
            site_id: "s".into(),
            filename: "notes.pdf".into(),
            local_path: staged.to_string_lossy().into_owned(),
            state: "downloading".into(),
            started_at: 2,
            course_id: Some(2),
            course_name: None,
        };
        store.download_insert(&row).unwrap();
        assert_eq!(
            complete(
                &store,
                &root,
                "s",
                &transfer,
                Staged::read(&root, &transfer.staged).unwrap()
            )
            .unwrap(),
            existing
        );
        assert!(store
            .file_referenced(&existing.to_string_lossy(), "c")
            .unwrap());
        assert!(!root.join("notes (2).pdf").exists());
        std::fs::write(&existing, b"my edits").unwrap();
        row.id = "two".into();
        transfer.id = "two".into();
        store.download_insert(&row).unwrap();
        let published = complete(
            &store,
            &root,
            "s",
            &transfer,
            Staged::read(&root, &transfer.staged).unwrap(),
        )
        .unwrap();
        assert_ne!(published, existing);
        assert_eq!(std::fs::read(&existing).unwrap(), b"my edits");
        assert_eq!(std::fs::read(published).unwrap(), b"same bytes");
        std::fs::write(&transfer.staged, b"next").unwrap();
        site.user_id = 8;
        store.update(&site).unwrap();
        assert!(complete(
            &store,
            &root,
            "s",
            &transfer,
            Staged::read(&root, &transfer.staged).unwrap()
        )
        .is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn native_retry_ignores_late_callbacks_and_frees_capacity() {
        let mut transfers = Transfers::new();
        let url = "https://example.org/file";
        let start = |transfers: &mut Transfers| {
            let origin = Origin::new("popup-s-1", false);
            assert_eq!(origin.popup().as_deref(), Some("chrome-popup-s-1"));
            let key = ("s".to_owned(), origin.token.clone());
            transfers.insert(
                key.clone(),
                Transfer {
                    origin: Some(origin),
                    source: url.into(),
                    cancelled: false,
                    ambiguous: false,
                    finished: false,
                    user_id: 1,
                    id: "d".into(),
                    staged: "/staged".into(),
                    folder: "/folder".into(),
                    filename: "file.pdf".into(),
                    open_after: false,
                },
            );
            key
        };
        let first = start(&mut transfers);
        assert!(active_source(&transfers, "s", 1, url));
        assert!(!active_source(&transfers, "s", 2, url));
        transfers.get_mut(&first).unwrap().cancelled = true;
        assert!(
            finish_transfer(&mut transfers, &first, false)
                .unwrap()
                .cancelled
        );
        assert!(!active_source(&transfers, "s", 1, url));
        let retry = start(&mut transfers);
        assert!(finish_transfer(&mut transfers, &first, true).is_none());
        assert!(finish_transfer(&mut transfers, &retry, true).is_some());
        assert!(transfers.is_empty());
    }
    #[test]
    fn cancellation_is_terminal_and_reserves_the_url_against_late_callbacks() {
        let key = ("site".into(), "https://example.org/file".into());
        let mut transfers = Transfers::new();
        transfers.insert(
            key.clone(),
            Transfer {
                origin: None,
                source: String::new(),
                id: "one".into(),
                staged: "/staged".into(),
                folder: "/folder".into(),
                filename: "file.pdf".into(),
                cancelled: true,
                ambiguous: false,
                finished: false,
                user_id: 1,
                open_after: false,
            },
        );
        let terminal = finish_transfer(&mut transfers, &key, false).unwrap();
        assert!(terminal.cancelled);
        assert!(terminal.finished);
        assert!(finish_transfer(&mut transfers, &key, true).is_none());
        assert!(finish_transfer(&mut transfers, &key, false).is_none());
        assert_eq!(transfers.len(), 1);
    }
    #[test]
    fn duplicate_failure_cannot_finish_original_or_a_later_transfer() {
        let key = ("site".into(), "https://example.org/file".into());
        let mut transfers = Transfers::new();
        transfers.insert(
            key.clone(),
            Transfer {
                origin: None,
                source: String::new(),
                id: "one".into(),
                staged: "/staged".into(),
                folder: "/folder".into(),
                filename: "file.pdf".into(),
                cancelled: false,
                ambiguous: true,
                finished: false,
                user_id: 1,
                open_after: false,
            },
        );
        assert!(finish_transfer(&mut transfers, &key, false).is_none());
        assert_eq!(transfers.len(), 1);
        assert!(finish_transfer(&mut transfers, &key, true).is_some());
        assert!(finish_transfer(&mut transfers, &key, false).is_none());
        assert!(finish_transfer(&mut transfers, &key, true).is_none());
        assert_eq!(transfers.len(), 1); // Reserved until restart: never match a later transfer.
    }
}
