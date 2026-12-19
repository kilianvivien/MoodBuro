//! One cancellable worker per saved account. No credentials enter IPC/events.
use crate::AppState;
use serde::Serialize;
use std::{collections::HashMap, sync::Arc, time::Duration};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub site_id: String,
    pub unread: u64,
    /// Unread conversations included in `unread`; the inbox lists notifications only.
    pub messages: u64,
    pub connection: &'static str,
}
pub struct Worker {
    generation: uuid::Uuid,
    task: tauri::async_runtime::JoinHandle<()>,
    wake: Arc<tokio::sync::Notify>,
    status: Status,
}
pub type Workers = HashMap<String, Worker>;

pub fn install_click_handler(app: &AppHandle) -> tauri_plugin_notification::Result<()> {
    let handle = app.clone();
    app.notification().on_action(move |action| {
        let notification = action.notification();
        if notification
            .and_then(|n| n.extra().get("kind"))
            .and_then(|v| v.as_str())
            == Some("download")
        {
            crate::tray::show(&handle);
            crate::menus::show_local_view(&handle, "downloads");
            let id = notification
                .and_then(|n| n.extra().get("downloadId"))
                .and_then(|v| v.as_str());
            if let Some(id) = id {
                use tauri_plugin_opener::OpenerExt;
                // The saved row and path are revalidated; active-content files still require shell confirmation.
                let result = match action.action_id() {
                    "download-open" => {
                        crate::downloads::path(&handle, id, false, true).and_then(|p| {
                            handle
                                .opener()
                                .open_path(p.to_string_lossy(), None::<&str>)
                                .map_err(|_| "Could not open this downloaded file.".into())
                        })
                    }
                    "download-reveal" => crate::downloads::path(&handle, id, false, false)
                        .and_then(|p| {
                            handle
                                .opener()
                                .reveal_item_in_dir(p)
                                .map_err(|_| "Could not show this downloaded file.".into())
                        }),
                    _ => Ok(()),
                };
                if let Err(error) = result {
                    let _ = handle.emit_to("shell", "shell://error", error);
                }
            }
            return;
        }
        if action.action_id() == MARK_READ {
            mark_read_action(&handle, notification);
            return;
        }
        // "Open" does what a click on the notification does.
        if action.action_id() != "tap" && action.action_id() != OPEN {
            return;
        }
        let extra = |key| {
            notification
                .and_then(|n| n.extra().get(key))
                .and_then(|value| value.as_str())
        };
        if extra("kind") == Some("app-update") {
            crate::updates::show_settings(&handle);
            return;
        }
        if extra("kind") == Some("timetable") {
            if let (Some(site), Some(user), Some(week), Some(uid), Some(start)) = (
                extra("siteId"),
                extra("userId").and_then(|s| s.parse().ok()),
                extra("weekKey"),
                extra("uid"),
                extra("start").and_then(|s| s.parse().ok()),
            ) {
                if let Err(error) =
                    crate::timetable::upcoming::open_reminder(&handle, site, user, week, uid, start)
                {
                    crate::tray::show(&handle);
                    let _ = handle.emit_to("shell", "shell://error", error);
                }
            }
            return;
        }
        if action
            .notification()
            .and_then(|n| n.extra().get("kind"))
            .and_then(|v| v.as_str())
            == Some("reminder")
        {
            crate::tray::show(&handle);
            crate::menus::show_local_view(&handle, "agenda");
            return;
        }
        let id = action
            .notification()
            .and_then(|n| n.extra().get("siteId"))
            .and_then(|v| v.as_str())
            .map(str::to_owned);
        let app = handle.clone();
        tauri::async_runtime::spawn(async move {
            crate::tray::show(&app);
            if let Some(id) = id {
                if crate::commands::restore_site(&app, &id).await.is_ok() {
                    // Fallback routing never follows a server-supplied notification URL.
                    let base = app
                        .state::<AppState>()
                        .store
                        .lock()
                        .expect("store")
                        .sites()
                        .unwrap_or_default()
                        .into_iter()
                        .find(|s| s.id == id)
                        .and_then(|s| md_moodle::normalize_site(&s.wwwroot).ok());
                    if let (Some(base), Some(view)) = (base, app.get_webview(&format!("site-{id}")))
                    {
                        if let Ok(url) = base.join("message/output/popup/notifications.php") {
                            let _ = view.navigate(url);
                        }
                        let _ = app.emit_to("shell", "sites://changed", id);
                    }
                } else {
                    let _ = crate::windows::hide_sites(&app);
                    let _ = app.emit_to("shell", "shell://navigate", "settings");
                }
            }
        });
    })
}

