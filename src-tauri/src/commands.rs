use crate::{
    auth_log::{record, Event as AuthEvent},
    windows, AppState,
};
use md_moodle::{normalize_site, parse_launch_token, Client, Tokens};
use md_secrets::Kind;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl};
use tauri_plugin_opener::OpenerExt;
use url::Url;

fn shell(view: &tauri::Webview) -> Result<(), String> {
    if view.label() == "shell" {
        Ok(())
    } else {
        Err("This command is restricted to the local shell.".into())
    }
}
fn saved_site(app: &AppHandle, id: &str) -> Result<md_store::Site, String> {
    app.state::<AppState>()
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?
        .sites()
        .map_err(|_| "Could not read sites.")?
        .into_iter()
        .find(|s| s.id == id)
        .ok_or("Unknown site.".into())
}
#[tauri::command]
pub fn site_move(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
    direction: i32,
) -> Result<(), String> {
    shell(&webview)?;
    app.state::<AppState>()
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?
        .move_site(&id, direction)
        .map_err(|_| "Could not reorder organisations.")?;
    crate::notifications::publish(&app);
    Ok(())
}
#[tauri::command]
pub fn agenda_export(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: Option<String>,
    start: Option<i64>,
    end: Option<i64>,
) -> Result<crate::calendar::Exported, String> {
    shell(&webview)?;
    crate::calendar::export(&app, site_id.as_deref(), start, end)
}
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteSummary {
    #[serde(flatten)]
    site: md_store::Site,
    short_label: Option<String>,
}
fn popup_shell(view: &tauri::Webview) -> Result<(), String> {
    if view.window().label().starts_with("popup-")
        && view.label() == format!("chrome-{}", view.window().label())
    {
        Ok(())
    } else {
        Err("This command is restricted to the popup toolbar.".into())
    }
}
fn popup_target(
    app: &AppHandle,
    chrome: &tauri::Webview,
) -> Result<(md_store::Site, tauri::Webview), String> {
    let label = chrome.window().label().to_owned();
    let site = app
        .state::<AppState>()
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?
        .sites()
        .map_err(|_| "Could not read sites.")?
        .into_iter()
        .find(|s| label.starts_with(&format!("popup-{}-", s.id)))
        .ok_or("Unknown site.")?;
    let target = app.get_webview(&label).ok_or("Moodle view missing.")?;
    Ok((site, target))
}
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PopupContext {
    site_name: String,
    #[serde(flatten)]
    settings: md_store::Settings,
    can_go_back: bool,
    can_go_forward: bool,
}
#[tauri::command]
pub async fn popup_context(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<PopupContext, String> {
    popup_shell(&webview)?;
    let (site, target) = popup_target(&app, &webview)?;
    let settings = app
        .state::<AppState>()
        .store
        .lock()
        .map_err(|_| "Settings unavailable.")?
        .settings()
        .map_err(|_| "Could not read settings.")?;
    let (can_go_back, can_go_forward) = windows::history_state(
        &target,
        normalize_site(&site.wwwroot).map_err(|e| e.to_string())?,
    )
    .await?;
    Ok(PopupContext {
        site_name: site.name,
        settings,
        can_go_back,
        can_go_forward,
    })
}
#[tauri::command]
pub fn popup_nav(webview: tauri::Webview, app: AppHandle, action: String) -> Result<(), String> {
    popup_shell(&webview)?;
    let (site, target) = popup_target(&app, &webview)?;
    if action == "downloads" {
        windows::hide_sites(&app).map_err(|_| "Could not show the local shell.")?;
        crate::tray::show(&app);
        let _ = app.emit_to("shell", "shell://navigate", "downloads");
        return Ok(());
    }
    navigate_view(&app, &site.id, &target, &action)
}
#[tauri::command]
pub fn downloads_page(
    webview: tauri::Webview,
    app: AppHandle,
    query: String,
    site_id: Option<String>,
    state: Option<String>,
    offset: u32,
    course_id: Option<i64>,
) -> Result<crate::downloads::Page, String> {
    shell(&webview)?;
    crate::downloads::page(
        &app,
        &query,
        site_id.as_deref(),
        state.as_deref(),
        offset,
        course_id,
    )
}
#[tauri::command]
pub fn downloads_clear(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: Option<String>,
) -> Result<(), String> {
    shell(&webview)?;
    crate::downloads::clear(&app, site_id.as_deref())
}
#[tauri::command]
pub fn download_copy_path(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    shell(&webview)?;
    crate::downloads::copy_path(&app, &id)
}
#[tauri::command]
pub fn inbox_list(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<Vec<md_store::InboxItem>, String> {
    shell(&webview)?;
    crate::library::inbox(&app)
}
/// The last known notification permission; asks macOS again, and a change arrives as
/// `notifications://permission`.
#[tauri::command]
pub fn notification_permission(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<crate::notification_permission::Permission, String> {
    shell(&webview)?;
    crate::notification_permission::check(&app);
    Ok(crate::notification_permission::current())
}
#[tauri::command]
pub fn notification_settings_open(webview: tauri::Webview, app: AppHandle) -> Result<(), String> {
    shell(&webview)?;
    crate::notification_permission::open_settings(&app)
}
#[tauri::command]
pub async fn inbox_mark_read(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    id: Option<i64>,
) -> Result<(), String> {
    shell(&webview)?;
    crate::library::mark_read(&app, &site_id, id).await
}
#[tauri::command]
pub async fn site_open_page(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
    page: String,
    value: Option<i64>,
) -> Result<(), String> {
    shell(&webview)?;
    crate::library::open_page(&app, &id, &page, value).await
}
#[tauri::command]
pub fn activities_list(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<Vec<md_store::Activity>, String> {
    shell(&webview)?;
    crate::library::activities(&app)
}
#[tauri::command]
pub fn courses_list(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<crate::library::Listing<md_store::Course>, String> {
    shell(&webview)?;
    crate::library::courses(&app)
}
#[tauri::command]
pub async fn courses_refresh(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    shell(&webview)?;
    crate::library::refresh_courses(&app, &id).await
}
#[tauri::command]
pub fn course_pin(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    course_id: i64,
    pinned: bool,
) -> Result<(), String> {
    shell(&webview)?;
    crate::library::pin(&app, &site_id, course_id, pinned)
}
#[tauri::command]
pub fn agenda_list(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<crate::library::Listing<md_store::Event>, String> {
    shell(&webview)?;
    crate::library::agenda(&app)
}
#[tauri::command]
pub async fn agenda_refresh(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    shell(&webview)?;
    crate::library::refresh_agenda(&app, &id).await
}
#[tauri::command]
pub async fn download_preview(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    shell(&webview)?;
    crate::documents::preview(&app, &id).await
}
#[tauri::command]
pub async fn course_folders_refresh(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    shell(&webview)?;
    crate::library::refresh_folders(&app, &id).await
}
#[tauri::command]
pub fn download_open(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
    confirmed: bool,
) -> Result<(), String> {
    shell(&webview)?;
    let path = crate::downloads::path(&app, &id, confirmed, true)?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|_| "Could not open the downloaded file.".into())
}
#[tauri::command]
pub fn download_reveal(webview: tauri::Webview, app: AppHandle, id: String) -> Result<(), String> {
    shell(&webview)?;
    let path = crate::downloads::path(&app, &id, false, false)?;
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|_| "Could not reveal the downloaded file.".into())
}
#[tauri::command]
pub async fn deep_link_open(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<Option<crate::links::Outcome>, String> {
    shell(&webview)?;
    crate::links::open(&app).await
}
#[tauri::command]
pub fn unread_list(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<Vec<crate::notifications::Status>, String> {
    shell(&webview)?;
    Ok(crate::notifications::statuses(&app))
}
#[tauri::command]
pub fn sites_list(
    webview: tauri::Webview,
    state: tauri::State<AppState>,
) -> Result<Vec<SiteSummary>, String> {
    shell(&webview)?;
    let store = state
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?;
    store
        .sites()
        .map_err(|_| "Could not read saved sites.")?
        .into_iter()
        .map(|site| {
            let short_label = store
                .short_label(&site.id)
                .map_err(|_| "Could not read settings.")?;
            Ok(SiteSummary { site, short_label })
        })
        .collect()
}
#[tauri::command]
pub fn site_label_set(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
    label: String,
) -> Result<Option<String>, String> {
    shell(&webview)?;
    saved_site(&app, &id)?;
    let label = label.trim().to_uppercase();
    if label.chars().count() > 4 || !label.chars().all(char::is_alphanumeric) {
        return Err("Use up to 4 letters or numbers for the short label.".into());
    }
    let label = if label.is_empty() { None } else { Some(label) };
    app.state::<AppState>()
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?
        .set_short_label(&id, label.as_deref())
        .map_err(|_| "Could not save settings.")?;
    Ok(label)
}
#[tauri::command]
pub async fn site_add(webview: tauri::Webview, app: AppHandle, url: String) -> Result<(), String> {
    shell(&webview)?;
    begin_sign_in(&app, &url, None).await
}
#[tauri::command]
pub async fn site_reauthenticate(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    shell(&webview)?;
    let site = saved_site(&app, &id)?;
    begin_sign_in(&app, &site.wwwroot, Some(id)).await
}
async fn begin_sign_in(app: &AppHandle, url: &str, existing: Option<String>) -> Result<(), String> {
    let base = normalize_site(url).map_err(|e| e.to_string())?;
    let (_, config) = Client::discover(base.clone())
        .await
        .map_err(|e| e.to_string())?;
    let canonical = normalize_site(&config.wwwroot).map_err(|e| e.to_string())?;
    if canonical.origin() != base.origin() {
        return Err(
            "The site reports a different base origin. Enter its canonical Moodle URL.".into(),
        );
    }
    let launch = config
        .launchurl
        .as_deref()
        .map(Url::parse)
        .transpose()
        .map_err(|_| "Invalid sign-in URL.")?
        .unwrap_or(
            canonical
                .join("admin/tool/mobile/launch.php")
                .map_err(|_| "Invalid sign-in URL.")?,
        );
    if launch.origin() != canonical.origin()
        || launch.scheme() != "https"
        || !launch.username().is_empty()
        || launch.password().is_some()
    {
        return Err("The site supplied an unsafe sign-in URL.".into());
    }
    let reauth = existing.is_some();
    let id = existing.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let attempt = uuid::Uuid::new_v4().simple().to_string();
    {
        let state = app.state::<AppState>();
        let sites = state
            .store
            .lock()
            .map_err(|_| "Site storage unavailable.")?
            .sites()
            .map_err(|_| "Could not read sites.")?;
        if !reauth && sites.len() >= 10 {
            return Err("The alpha supports up to 10 sites.".into());
        }
        if sites
            .iter()
            .any(|s| s.wwwroot == canonical.as_str() && s.id != id)
        {
            return Err("This Moodle site has already been added.".into());
        }
        let mut pending = state
            .pending
            .lock()
            .map_err(|_| "Sign-in state unavailable.")?;
        if pending.is_some() {
            return Err("Finish or close the current sign-in window first.".into());
        }
        *pending = Some(attempt.clone());
    }
    record(AuthEvent::Started);
    let passport = attempt.clone();
    let mut launch = launch;
    launch
        .query_pairs_mut()
        .append_pair("service", "moodle_mobile_app")
        .append_pair("passport", &passport)
        .append_pair("urlscheme", "moodlemobile");
    let handle = app.clone();
    let callback_attempt = attempt.clone();
    let base = canonical.clone();
    let consumed = std::sync::atomic::AtomicBool::new(false);
    let mut builder = tauri::WebviewWindowBuilder::new(
        app,
        format!("auth-{attempt}"),
        WebviewUrl::External(launch),
    )
    .title(format!(
        "{} · {}",
        if crate::menus::french(app) {
            "Connexion"
        } else {
            "Sign in"
        },
        config.sitename
    ))
    .inner_size(720., 780.);
    #[cfg(target_os = "macos")]
    if windows::isolated_profiles() {
        builder = builder.data_store_identifier(
            *uuid::Uuid::parse_str(&id)
                .map_err(|_| "Invalid site identifier.")?
                .as_bytes(),
        );
    }
    let auth = builder
        .on_navigation(move |target| {
            if matches!(target.scheme(), "moodlemobile" | "moodledesk") {
                let state = handle.state::<AppState>();
                if state.pending.lock().expect("pending state").as_deref()
                    != Some(&callback_attempt)
                    || consumed.swap(true, std::sync::atomic::Ordering::SeqCst)
                {
                    return false;
                }
                let parsed = parse_launch_token(target, base.as_str(), &passport);
                record(if parsed.is_ok() {
                    AuthEvent::CallbackVerified
                } else {
                    AuthEvent::CallbackRejected
                });
                let app = handle.clone();
                let id = id.clone();
                let base = base.clone();
                let attempt = callback_attempt.clone();
                tauri::async_runtime::spawn(async move {
                    let result = match parsed {
                        Ok(tokens) => {
                            complete_sign_in(&app, &id, &attempt, base, tokens, reauth).await
                        }
                        Err(e) => Err(e.to_string()),
                    };
                    let owns_attempt = {
                        let state = app.state::<AppState>();
                        let mut pending = state.pending.lock().expect("pending state");
                        if pending.as_deref() == Some(&attempt) {
                            *pending = None;
                            true
                        } else {
                            false
                        }
                    };
                    if let Some(window) = app.get_webview_window(&format!("auth-{attempt}")) {
                        let _ = window.close();
                    }
                    // Cancellation already emitted an outcome. A late callback
                    // must not finish a newer sign-in attempt in the shell.
                    if owns_attempt {
                        let _ = app.emit_to("shell", "auth://finished", result.err());
                    }
                });
                return false;
            }
            target.scheme() == "https"
                && target.username().is_empty()
                && target.password().is_none()
        })
        .on_download(|_, _| false)
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
        .build();
    if auth.is_err() {
        *app.state::<AppState>()
            .pending
            .lock()
            .map_err(|_| "Sign-in state unavailable.")? = None;
        return Err("Could not open the organisation sign-in window.".into());
    }
    Ok(())
}
async fn complete_sign_in(
    app: &AppHandle,
    id: &str,
    attempt: &str,
    base: Url,
    tokens: Tokens,
    reauth: bool,
) -> Result<(), String> {
    let info = Client::new(base.clone())
        .map_err(|e| e.to_string())?
        .site_info(&tokens.token)
        .await
        .map_err(|e| e.to_string())?;
    record(AuthEvent::TokenVerified);
    let state = app.state::<AppState>();
    let _switch = state.switching.lock().await;
    // Hold this reservation through persistence so cancellation/removal cannot race a late callback.
    let pending = state
        .pending
        .lock()
        .map_err(|_| "Sign-in state unavailable.")?;
    if pending.as_deref() != Some(attempt) {
        return Err("Sign-in cancelled.".into());
    }
    let previous_token = md_secrets::get_optional(id, Kind::Token).map_err(|_| {
        "Could not access the existing credential. Unlock the OS credential store and try again."
    })?;
    let previous_private = md_secrets::get_optional(id, Kind::Private)
        .map_err(|_| "Could not access the existing private credential.")?;
    // Invalidate the old worker before changing account identity or credentials.
    crate::notifications::stop(app, id);
    for (label, view) in app.webviews() {
        if label.starts_with(&format!("popup-{id}-")) {
            view.window()
                .close()
                .map_err(|_| "Could not close the Moodle view.")?;
        }
    }
    let save = || -> Result<(), String> {
        md_secrets::put(id, Kind::Token, &tokens.token)
            .map_err(|_| "Could not save the token in the OS credential store.")?;
        record(if tokens.private.is_some() {
            AuthEvent::PrivateTokenPresent
        } else {
            AuthEvent::PrivateTokenAbsent
        });
        if let Some(private) = &tokens.private {
            md_secrets::put(id, Kind::Private, private)
                .map_err(|_| "Could not save the private token in the OS credential store.")?;
        } else {
            md_secrets::delete(id, Kind::Private)
                .map_err(|_| "Could not update the private credential.")?;
        }
        let site = md_store::Site {
            id: id.into(),
            wwwroot: base.to_string(),
            name: info.sitename.clone(),
            user_id: info.userid,
            full_name: info.fullname.clone(),
        };
        let store = state
            .store
            .lock()
            .map_err(|_| "Site storage unavailable.")?;
        if reauth {
            store.update(&site)
        } else {
            store.insert(&site)
        }
        .map_err(|_| "Could not save the site metadata.")?;
        Ok(())
    };
    if let Err(error) = save() {
        // Restore existing credentials rather than destroying a working account on re-auth failure.
        let mut restored = true;
        for (kind, previous) in [
            (Kind::Token, previous_token),
            (Kind::Private, previous_private),
        ] {
            if let Some(value) = previous {
                restored &= md_secrets::put(id, kind, &value).is_ok();
            } else {
                restored &= md_secrets::delete(id, kind).is_ok();
            }
        }
        if reauth && restored {
            if let Ok(site) = saved_site(app, id) {
                crate::notifications::start(app, site);
            }
        }
        return Err(error);
    }
    #[cfg(target_os = "macos")]
    crate::spotlight::refresh(app);
    crate::notifications::start(app, saved_site(app, id)?);
    // A turn or confirmation started for the previous account must not finish.
    crate::assistant::invalidate(app, id);
    crate::timetable_review::forget_site(app, id);
    crate::session_restore::cancel(app, id);
    record(AuthEvent::CredentialsSaved);
    drop(pending);
    windows::close_site_view(app, id).map_err(|_| "Could not renew the Moodle view.")?;
    windows::switch(app, id)?;
    let _ = app.emit_to("shell", "sites://changed", id);
    Ok(())
}
#[tauri::command]
pub async fn site_switch(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    shell(&webview)?;
    restore_site(&app, &id).await
}
pub async fn restore_site(app: &AppHandle, id: &str) -> Result<(), String> {
    restore_site_at(app, id, None).await
}
pub async fn restore_site_at(
    app: &AppHandle,
    id: &str,
    destination: Option<Url>,
) -> Result<(), String> {
    restore_site_for_user(app, id, destination, None).await
}
pub async fn restore_site_for_user(
    app: &AppHandle,
    id: &str,
    destination: Option<Url>,
    expected_user: Option<i64>,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let _switch = state.switching.lock().await;
    let site = saved_site(app, id)?;
    if expected_user.is_some_and(|user| user != site.user_id) {
        return Err("This account has changed. Open the page again.".into());
    }
    // Only request a new autologin key when creating a view; warm switches are local.
    let cold = app.get_webview(&format!("site-{id}")).is_none();
    if cold {
        let base = normalize_site(&site.wwwroot).map_err(|e| e.to_string())?;
        let token = md_secrets::get(id, Kind::Token)
            .map_err(|_| "Reconnect this organisation in Settings to restore its credentials.")?;
        let client = Client::shared(base.clone()).map_err(|e| e.to_string())?;
        // Validate first; an invalid token must prompt re-auth rather than silently showing a login page.
        record(AuthEvent::SessionRestoring);
        let info = client.site_info(&token).await.map_err(|e| e.to_string())?;
        if info.userid != site.user_id {
            return Err(md_moodle::Error::InvalidToken.to_string());
        }
        if let Ok(private) = md_secrets::get(id, Kind::Private) {
            match client.autologin_key(&token, &private).await {
                Ok(key) => {
                    crate::session_restore::minted(app, id);
                    let dashboard = base.join("my/").map_err(|_| "Invalid site URL.")?;
                    let target = md_moodle::autologin_target_to(
                        &base,
                        &key,
                        site.user_id,
                        destination.as_ref().unwrap_or(&dashboard),
                    )
                    .map_err(|e| e.to_string())?;
                    windows::switch_at(app, id, Some(target))?;
                    record(AuthEvent::SessionRestored);
                    return Ok(());
                }
                Err(md_moodle::Error::InvalidToken) => {
                    return Err(md_moodle::Error::InvalidToken.to_string())
                }
                Err(md_moodle::Error::RateLimited) => {
                    crate::session_restore::arm(app, id, destination.clone());
                }
                // A retained browser session may still be valid for other failures.
                Err(_) => {}
            }
        }
    }
    if cold {
        record(AuthEvent::BrowserSessionFallback);
    }
    windows::switch_at(app, id, destination)
}
#[tauri::command]
pub fn show_onboarding(webview: tauri::Webview, app: AppHandle) -> Result<(), String> {
    shell(&webview)?;
    show_local(&app)
}
fn show_local(app: &AppHandle) -> Result<(), String> {
    windows::hide_sites(app).map_err(|_| "Could not show the local shell.")?;
    if let Some(shell) = app.get_webview("shell") {
        let _ = shell.set_focus();
    }
    *app.state::<AppState>()
        .active
        .lock()
        .map_err(|_| "Site state unavailable.")? = None;
    Ok(())
}
#[tauri::command]
pub fn shell_view(webview: tauri::Webview, app: AppHandle, view: String) -> Result<(), String> {
    shell(&webview)?;
    let overlay = match view.as_str() {
        "quick-open" => Some((windows::ShellOverlay::QuickOpen, true)),
        "quick-open-close" => Some((windows::ShellOverlay::QuickOpen, false)),
        "timetable-popup" => Some((windows::ShellOverlay::Timetable, true)),
        "timetable-popup-close" => Some((windows::ShellOverlay::Timetable, false)),
        _ => None,
    };
    if let Some((overlay, open)) = overlay {
        return windows::shell_overlay(&app, overlay, open);
    }
    if !crate::menus::LOCAL_VIEWS.contains(&view.as_str()) {
        return Err("Unknown shell view.".into());
    }
    show_local(&app)
}
/// Saved preferences plus whether the saved global shortcut is actually registered.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    #[serde(flatten)]
    settings: md_store::Settings,
    shortcut_unavailable: bool,
}
fn settings_view(app: &AppHandle, settings: md_store::Settings) -> SettingsView {
    SettingsView {
        settings,
        shortcut_unavailable: app
            .state::<AppState>()
            .shortcut_unavailable
            .load(std::sync::atomic::Ordering::Relaxed),
    }
}
#[tauri::command]
pub fn settings_get(webview: tauri::Webview, app: AppHandle) -> Result<SettingsView, String> {
    shell(&webview)?;
    let settings = app
        .state::<AppState>()
        .store
        .lock()
        .map_err(|_| "Settings unavailable.")?
        .settings()
        .map_err(|_| "Could not read settings.")?;
    Ok(settings_view(&app, settings))
}
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn settings_set(
    webview: tauri::Webview,
    app: AppHandle,
    appearance: Option<md_store::Appearance>,
    language: Option<md_store::Language>,
    pdf: Option<md_store::FileHandling>,
    images: Option<md_store::FileHandling>,
    global_shortcut: Option<bool>,
    retention_days: Option<u16>,
) -> Result<SettingsView, String> {
    shell(&webview)?;
    let state = app.state::<AppState>();
    let save = |change| {
        state
            .store
            .lock()
            .map_err(|_| "Settings unavailable.")?
            .set_preferences(change)
            .map_err(|_| "Could not save settings.")
    };
    let previous = state
        .store
        .lock()
        .map_err(|_| "Settings unavailable.")?
        .settings()
        .map_err(|_| "Could not read settings.")?;
    // Register first: the preference is saved only for a shortcut that works.
    if let Some(enabled) = global_shortcut {
        crate::shortcut::set(&app, enabled)?;
        state
            .shortcut_unavailable
            .store(false, std::sync::atomic::Ordering::Relaxed);
    }
    let restore = || {
        let _ = save(md_store::Change::from(&previous));
        let _ = crate::shortcut::set(&app, previous.global_shortcut);
    };
    let settings = match save(md_store::Change {
        appearance,
        language,
        pdf,
        images,
        global_shortcut,
        retention_days,
    }) {
        Ok(settings) => settings,
        Err(error) => {
            restore();
            return Err(error.into());
        }
    };
    if appearance.is_some() || language.is_some() {
        if windows::apply_appearance(&app, settings.appearance)
            .and_then(|()| crate::menus::rebuild(&app, settings.language))
            .is_err()
        {
            restore();
            let _ = windows::apply_appearance(&app, previous.appearance);
            let _ = crate::menus::rebuild(&app, previous.language);
            return Err("Could not apply the application preferences.".into());
        }
        crate::notifications::publish(&app);
        for (label, _) in app.webviews() {
            if label.starts_with("chrome-popup-") {
                let _ = app.emit_to(label, "navigation://changed", ());
            }
        }
    }
    Ok(settings_view(&app, settings))
}
#[tauri::command]
pub async fn site_remove(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
    user_id: i64,
    choices: crate::removal::Choices,
) -> Result<usize, String> {
    shell(&webview)?;
    let state = app.state::<AppState>();
    let _switch = state.switching.lock().await;
    let site = saved_site(&app, &id)?;
    if site.user_id != user_id {
        return Err("This account has changed. Open the page again.".into());
    }
    let root = app
        .path()
        .home_dir()
        .map_err(|_| "Download folder unavailable.")?
        .join("Moodle");
    let pending = state
        .pending
        .lock()
        .map_err(|_| "Sign-in state unavailable.")?;
    if pending.is_some() {
        return Err(
            "Finish or close the current sign-in window before removing an organisation.".into(),
        );
    }
    crate::session_restore::cancel(&app, &id);
    windows::remove_session(&app, &site)?;
    let store = state
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?;
    if !store
        .sites()
        .map_err(|_| "Could not read sites.")?
        .iter()
        .any(|s| s.id == id && s.user_id == user_id)
    {
        return Err("Unknown site.".into());
    }
    let files = crate::removal::prepare(&store, &root, &id, &choices)?;
    md_secrets::delete_site(&id)
        .map_err(|_| "Could not remove this organisation’s credentials. Please try again.")?;
    store
        .remove(&id)
        .map_err(|_| "Could not remove the saved organisation.")?;
    drop(store);
    #[cfg(target_os = "macos")]
    crate::spotlight::refresh(&app);
    crate::notifications::stop(&app, &id);
    crate::assistant::invalidate(&app, &id);
    crate::timetable_review::forget_site(&app, &id);
    *app.state::<AppState>()
        .active
        .lock()
        .map_err(|_| "Site state unavailable.")? = None;
    windows::hide_sites(&app).map_err(|_| "Could not show the local shell.")?;
    drop(pending);
    // Removal refreshes the list without selecting a removed site.
    let _ = app.emit_to("shell", "sites://removed", &id);
    Ok(crate::removal::archive(&root, files))
}
#[tauri::command]
pub fn nav(webview: tauri::Webview, app: AppHandle, action: String) -> Result<(), String> {
    shell(&webview)?;
    navigate(&app, &action)
}
pub fn navigate(app: &AppHandle, action: &str) -> Result<(), String> {
    let (id, view) = windows::navigation_target(app)?;
    navigate_view(app, &id, &view, action)
}
pub fn navigate_view(
    app: &AppHandle,
    id: &str,
    view: &tauri::Webview,
    action: &str,
) -> Result<(), String> {
    let site = saved_site(app, id)?;
    let dashboard = normalize_site(&site.wwwroot)
        .map_err(|e| e.to_string())?
        .join("my/")
        .map_err(|_| "Invalid site URL.")?;
    match action {
        "back" => return windows::history(app, view, false, dashboard, id),
        "forward" => return windows::history(app, view, true, dashboard, id),
        "home" => {
            if view.label().starts_with("popup-") { let _ = view.window().close(); }
            windows::switch_at(app, id, Some(dashboard))?;
            crate::tray::show(app);
            let _ = app.emit_to("shell", "navigation://site-opened", id);
            return Ok(());
        }
        "save" => {
            // Public-API save for a file shown in the view (PDF, image…): ask Moodle for
            // it again and hand that response to managed downloads.
            let url = view.url().map_err(|_| "Could not read the current page.")?;
            let base = normalize_site(&site.wwwroot).map_err(|e| e.to_string())?;
            if !md_moodle::saveable_file(&base, &url) {
                return Err("This page is not a Moodle file. Use the file’s own download link.".into());
            }
            #[cfg(target_os = "macos")]
            return crate::frame_guard::save_current(view, url);
            #[cfg(not(target_os = "macos"))]
            return Err("Could not save this file.".into());
        }
        "reload" => view.reload(),
        "open_in_browser" => {
            let url = view.url().map_err(|_| "Could not read the current page.")?;
            if !md_moodle::shareable_url(&url) { return Err("This sign-in page cannot be shared with the browser. Open the organisation’s base URL instead.".into()); }
            return app.opener().open_url(url.as_str(), None::<&str>).map_err(|_| "Could not open the browser.".into());
        }
        _ => return Err("Unknown navigation action.".into()),
    }.map_err(|_| "Navigation failed.".into())
}

#[tauri::command]
pub async fn offline_resources(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    course_id: i64,
    user_id: i64,
) -> Result<crate::offline::Catalog, String> {
    shell(&webview)?;
    crate::offline::resources(&app, &site_id, course_id, user_id).await
}
#[tauri::command]
pub fn offline_saved(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    course_id: i64,
    user_id: i64,
) -> Result<Vec<crate::offline::Saved>, String> {
    shell(&webview)?;
    crate::offline::saved(&app, &site_id, course_id, user_id)
}
#[tauri::command]
pub async fn offline_save(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    course_id: i64,
    user_id: i64,
    keys: Vec<String>,
) -> Result<Vec<crate::offline::Outcome>, String> {
    shell(&webview)?;
    crate::offline::save(&app, &site_id, course_id, user_id, keys).await
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineTarget {
    site_id: String,
    course_id: i64,
    user_id: i64,
}
#[tauri::command]
pub fn offline_open(
    webview: tauri::Webview,
    app: AppHandle,
    target: OfflineTarget,
    copy_id: String,
    reveal: bool,
    confirmed: bool,
) -> Result<(), String> {
    shell(&webview)?;
    crate::offline::open(
        &app,
        &target.site_id,
        target.course_id,
        target.user_id,
        &copy_id,
        reveal,
        confirmed,
    )
}

#[tauri::command]
pub async fn offline_remove(
    webview: tauri::Webview,
    app: AppHandle,
    target: OfflineTarget,
    copy_id: String,
) -> Result<&'static str, String> {
    shell(&webview)?;
    tauri::async_runtime::spawn_blocking(move || {
        crate::offline::remove(
            &app,
            &target.site_id,
            target.course_id,
            target.user_id,
            &copy_id,
        )
    })
    .await
    .map_err(|_| "Could not remove this offline copy. The file was kept; try again.".to_string())?
}

/// A file source chip in an answer: shows the saved copy if there is one. `false`
/// means nothing is saved and the shell opens the activity in Moodle instead.
#[tauri::command]
pub async fn assistant_open_file(
    webview: tauri::Webview,
    app: AppHandle,
    target: OfflineTarget,
    key: String,
) -> Result<bool, String> {
    shell(&webview)?;
    crate::offline::show(
        &app,
        &target.site_id,
        target.course_id,
        target.user_id,
        &key,
    )
    .await
}
/// The course on screen in an organisation's Moodle view, to pre-select as context.
#[tauri::command]
pub fn assistant_current_course(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
) -> Result<Option<i64>, String> {
    shell(&webview)?;
    crate::library::current_course(&app, &site_id)
}
#[tauri::command]
pub fn reminders_picks(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<Vec<md_store::ReminderPick>, String> {
    shell(&webview)?;
    crate::reminders::picks(&app)
}
#[tauri::command]
pub fn reminders_pick(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
    event_id: i64,
    offset: i64,
    on: bool,
) -> Result<(), String> {
    shell(&webview)?;
    crate::reminders::pick(&app, &site_id, user_id, event_id, offset, on)
}
#[tauri::command]
pub fn reminders_list(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<Vec<md_store::ReminderSettings>, String> {
    shell(&webview)?;
    crate::reminders::list(&app)
}
#[tauri::command]
pub fn reminders_set(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
    hour: bool,
    day: bool,
) -> Result<(), String> {
    shell(&webview)?;
    crate::reminders::set(&app, &site_id, user_id, hour, day)
}

#[tauri::command]
pub fn assistant_status(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<crate::assistant::Status, String> {
    shell(&webview)?;
    crate::assistant::status(&app)
}
#[tauri::command]
pub fn assistant_configure(
    webview: tauri::Webview,
    app: AppHandle,
    provider: Option<String>,
    model: Option<String>,
    consent: Option<bool>,
    web_search: Option<bool>,
) -> Result<crate::assistant::Status, String> {
    shell(&webview)?;
    crate::assistant::configure(&app, provider, model, consent, web_search)
}
#[tauri::command]
pub fn assistant_key_set(
    webview: tauri::Webview,
    app: AppHandle,
    provider: String,
    key: String,
) -> Result<crate::assistant::Status, String> {
    shell(&webview)?;
    crate::assistant::set_key(&app, &provider, &key)
}
#[tauri::command]
pub fn assistant_key_remove(
    webview: tauri::Webview,
    app: AppHandle,
    provider: String,
) -> Result<crate::assistant::Status, String> {
    shell(&webview)?;
    crate::assistant::remove_key(&app, &provider)
}
#[tauri::command]
pub async fn assistant_models(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<Vec<String>, String> {
    shell(&webview)?;
    crate::assistant::models(&app).await
}
#[tauri::command]
pub fn assistant_panel(
    webview: tauri::Webview,
    app: AppHandle,
    open: bool,
    width: f64,
    commit: bool,
) -> Result<crate::assistant::Panel, String> {
    shell(&webview)?;
    crate::assistant::set_panel(&app, open, width, commit)
}
#[tauri::command]
pub fn assistant_history(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: Option<String>,
    user_id: Option<i64>,
) -> Result<Vec<crate::assistant::Entry>, String> {
    shell(&webview)?;
    crate::assistant::history(&app, site_id.as_deref(), user_id)
}
#[tauri::command]
pub async fn assistant_send(
    webview: tauri::Webview,
    app: AppHandle,
    prompt: crate::assistant::Prompt,
) -> Result<Vec<crate::assistant::Entry>, String> {
    shell(&webview)?;
    crate::assistant::send(&app, prompt).await
}
#[tauri::command]
pub fn assistant_cancel(webview: tauri::Webview, app: AppHandle) -> Result<(), String> {
    shell(&webview)?;
    crate::assistant::cancel(&app)
}
#[tauri::command]
pub fn assistant_confirm(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
    approve: bool,
) -> Result<(), String> {
    shell(&webview)?;
    crate::assistant::confirm(&app, &id, approve)
}
#[tauri::command]
pub fn assistant_clear(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: Option<String>,
    user_id: Option<i64>,
    all: bool,
) -> Result<(), String> {
    shell(&webview)?;
    crate::assistant::clear(&app, site_id.as_deref(), user_id, all)
}

#[tauri::command]
pub fn session_status(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<Vec<crate::session_restore::Status>, String> {
    shell(&webview)?;
    Ok(crate::session_restore::statuses(&app))
}

#[tauri::command]
pub fn bookmarks_list(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<Vec<md_store::Bookmark>, String> {
    shell(&webview)?;
    crate::bookmarks::list(&app)
}
#[tauri::command]
pub async fn bookmark_capture(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<md_store::Bookmark, String> {
    shell(&webview)?;
    crate::bookmarks::capture(&app).await
}
#[tauri::command]
pub fn bookmark_save(
    webview: tauri::Webview,
    app: AppHandle,
    bookmark: md_store::Bookmark,
) -> Result<(), String> {
    shell(&webview)?;
    crate::bookmarks::save(&app, bookmark)
}
#[tauri::command]
pub fn bookmark_delete(webview: tauri::Webview, app: AppHandle, id: String) -> Result<(), String> {
    shell(&webview)?;
    crate::bookmarks::delete(&app, &id)
}
#[tauri::command]
pub async fn bookmark_open(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    shell(&webview)?;
    crate::bookmarks::open(&app, &id).await
}

#[tauri::command]
pub fn bookmark_menu(webview: tauri::Webview, app: AppHandle) -> Result<(), String> {
    shell(&webview)?;
    crate::bookmarks::menu(&app)
}

#[tauri::command]
pub fn sidebar_menu(
    webview: tauri::Webview,
    app: AppHandle,
    kind: String,
    id: Option<String>,
) -> Result<(), String> {
    shell(&webview)?;
    crate::menus::sidebar_context(&app, &kind, id.as_deref())
}

#[tauri::command]
pub fn course_sync_list(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<Vec<md_store::CourseSync>, String> {
    shell(&webview)?;
    crate::course_sync::list(&app)
}
#[tauri::command]
pub fn course_sync_configure(
    webview: tauri::Webview,
    app: AppHandle,
    target: OfflineTarget,
    keys: Vec<String>,
    interval: i64,
) -> Result<(), String> {
    shell(&webview)?;
    crate::course_sync::configure(
        &app,
        &target.site_id,
        target.user_id,
        target.course_id,
        keys,
        interval,
    )
}
#[tauri::command]
pub fn course_sync_control(
    webview: tauri::Webview,
    app: AppHandle,
    target: OfflineTarget,
    cancel: bool,
) -> Result<(), String> {
    shell(&webview)?;
    crate::course_sync::control(
        &app,
        &target.site_id,
        target.user_id,
        target.course_id,
        cancel,
    )
}

#[tauri::command]
pub fn calendar_handoffs(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<Vec<md_store::CalendarHandoff>, String> {
    shell(&webview)?;
    crate::calendar_subscription::list(&app)
}
#[tauri::command]
pub async fn calendar_subscribe(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
    confirmed: bool,
    repeat: bool,
) -> Result<(), String> {
    shell(&webview)?;
    crate::calendar_subscription::subscribe(&app, &site_id, user_id, confirmed, repeat).await
}

#[tauri::command]
pub fn desktop_preferences(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<crate::desktop::Preferences, String> {
    shell(&webview)?;
    crate::desktop::get(&app)
}
#[tauri::command]
pub fn desktop_preferences_set(
    webview: tauri::Webview,
    app: AppHandle,
    menu_bar_only: Option<bool>,
    start_at_login: Option<bool>,
) -> Result<crate::desktop::Preferences, String> {
    shell(&webview)?;
    crate::desktop::set(&app, menu_bar_only, start_at_login)
}
#[tauri::command]
pub fn finder_moodle_folder(webview: tauri::Webview, app: AppHandle) -> Result<(), String> {
    shell(&webview)?;
    crate::desktop::finder(&app)
}

#[tauri::command]
pub async fn upload_pick(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<Option<crate::uploads::File>, String> {
    shell(&webview)?;
    crate::uploads::pick(&app).await
}
#[tauri::command]
pub fn upload_files(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<Vec<crate::uploads::File>, String> {
    shell(&webview)?;
    crate::uploads::files(&app)
}
#[tauri::command]
pub async fn upload_assignments(
    webview: tauri::Webview,
    app: AppHandle,
    target: OfflineTarget,
) -> Result<Vec<crate::uploads::Target>, String> {
    shell(&webview)?;
    crate::uploads::targets(&app, &target.site_id, target.user_id, target.course_id).await
}
#[tauri::command]
pub async fn upload_prepare(
    webview: tauri::Webview,
    app: AppHandle,
    target: OfflineTarget,
    assignment: i64,
    file: String,
) -> Result<crate::uploads::Review, String> {
    shell(&webview)?;
    crate::uploads::prepare(
        &app,
        &target.site_id,
        target.user_id,
        target.course_id,
        assignment,
        &file,
    )
    .await
}
#[tauri::command]
pub async fn upload_confirm(
    webview: tauri::Webview,
    app: AppHandle,
    approval: String,
    confirmed: bool,
) -> Result<(), String> {
    shell(&webview)?;
    crate::uploads::confirm(&app, &approval, confirmed).await
}
#[tauri::command]
pub fn upload_stop(
    webview: tauri::Webview,
    app: AppHandle,
    approval: String,
) -> Result<(), String> {
    shell(&webview)?;
    crate::uploads::stop(&app, &approval)
}
#[tauri::command]
pub fn upload_history(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<Vec<md_store::DraftUpload>, String> {
    shell(&webview)?;
    app.state::<AppState>()
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?
        .draft_uploads()
        .map_err(|_| "Could not read upload history.".into())
}
#[tauri::command]
pub async fn upload_open(
    webview: tauri::Webview,
    app: AppHandle,
    target: OfflineTarget,
    assignment: i64,
) -> Result<(), String> {
    shell(&webview)?;
    crate::uploads::open(
        &app,
        &target.site_id,
        target.user_id,
        target.course_id,
        assignment,
    )
    .await
}
#[tauri::command]
pub fn upload_reviewed(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
    confirmed: bool,
) -> Result<(), String> {
    shell(&webview)?;
    if !confirmed {
        return Err("Confirm checking the previous upload in Moodle first.".into());
    }
    let state = app.state::<AppState>();
    let store = state
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?;
    let row = store
        .draft_uploads()
        .map_err(|_| "Could not read upload history.")?
        .into_iter()
        .find(|u| u.id == id && u.state == "uncertain")
        .ok_or("This upload is unavailable.")?;
    store
        .upload_state(&id, row.user_id, "reviewed", None)
        .map_err(|_| "Could not update upload history.".into())
}

#[tauri::command]
pub async fn download_cancel(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    shell(&webview)?;
    crate::downloads::cancel(&app, &id).await
}
#[tauri::command]
pub async fn download_remove_file(
    webview: tauri::Webview,
    app: AppHandle,
    id: String,
    confirmed: bool,
) -> Result<(), String> {
    shell(&webview)?;
    tauri::async_runtime::spawn_blocking(move || {
        crate::downloads::remove_file(&app, &id, confirmed)
    })
    .await
    .map_err(|_| "Could not remove this downloaded file.".to_string())?
}

#[tauri::command]
pub fn assistant_key_help(
    webview: tauri::Webview,
    app: AppHandle,
    provider: String,
    guide: bool,
) -> Result<(), String> {
    shell(&webview)?;
    app.opener()
        .open_url(
            crate::assistant::key_help_url(&provider, guide)?,
            None::<&str>,
        )
        .map_err(|_| "Could not open the browser.".into())
}

/// Opens a web page in the default browser, but only one a web search cited in this
/// account's conversation: the shell cannot open an arbitrary address through it.
#[tauri::command]
pub fn assistant_open_web(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: Option<String>,
    user_id: Option<i64>,
    url: String,
) -> Result<(), String> {
    shell(&webview)?;
    let url = crate::assistant::web_page(&app, site_id.as_deref(), user_id, &url)?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| "Could not open the browser.".into())
}

#[tauri::command]
pub fn updates_status(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<crate::updates::Status, String> {
    shell(&webview)?;
    crate::updates::status(&app)
}
#[tauri::command]
pub async fn updates_check(webview: tauri::Webview, app: AppHandle) -> Result<(), String> {
    shell(&webview)?;
    crate::updates::check(&app).await.map(|_| ())
}
#[tauri::command]
pub async fn updates_install(webview: tauri::Webview, app: AppHandle) -> Result<(), String> {
    shell(&webview)?;
    crate::updates::install(&app).await
}
#[tauri::command]
pub fn updates_preference(
    webview: tauri::Webview,
    app: AppHandle,
    enabled: bool,
) -> Result<(), String> {
    shell(&webview)?;
    crate::updates::preference(&app, enabled)
}
#[tauri::command]
pub fn updates_restart(webview: tauri::Webview, app: AppHandle) -> Result<(), String> {
    shell(&webview)?;
    if crate::updates::status(&app)?.phase != "ready" {
        return Err("Update is not ready.".into());
    }
    crate::window_state::save(&app);
    app.restart()
}

// Timetables (InspCal, INSP Moodle only). Errors are stable codes.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimetableStatus {
    sites: Vec<String>,
    engine: &'static str,
    engine_available: bool,
    rules: String,
    adapter_contract: u32,
}
#[tauri::command]
pub fn timetable_status(
    webview: tauri::Webview,
    app: AppHandle,
) -> Result<TimetableStatus, String> {
    shell(&webview)?;
    Ok(TimetableStatus {
        sites: crate::timetable::enabled_sites(&app),
        engine: md_inspcal::ENGINE_VERSION,
        engine_available: cfg!(target_os = "macos"),
        rules: md_inspcal::rules_version(),
        adapter_contract: md_inspcal::ADAPTER_CONTRACT,
    })
}
#[tauri::command]
pub async fn timetable_prepare(
    webview: tauri::Webview,
    app: AppHandle,
    request: crate::timetable_review::PrepareRequest,
) -> Result<crate::timetable_review::WeekView, String> {
    shell(&webview)?;
    crate::timetable_review::prepare(&app, request).await
}
#[tauri::command]
pub async fn timetable_review(
    webview: tauri::Webview,
    app: AppHandle,
    draft_id: String,
    expected_draft_revision: u64,
    choices: md_inspcal::request::Choices,
    options: md_inspcal::request::Options,
) -> Result<crate::timetable_review::WeekView, String> {
    shell(&webview)?;
    crate::timetable_review::review(&app, &draft_id, expected_draft_revision, choices, options)
        .await
}
#[tauri::command]
pub fn timetable_commit(
    webview: tauri::Webview,
    app: AppHandle,
    draft_id: String,
    expected_draft_revision: u64,
    request_id: String,
) -> Result<crate::timetable_review::WeekView, String> {
    shell(&webview)?;
    crate::timetable_review::commit(&app, &draft_id, expected_draft_revision, &request_id)
}
#[tauri::command]
pub fn timetable_discard(
    webview: tauri::Webview,
    app: AppHandle,
    draft_id: String,
) -> Result<(), String> {
    shell(&webview)?;
    crate::timetable_review::discard(&app, &draft_id);
    Ok(())
}
#[tauri::command]
pub fn timetable_upcoming(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
    from: String,
    days: u32,
) -> Result<crate::timetable::upcoming::UpcomingSessions, String> {
    shell(&webview)?;
    crate::timetable::upcoming::read(&app, &site_id, user_id, &from, days)
}
#[tauri::command]
pub fn timetable_reminder_set(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
    week_key: String,
    uid: String,
    start_at: Option<i64>,
) -> Result<(), String> {
    shell(&webview)?;
    use crate::timetable::{code, supported_site, upcoming::now_seconds};
    if !cfg!(target_os = "macos") {
        return Err("TIMETABLE_REMINDER_UNAVAILABLE".into());
    }
    supported_site(&app, &site_id, user_id)?;
    let state = app.state::<AppState>();
    let store = state.store.lock().map_err(|_| code::STORAGE)?;
    store
        .set_timetable_reminder(&site_id, user_id, &week_key, &uid, start_at, now_seconds())
        .map_err(|error| {
            match error {
                md_store::PickError::Account => code::ACCOUNT_CHANGED,
                md_store::PickError::Event => "TIMETABLE_REMINDER_SESSION_MISSING",
                md_store::PickError::Passed => "TIMETABLE_REMINDER_PASSED",
                md_store::PickError::Storage => code::STORAGE,
            }
            .into()
        })
}
#[tauri::command]
pub fn timetable_weeks(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
) -> Result<Vec<md_store::WeekSummary>, String> {
    shell(&webview)?;
    crate::timetable_review::weeks(&app, &site_id, user_id)
}
#[tauri::command]
pub fn timetable_week(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
    week_key: String,
) -> Result<crate::timetable_review::WeekView, String> {
    shell(&webview)?;
    crate::timetable_review::week_view(&app, &site_id, user_id, &week_key)
}
#[tauri::command]
pub async fn timetable_edit(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
    week_key: String,
    expected_week_revision: i64,
) -> Result<crate::timetable_review::WeekView, String> {
    shell(&webview)?;
    crate::timetable_review::edit(&app, &site_id, user_id, &week_key, expected_week_revision).await
}
#[tauri::command]
pub fn timetable_remove(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
    week_key: String,
    expected_week_revision: i64,
) -> Result<(), String> {
    shell(&webview)?;
    crate::timetable_review::remove(&app, &site_id, user_id, &week_key, expected_week_revision)
}
#[tauri::command]
pub fn timetable_preferences(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
) -> Result<md_inspcal::request::Options, String> {
    shell(&webview)?;
    crate::timetable_review::preferences_get(&app, &site_id, user_id)
}
#[tauri::command]
pub fn timetable_preferences_set(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
    options: md_inspcal::request::Options,
) -> Result<(), String> {
    shell(&webview)?;
    crate::timetable_review::preferences_set(&app, &site_id, user_id, options)
}
#[tauri::command]
#[allow(clippy::too_many_arguments)] // Tauri passes each IPC field as an argument.
pub fn timetable_open_link(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
    week_key: String,
    draft_id: Option<String>,
    uid: String,
    index: usize,
) -> Result<crate::timetable_review::Opened, String> {
    shell(&webview)?;
    crate::timetable_review::open_link(
        &app,
        &site_id,
        user_id,
        &week_key,
        draft_id.as_deref(),
        &uid,
        index,
    )
}
#[tauri::command]
pub fn timetable_export(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
    week_key: String,
    expected_week_revision: i64,
    calendar: bool,
) -> Result<crate::timetable_review::ExportedWeek, String> {
    shell(&webview)?;
    let result = crate::timetable_review::export(
        &app,
        &site_id,
        user_id,
        &week_key,
        expected_week_revision,
        calendar,
    );
    #[cfg(debug_assertions)]
    if let Err(code) = &result {
        eprintln!("timetable export refused: {code}");
    }
    result
}
#[tauri::command]
pub fn timetable_calendar(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
) -> Result<crate::timetable_calendar::CalendarStatus, String> {
    shell(&webview)?;
    crate::timetable_calendar::calendar_status(&app, &site_id, user_id)
}
#[tauri::command]
pub async fn timetable_calendar_enable(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
) -> Result<crate::timetable_calendar::Synced, String> {
    shell(&webview)?;
    // Waits for the macOS permission prompt and the first sync.
    tauri::async_runtime::spawn_blocking(move || {
        let result = crate::timetable_calendar::enable(&app, &site_id, user_id);
        if result.is_ok() {
            crate::timetable::upcoming::changed(&app);
        }
        result
    })
    .await
    .map_err(|_| "CALENDAR_FAILED".to_owned())?
}
#[tauri::command]
pub fn timetable_calendar_disable(
    webview: tauri::Webview,
    app: AppHandle,
    site_id: String,
    user_id: i64,
) -> Result<(), String> {
    shell(&webview)?;
    crate::timetable_calendar::disable(&app, &site_id, user_id)?;
    crate::timetable::upcoming::changed(&app);
    Ok(())
}
