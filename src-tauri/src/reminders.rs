//! Local reminders only while the process runs; no scheduled OS delivery while quit.
use crate::AppState;
use std::{
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
#[derive(Default)]
pub struct Signals {
    refresh: Arc<tokio::sync::Notify>,
}
pub fn wake(app: &AppHandle) {
    app.state::<Signals>().refresh.notify_one();
}
pub fn changed(app: &AppHandle) {
    let _ = app.emit_to("shell", "reminders://changed", ());
}
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |t| t.as_secs() as i64)
}
pub fn list(app: &AppHandle) -> Result<Vec<md_store::ReminderSettings>, String> {
    app.state::<AppState>()
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?
        .reminders()
        .map_err(|_| "Could not read reminder settings.".into())
}
pub fn set(app: &AppHandle, site: &str, user: i64, hour: bool, day: bool) -> Result<(), String> {
    app.state::<AppState>()
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?
        .set_reminders(site, user, hour, day, now())
        .map_err(|_| {
            "Could not save reminder settings. Reopen the agenda for the current account."
        })?;
    wake(app);
    changed(app);
    Ok(())
}
/// One-off reminders on single deadlines, soonest first.
pub fn picks(app: &AppHandle) -> Result<Vec<md_store::ReminderPick>, String> {
    app.state::<AppState>()
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?
        .reminder_picks()
        .map_err(|_| "Could not read reminder settings.".into())
}
/// Adds or removes a one-off reminder `offset` seconds before one cached deadline.
pub fn pick(
    app: &AppHandle,
    site: &str,
    user: i64,
    event: i64,
    offset: i64,
    on: bool,
) -> Result<(), String> {
    {
        let state = app.state::<AppState>();
        let store = state
            .store
            .lock()
            .map_err(|_| "Site storage unavailable.")?;
        if on {
            store
                .add_reminder_pick(site, user, event, offset, now())
                .map_err(|error| match error {
                    md_store::PickError::Passed => {
                        "It is too late to be reminded of this deadline at that time."
                    }
                    md_store::PickError::Event => {
                        "This deadline is not available for reminders. Refresh the agenda."
                    }
                    _ => "Could not save the reminder. Reopen the agenda for the current account.",
                })?;
        } else {
            store
                .remove_reminder_pick(site, user, event, offset)
                .map_err(|_| {
                    "Could not save the reminder. Reopen the agenda for the current account."
                })?;
        }
    }
    // A reminder only fires from an agenda refreshed after it was asked for.
    wake(app);
    changed(app);
    Ok(())
}
const AWAKE: u8 = 0;
const SLEEPING: u8 = 1;
const WOKE: u8 = 2;

#[cfg(target_os = "macos")]
fn observe_power(power: &Arc<AtomicU8>) {
    use objc2_app_kit::{
        NSWorkspace, NSWorkspaceDidWakeNotification, NSWorkspaceWillSleepNotification,
    };
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    // The workspace center retains these observers for the lifetime of the app.
    // The blocks are safe on the posting thread: they only update an atomic.
    unsafe {
        for (notice, next) in [
            (NSWorkspaceWillSleepNotification, SLEEPING),
            (NSWorkspaceDidWakeNotification, WOKE),
        ] {
            let power = power.clone();
            let block = block2::RcBlock::new(move |_| power.store(next, Ordering::Release));
            let _ =
                center.addObserverForName_object_queue_usingBlock(Some(notice), None, None, &block);
        }
    }
}

pub fn install(app: &AppHandle) {
    app.manage(Signals::default());
    let power = Arc::new(AtomicU8::new(AWAKE));
    #[cfg(target_os = "macos")]
    observe_power(&power);
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut last = now();
        let mut fresh_after = last;
        let mut tick = std::time::Instant::now();
        loop {
            tokio::time::sleep(Duration::from_secs(15)).await;
            let previous_power = power
                .compare_exchange(WOKE, AWAKE, Ordering::AcqRel, Ordering::Acquire)
                .unwrap_or_else(|current| current);
            if previous_power == SLEEPING {
                continue;
            }
            let current = now();
            let elapsed = tick.elapsed().as_secs();
            tick = std::time::Instant::now();
            if previous_power == WOKE || clock_gap(last, current, elapsed) {
                // Wake or clock jump: discard missed reminders and require a new snapshot.
                fresh_after = current;
                last = current;
                wake(&handle);
                changed(&handle);
                continue;
            }
            deliver(&handle, last, current, fresh_after);
            last = current;
        }
    });
    let handle = app.clone();
    let signal = app.state::<Signals>().refresh.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let mut accounts: Vec<(String, i64)> = list(&handle)
                .unwrap_or_default()
                .into_iter()
                .filter(|s| s.hour || s.day)
                .map(|s| (s.site_id, s.user_id))
                .collect();
            // One-off reminders need a fresh agenda too, even with the setting off.
            let picked = handle
                .state::<AppState>()
                .store
                .lock()
                .ok()
                .and_then(|store| store.reminder_pick_accounts().ok())
                .unwrap_or_default();
            for account in picked {
                if !accounts.contains(&account) {
                    accounts.push(account);
                }
            }
            for (site_id, user_id) in accounts {
                let error =
                    crate::library::refresh_agenda_for_user(&handle, &site_id, Some(user_id))
                        .await
                        .err();
                let state = handle.state::<AppState>();
                if let Ok(store) = state.store.lock() {
                    let _ = store.reminder_refresh_result(&site_id, user_id, error.as_deref());
                }
                changed(&handle);
            }
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(300)) => {},
                _ = signal.notified() => {},
            }
        }
    });
}
fn clock_gap(last: i64, current: i64, elapsed: u64) -> bool {
    let wall = current.saturating_sub(last);
    !(0..=60).contains(&wall) || (wall as u64).abs_diff(elapsed) > 5
}

