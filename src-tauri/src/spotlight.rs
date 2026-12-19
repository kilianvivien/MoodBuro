//! Only opaque identifiers and cached titles cross into Core Spotlight.
//! Resolve each click against current metadata, even on a cold launch.
use crate::{timetable::upcoming::SavedSession, AppState};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    ffi::{c_char, CStr},
    sync::OnceLock,
};
use tauri::{AppHandle, Manager};

static APP: OnceLock<AppHandle> = OnceLock::new();
extern "C" {
    fn mb_spotlight_install(callback: extern "C" fn(*const c_char));
    fn mb_spotlight_update(bytes: *const u8, length: usize);
}
extern "C" fn activate(key: *const c_char) {
    // The delegate passes a non-null NSString UTF8String valid for this call.
    if let (Some(app), Ok(id)) = (APP.get(), unsafe { CStr::from_ptr(key) }.to_str()) {
        if id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
            crate::links::receive_spotlight(app, id.to_owned());
        }
    }
}
pub fn install(app: &AppHandle) {
    let _ = APP.set(app.clone());
    // Tauri setup runs on the main thread with its application delegate installed.
    unsafe { mb_spotlight_install(activate) };
    refresh(app);
}

pub enum Target {
    Page {
        site: String,
        user: i64,
        link: String,
    },
    Session {
        site: String,
        user: i64,
        week: String,
        date: String,
        uid: String,
    },
}
type Snapshot = BTreeMap<String, (String, Target)>;
fn key(site: &md_store::Site, kind: &str, id: &str) -> String {
    let bytes = serde_json::to_vec(&(&site.id, site.user_id, kind, id)).expect("serializable key");
    format!("{:x}", Sha256::digest(bytes))
}
fn snapshot(store: &md_store::Store) -> Option<Snapshot> {
    let mut entries = Snapshot::new();
    let courses = store.courses().ok()?;
    let activities = store.activities().ok()?;
    for site in store.sites().ok()? {
        let Ok(base) = md_moodle::normalize_site(&site.wwwroot) else {
            continue;
        };
        let mut page = |kind: &str, id: i64, title: String, url: url::Url| {
            if let Some(rest) = url.as_str().strip_prefix("https://") {
                entries.insert(
                    key(&site, kind, &id.to_string()),
                    (
                        title,
                        Target::Page {
                            site: site.id.clone(),
                            user: site.user_id,
                            link: format!("moodledesk://{rest}"),
                        },
                    ),
                );
            }
        };
        for c in courses.iter().filter(|c| c.site_id == site.id) {
            if let Ok(url) = md_moodle::page_url(&base, md_moodle::Page::Course(c.id)) {
                page("course", c.id, c.name.clone(), url)
            }
        }
        for a in activities.iter().filter(|a| a.site_id == site.id) {
            if let Ok(url) = crate::library::activity_url(&base, &a.module, a.id) {
                page("activity", a.id, a.name.clone(), url)
            }
        }
        // A single account-scoped query skips cancelled sessions and avoids
        // loading the full parser output and saved choices for every week.
        for (week, row) in store
            .timetable_sessions_between(&site.id, site.user_id, "0001-01-01", "9999-12-31")
            .ok()?
        {
            let title = SavedSession::read(&row).title();
            if title == "—" {
                continue;
            }
            let id = key(&site, &format!("session:{week}"), &row.uid);
            entries.insert(
                id,
                (
                    title,
                    Target::Session {
                        site: site.id.clone(),
                        user: site.user_id,
                        week,
                        date: row.date,
                        uid: row.uid,
                    },
                ),
            );
        }
    }
    Some(entries)
}
pub fn resolve(app: &AppHandle, id: &str) -> Option<Target> {
    let state = app.state::<AppState>();
    let store = state.store.lock().ok()?;
    snapshot(&store)?.remove(id).map(|(_, target)| target)
}

pub fn refresh(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Serialize snapshot creation and delivery to prevent stale writes after sign-out.
        static UPDATES: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let Ok(_guard) = UPDATES.lock() else { return };
        let state = app.state::<AppState>();
        let Some(items) = state.store.lock().ok().and_then(|store| snapshot(&store)) else {
            return;
        };
        let titles: BTreeMap<_, _> = items
            .into_iter()
            .map(|(id, (title, _))| (id, title))
            .collect();
        if let Ok(data) = serde_json::to_vec(&titles) {
            // The native side copies the JSON synchronously.
            unsafe { mb_spotlight_update(data.as_ptr(), data.len()) };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn results_are_account_bound_and_use_validated_installation_paths() {
        let store = md_store::Store::open(":memory:").unwrap();
        let mut site = md_store::Site {
            id: "s".into(),
            wwwroot: "https://example.org/campus/".into(),
            name: "Example".into(),
            user_id: 1,
            full_name: "Test".into(),
        };
        store.insert(&site).unwrap();
        let course = md_store::Course {
            site_id: "s".into(),
            id: 3,
            name: "Course".into(),
            short_name: "C".into(),
            pinned: false,
        };
        store.save_courses("s", 1, &[course], 1).unwrap();
        let activity = md_store::Activity {
            site_id: "s".into(),
            id: 4,
            course_id: 3,
            module: "assign".into(),
            name: "Assignment".into(),
            refreshed_at: 1,
        };
        store
            .save_activities(
                "s",
                1,
                3,
                &[
                    activity.clone(),
                    md_store::Activity {
                        module: "../bad".into(),
                        id: 5,
                        ..activity
                    },
                ],
            )
            .unwrap();
        let items = snapshot(&store).unwrap();
        assert_eq!(items.len(), 2);
        let id = key(&site, "activity", "4");
        let Target::Page { link, .. } = &items[&id].1 else {
            panic!()
        };
        assert_eq!(
            link,
            "moodledesk://example.org/campus/mod/assign/view.php?id=4"
        );
        assert!(md_moodle::deep_link::Link::parse(link).is_ok());
        site.user_id = 2;
        store.update(&site).unwrap();
        assert_ne!(id, key(&site, "activity", "4"));
        assert!(snapshot(&store).unwrap().is_empty());
        store.remove("s").unwrap();
        assert!(snapshot(&store).unwrap().is_empty());
    }
}