/// The actions of an individual Moodle notification (MAC-3).
const OPEN: &str = "moodle-open";
const MARK_READ: &str = "moodle-read";

/// Registers the Moodle notification actions in the current language and returns the
/// action type to attach. macOS tells actions apart by title, so the two titles differ.
fn moodle_actions(app: &AppHandle, fr: bool) -> &'static str {
    use tauri_plugin_notification::{Action, ActionType};
    let category = if fr { "moodle-fr" } else { "moodle-en" };
    let _ = app
        .notification()
        .register_action_types(vec![ActionType::builder(category)
            .actions(vec![
                Action::builder(OPEN, if fr { "Ouvrir" } else { "Open" })
                    .foreground(true)
                    .build(),
                Action::builder(
                    MARK_READ,
                    if fr {
                        "Marquer comme lue"
                    } else {
                        "Mark as Read"
                    },
                )
                .build(),
            ])
            .build()]);
    category
}

/// What Mark as Read acts on: the organisation, the Moodle user the alert was shown for,
/// and the notification.
fn read_target(extra: impl Fn(&str) -> Option<String>) -> Option<(String, i64, i64)> {
    Some((
        extra("siteId")?,
        extra("userId")?.parse().ok()?,
        extra("notificationId")?.parse().ok()?,
    ))
}

/// Marks one notification read through the inbox's own path, which checks the saved
/// account, the cached notification and Moodle's answer. An alert shown for another
/// Moodle user, or for a notification no longer cached, does nothing.
fn mark_read_action(
    app: &AppHandle,
    notification: Option<&tauri_plugin_notification::ActiveNotification>,
) {
    let Some((site, user, id)) = read_target(|key| {
        notification
            .and_then(|n| n.extra().get(key))
            .and_then(|v| v.as_str())
            .map(str::to_owned)
    }) else {
        return;
    };
    let current = app
        .state::<AppState>()
        .store
        .lock()
        .ok()
        .and_then(|store| store.sites().ok())
        .is_some_and(|sites| sites.iter().any(|s| s.id == site && s.user_id == user));
    if !current {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // Success wakes the worker, whose next poll refreshes the inbox and counts.
        if let Err(error) = crate::library::mark_read(&app, &site, Some(id)).await {
            crate::tray::show(&app);
            crate::menus::show_local_view(&app, "inbox");
            let _ = app.emit_to("shell", "shell://error", error);
        }
    });
}

/// The diagnostics line for an organisation's new connection state; one per change,
/// never naming the organisation.
fn connection_change(connection: &str) -> Option<&'static str> {
    Some(match connection {
        "online" => "check succeeded",
        "offline" => "check failed: offline",
        "reauth" => "check failed: sign-in expired",
        "error" => "check failed: error",
        _ => return None,
    })
}