fn deliver(app: &AppHandle, last: i64, now: i64, fresh_after: i64) {
    let state = app.state::<AppState>();
    // Keep account/prefs stable through claim and native notification attempts.
    let Ok(store) = state.store.lock() else {
        return;
    };
    let mut items = store
        .claim_reminders(last, now, fresh_after)
        .unwrap_or_default();
    // After the organisation-wide claim, so a deadline both cover is announced once.
    items.extend(
        store
            .claim_reminder_picks(last, now, fresh_after)
            .unwrap_or_default(),
    );
    let sessions = store
        .claim_timetable_reminders(last, now)
        .unwrap_or_default();
    if items.is_empty() && sessions.is_empty() {
        return;
    }
    let french = crate::menus::is_french(store.settings().unwrap_or_default().language);
    for item in items.iter().take(5) {
        let when = match (item.offset, french) {
            (86400, false) => "Due in 24 hours",
            (86400, true) => "Échéance dans 24 heures",
            (_, false) => "Due in 1 hour",
            (_, true) => "Échéance dans 1 heure",
        };
        let body = format!("{when} · {}", md_moodle::plain_text(&item.name, 200));
        if app
            .notification()
            .builder()
            .title(md_moodle::plain_text(&item.site_name, 100))
            .body(body)
            .extra("kind", "reminder")
            .show()
            .is_err()
        {
            let _ = store.reminder_delivery_failed(&item.site_id, item.user_id);
        }
    }
    if items.len() > 5 {
        let count = items.len() - 5;
        let body = if french {
            format!("{count} autres échéances. Ouvrez l’agenda pour les consulter.")
        } else {
            format!("{count} more deadlines. Open the agenda to review them.")
        };
        if app
            .notification()
            .builder()
            .title("MoodBuro")
            .body(body)
            .extra("kind", "reminder")
            .show()
            .is_err()
        {
            for item in items.iter().skip(5) {
                let _ = store.reminder_delivery_failed(&item.site_id, item.user_id);
            }
        }
    }
    for item in sessions {
        let Some(start) = item.session.start_at else {
            continue;
        };
        let saved = crate::timetable::upcoming::SavedSession::read(&item.session);
        let card = saved.card(&item.session);
        let when = match (french, card.tentative) {
            (false, false) => "Session starts in 1 hour",
            (false, true) => "Tentative session starts in 1 hour",
            (true, false) => "Séance dans 1 heure",
            (true, true) => "Séance provisoire dans 1 heure",
        };
        let mut body = format!("{when} · {}", saved.title());
        if let Some(room) = card.location {
            body.push_str(" · ");
            body.push_str(&room);
        }
        if app
            .notification()
            .builder()
            .title(md_moodle::plain_text(&item.site_name, 100))
            .body(body)
            .extra("kind", "timetable")
            .extra("siteId", item.site_id)
            .extra("userId", item.user_id.to_string())
            .extra("weekKey", item.week_key)
            .extra("uid", item.session.uid)
            .extra("start", start.to_string())
            .show()
            .is_err()
        {
            // As with deadline reminders, keep the claim to avoid a duplicate attempt.
            eprintln!("Could not deliver a timetable reminder.");
        }
    }
    drop(store);
    changed(app);
}

#[cfg(test)]
mod tests {
    #[test]
    fn polling_skips_sleep_and_wall_clock_gaps() {
        use super::clock_gap;
        assert!(!clock_gap(100, 115, 15));
        assert!(!clock_gap(100, 116, 15));
        assert!(clock_gap(100, 99, 15));
        assert!(clock_gap(100, 161, 61));
        assert!(clock_gap(100, 123, 15));
    }
}