pub fn statuses(app: &AppHandle) -> Vec<Status> {
    app.state::<AppState>()
        .workers
        .lock()
        .expect("workers")
        .values()
        .map(|w| w.status.clone())
        .collect()
}
pub fn publish(app: &AppHandle) {
    let statuses = statuses(app);
    let total = statuses
        .iter()
        .fold(0_u64, |n, s| n.saturating_add(s.unread));
    let _ = app.emit_to("shell", "unread://changed", &statuses);
    if let Some(window) = app.get_window("main") {
        let _ = window.set_badge_count(if total == 0 {
            None
        } else {
            Some(total.min(i64::MAX as u64) as i64)
        });
    }
    let _ = crate::tray::refresh(app, &statuses);
}
pub fn check_now(app: &AppHandle) {
    for worker in app
        .state::<AppState>()
        .workers
        .lock()
        .expect("workers")
        .values()
    {
        worker.wake.notify_one();
    }
}
/// Asks one organisation's worker to poll now (after a read-state change).
pub fn wake(app: &AppHandle, id: &str) {
    if let Some(worker) = app
        .state::<AppState>()
        .workers
        .lock()
        .expect("workers")
        .get(id)
    {
        worker.wake.notify_one();
    }
}
pub fn stop(app: &AppHandle, id: &str) {
    if let Some(worker) = app
        .state::<AppState>()
        .workers
        .lock()
        .expect("workers")
        .remove(id)
    {
        worker.task.abort();
    }
    publish(app);
}
pub fn start(app: &AppHandle, site: md_store::Site) {
    stop(app, &site.id);
    let state = app.state::<AppState>();
    let previous = state
        .store
        .lock()
        .expect("store")
        .notification_state(&site.id)
        .ok()
        .flatten();
    let wake = Arc::new(tokio::sync::Notify::new());
    let generation = uuid::Uuid::new_v4();
    // Hold the map until insertion so even an immediate response sees its worker.
    let mut workers = state.workers.lock().expect("workers");
    let handle = app.clone();
    let id = site.id.clone();
    let signal = wake.clone();
    let task = tauri::async_runtime::spawn(async move {
        run(handle, site, generation, signal, previous.map(|p| p.0)).await;
    });
    workers.insert(
        id.clone(),
        Worker {
            generation,
            task,
            wake,
            status: Status {
                site_id: id,
                unread: previous.map_or(0, |p| p.1),
                messages: 0,
                connection: "checking",
            },
        },
    );
    drop(workers);
    publish(app);
}

async fn run(
    app: AppHandle,
    site: md_store::Site,
    generation: uuid::Uuid,
    wake: Arc<tokio::sync::Notify>,
    mut checkpoint: Option<i64>,
) {
    let client = match md_moodle::normalize_site(&site.wwwroot).and_then(md_moodle::Client::shared)
    {
        Ok(client) => client,
        Err(_) => return,
    };
    let mut token = None;
    let mut failures: u32 = 0;
    loop {
        let credentials = if token.is_some() {
            Ok(())
        } else {
            match md_secrets::get_optional(&site.id, md_secrets::Kind::Token) {
                Ok(Some(value)) => {
                    token = Some(value);
                    Ok(())
                }
                Ok(None) => Err(md_moodle::Error::InvalidToken),
                Err(_) => Err(md_moodle::Error::WebServices),
            }
        };
        let result = match credentials {
            Ok(()) => {
                poll(
                    &client,
                    token.as_ref().expect("loaded credentials"),
                    site.user_id,
                    checkpoint,
                )
                .await
            }
            Err(error) => Err(error),
        };
        let mut expired = false;
        {
            let state = app.state::<AppState>();
            let mut workers = state.workers.lock().expect("workers");
            let Some(worker) = workers
                .get_mut(&site.id)
                .filter(|w| w.generation == generation)
            else {
                return;
            };
            let before = worker.status.connection;
            match result {
                Ok((notifications, messages, response)) => {
                    let unread = notifications.saturating_add(messages);
                    let batch = md_notifier::batch(checkpoint, &response.notifications);
                    let items: Vec<_> = response
                        .notifications
                        .iter()
                        .map(|n| md_store::Notification {
                            id: n.id,
                            subject: n.subject.chars().take(256).collect(),
                            time_created: n.timecreated,
                            read: n.read,
                        })
                        .collect();
                    if state
                        .store
                        .lock()
                        .expect("store")
                        .save_notifications(&site.id, batch.checkpoint, unread, &items)
                        .is_ok()
                    {
                        checkpoint = Some(batch.checkpoint);
                        worker.status.unread = unread;
                        worker.status.messages = messages;
                        worker.status.connection = "online";
                        failures = 0;
                        let fr = crate::menus::is_french(
                            state
                                .store
                                .lock()
                                .expect("store")
                                .settings()
                                .unwrap_or_default()
                                .language,
                        );
                        let actions = moodle_actions(&app, fr);
                        // Bounded, plain-text OS delivery; never include HTML, URLs or tokens.
                        for item in batch.alerts.iter().take(5) {
                            let body: String = item
                                .subject
                                .chars()
                                .filter(|c| !c.is_control())
                                .take(200)
                                .collect();
                            let _ = app
                                .notification()
                                .builder()
                                .title(&site.name)
                                .extra("siteId", &site.id)
                                .extra("userId", site.user_id.to_string())
                                .extra("notificationId", item.id.to_string())
                                .action_type_id(actions)
                                .body(body)
                                .show();
                        }
                        if batch.alerts.len() > 5 {
                            let count = batch.alerts.len() - 5;
                            // The summary stands for several notifications: no actions.
                            let body = if fr {
                                format!("+{count} autres notifications")
                            } else {
                                format!("+{count} more notifications")
                            };
                            let _ = app
                                .notification()
                                .builder()
                                .title(&site.name)
                                .extra("siteId", &site.id)
                                .body(body)
                                .show();
                        }
                    } else {
                        failures = failures.saturating_add(1);
                        worker.status.connection = "error";
                    }
                }
                Err(error) => {
                    failures = failures.saturating_add(1);
                    expired = matches!(error, md_moodle::Error::InvalidToken);
                    worker.status.connection = if expired {
                        "reauth"
                    } else if matches!(error, md_moodle::Error::Network) {
                        "offline"
                    } else {
                        "error"
                    };
                }
            }
            if worker.status.connection != before {
                if let Some(message) = connection_change(worker.status.connection) {
                    crate::diagnostics::record(
                        crate::diagnostics::Category::Notifications,
                        message,
                    );
                }
            }
        }
        publish(&app);
        if expired {
            let _ = app.emit_to("shell", "auth://needed", &site.id);
            return; // Reconnect replaces this worker; check-now never retries invalid credentials.
        }
        // A suspended Mac resumes with one poll, not a burst of missed interval ticks.
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(md_notifier::retry_seconds(failures))) => {},
            _ = wake.notified() => {},
        }
    }
}
/// Counts plus every popup notification newer than `checkpoint`, paging back at most
/// `MAX_PAGES` so a burst between polls is not skipped. Beyond that budget the
/// checkpoint still moves to the newest item, and the overflow is summarised.
async fn poll(
    client: &md_moodle::Client,
    token: &str,
    user: i64,
    checkpoint: Option<i64>,
) -> Result<(u64, u64, md_moodle::PopupNotifications), md_moodle::Error> {
    let notifications = client.unread_notifications(token, user).await?;
    let conversations = client.unread_conversations(token, user).await?;
    let mut items = client.popup_notifications(token, user, 0).await?;
    let mut page = items.notifications.len();
    let mut pages = 1;
    while pages < md_notifier::MAX_PAGES
        && md_notifier::needs_next_page(
            checkpoint,
            &items.notifications[items.notifications.len() - page..],
            md_moodle::POPUP_PAGE,
        )
    {
        let next = client
            .popup_notifications(token, user, items.notifications.len())
            .await?;
        page = next.notifications.len();
        pages += 1;
        items.notifications.extend(next.notifications);
    }
    Ok((notifications, conversations, items))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_changes_have_fixed_diagnostics_text() {
        assert_eq!(connection_change("online"), Some("check succeeded"));
        assert_eq!(
            connection_change("reauth"),
            Some("check failed: sign-in expired")
        );
        assert_eq!(connection_change("checking"), None);
    }

    #[test]
    fn mark_read_needs_the_site_user_and_a_numeric_notification() {
        let extras = |pairs: &'static [(&'static str, &'static str)]| {
            move |key: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        assert_eq!(
            read_target(extras(&[
                ("siteId", "site"),
                ("userId", "7"),
                ("notificationId", "42")
            ])),
            Some(("site".into(), 7, 42))
        );
        // The "+N more" summary and older alerts carry no notification or user.
        assert_eq!(read_target(extras(&[("siteId", "site")])), None);
        assert_eq!(
            read_target(extras(&[
                ("siteId", "site"),
                ("userId", "7"),
                ("notificationId", "1;2")
            ])),
            None
        );
        assert_eq!(
            read_target(extras(&[("siteId", "site"), ("notificationId", "42")])),
            None
        );
    }
}
