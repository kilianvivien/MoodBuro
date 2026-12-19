//! The Dock icon's menu (PRD MAC-2): the next timetable session, pinned and recently
//! opened courses, and Quick Open.
//!
//! The entries are rebuilt from cached data whenever the menu-bar menu is
//! (`tray::refresh`), so showing the menu never reads the store or calls Moodle.
//! On macOS, `-[NSApplicationDelegate applicationDockMenu:]` is added at run time to
//! Tao's application delegate, which does not implement it; nothing is replaced.
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// A choice, dispatched by `activate` with its identifier.
    Item {
        id: String,
        title: String,
    },
    /// A disabled section title.
    Heading(String),
    Separator,
}

/// The current entries, replaced as a whole by `set`.
static ENTRIES: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

const QUICK_OPEN: &str = "dock-quick-open";
const COURSE_PREFIX: &str = "dock-course:";
/// At most this many pinned, and then recent, courses.
const COURSES: usize = 5;

pub fn set(entries: Vec<Entry>) {
    if let Ok(mut current) = ENTRIES.lock() {
        *current = entries;
    }
}

fn snapshot() -> Vec<Entry> {
    ENTRIES.lock().map(|e| e.clone()).unwrap_or_default()
}

fn course_id(course: &md_store::Course) -> String {
    format!("{COURSE_PREFIX}{}:{}", course.site_id, course.id)
}

/// The menu for the next sessions (`(id, title)` from the menu-bar menu), the cached
/// courses and recently opened ones. `site_label` names an organisation when there is
/// more than one.
pub fn entries(
    fr: bool,
    sessions: &[(String, String)],
    courses: &[md_store::Course],
    recent: &[md_store::Course],
    site_label: impl Fn(&str) -> Option<String>,
) -> Vec<Entry> {
    let text = |en: &str, french: &str| if fr { french } else { en }.to_owned();
    let title = |course: &md_store::Course| {
        let name = crate::tray::compact(&course.name, 40);
        match site_label(&course.site_id) {
            Some(site) => format!("{name} — {site}"),
            None => name,
        }
    };
    let mut items = Vec::new();
    for (id, title) in sessions {
        items.push(Entry::Item {
            id: id.clone(),
            title: title.clone(),
        });
    }
    let pinned: Vec<_> = courses.iter().filter(|c| c.pinned).take(COURSES).collect();
    let recent: Vec<_> = recent
        .iter()
        .filter(|r| {
            !pinned
                .iter()
                .any(|p| p.site_id == r.site_id && p.id == r.id)
        })
        .take(COURSES)
        .collect();
    for (heading, list) in [
        (text("Pinned Courses", "Cours épinglés"), pinned),
        (text("Recent Courses", "Cours récents"), recent),
    ] {
        if list.is_empty() {
            continue;
        }
        if !items.is_empty() {
            items.push(Entry::Separator);
        }
        items.push(Entry::Heading(heading));
        for course in list {
            items.push(Entry::Item {
                id: course_id(course),
                title: title(course),
            });
        }
    }
    if !items.is_empty() {
        items.push(Entry::Separator);
    }
    items.push(Entry::Item {
        id: QUICK_OPEN.into(),
        title: text("Quick Open…", "Ouverture rapide…"),
    });
    items
}

/// Runs a chosen entry. Identifiers come from `entries`, never from outside the app, and
/// each target is revalidated by the code it reaches.
pub fn activate(app: &AppHandle, id: &str) {
    // Sessions reuse the menu-bar identifiers and their account checks.
    if crate::timetable::upcoming::handle_tray_menu(app, id) {
        return;
    }
    crate::tray::show(app);
    if id == QUICK_OPEN {
        crate::menus::show_local_view(app, "quick-open");
        return;
    }
    let Some((site, course)) = id
        .strip_prefix(COURSE_PREFIX)
        .and_then(|rest| rest.rsplit_once(':'))
        .and_then(|(site, course)| Some((site.to_owned(), course.parse::<i64>().ok()?)))
    else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        match crate::library::open_page(&app, &site, "course", Some(course)).await {
            Ok(()) => {
                let _ = app.emit_to("shell", "navigation://site-opened", site);
            }
            Err(error) => {
                crate::menus::show_local_view(&app, "courses");
                let _ = app.emit_to("shell", "shell://error", error);
            }
        }
    });
}

#[cfg(target_os = "macos")]
mod native {
    use super::Entry;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Imp, NSObject, Sel};
    use objc2::{define_class, msg_send, sel, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
    use objc2_foundation::NSString;
    use std::cell::RefCell;
    use std::sync::OnceLock;
    use tauri::AppHandle;

    static APP: OnceLock<AppHandle> = OnceLock::new();

    thread_local! {
        static TARGET: RefCell<Option<Retained<MenuTarget>>> = const { RefCell::new(None) };
        /// The identifiers of the menu last shown, by item tag.
        static SHOWN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "MoodBuroDockMenuTarget"]
        struct MenuTarget;
        impl MenuTarget {
            #[unsafe(method(chooseDockItem:))]
            fn choose(&self, sender: &NSMenuItem) {
                let id = usize::try_from(sender.tag())
                    .ok()
                    .and_then(|tag| SHOWN.with(|shown| shown.borrow().get(tag).cloned()));
                if let (Some(id), Some(app)) = (id, APP.get()) {
                    super::activate(app, &id);
                }
            }
        }
    );

    fn ns(text: &str) -> Retained<NSString> {
        NSString::from_str(text)
    }

    fn build(mtm: MainThreadMarker) -> Retained<NSMenu> {
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        let mut shown = Vec::new();
        for entry in super::snapshot() {
            let item = match entry {
                Entry::Separator => NSMenuItem::separatorItem(mtm),
                Entry::Heading(title) => {
                    let item = unsafe {
                        NSMenuItem::initWithTitle_action_keyEquivalent(
                            mtm.alloc(),
                            &ns(&title),
                            None,
                            &ns(""),
                        )
                    };
                    item.setEnabled(false);
                    item
                }
                Entry::Item { id, title } => {
                    let item = unsafe {
                        NSMenuItem::initWithTitle_action_keyEquivalent(
                            mtm.alloc(),
                            &ns(&title),
                            Some(sel!(chooseDockItem:)),
                            &ns(""),
                        )
                    };
                    TARGET.with(|target| unsafe {
                        item.setTarget(target.borrow().as_deref().map(|t| t as &AnyObject))
                    });
                    item.setTag(shown.len() as isize);
                    item.setEnabled(true);
                    shown.push(id);
                    item
                }
            };
            menu.addItem(&item);
        }
        SHOWN.with(|s| *s.borrow_mut() = shown);
        menu
    }

    extern "C-unwind" fn dock_menu(_this: &AnyObject, _cmd: Sel, _app: &AnyObject) -> *mut NSMenu {
        let Some(mtm) = MainThreadMarker::new() else {
            return std::ptr::null_mut();
        };
        Retained::autorelease_return(build(mtm))
    }

    /// Adds `applicationDockMenu:` to the application delegate's class. Idempotent.
    pub fn install(app: &AppHandle) {
        let _ = APP.set(app.clone());
        let _ = app.run_on_main_thread(|| {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            let Some(delegate) = NSApplication::sharedApplication(mtm).delegate() else {
                return;
            };
            let object: &AnyObject = delegate.as_ref();
            let class = object.class();
            let responds: bool =
                unsafe { msg_send![object, respondsToSelector: sel!(applicationDockMenu:)] };
            if responds {
                // A future Tao (or an earlier call) handles it already.
                return;
            }
            TARGET.with(|target| {
                if target.borrow().is_none() {
                    *target.borrow_mut() = Some(unsafe { msg_send![MenuTarget::alloc(mtm), init] });
                }
            });
            // SAFETY: the function matches `@@:@` (NSMenu*; self, _cmd, NSApplication*).
            let imp: Imp = unsafe {
                std::mem::transmute::<
                    extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> *mut NSMenu,
                    Imp,
                >(dock_menu)
            };
            unsafe {
                objc2::ffi::class_addMethod(
                    class as *const _ as *mut _,
                    sel!(applicationDockMenu:),
                    imp,
                    c"@@:@".as_ptr(),
                );
            }
        });
    }
}

#[cfg(target_os = "macos")]
pub use native::install;
#[cfg(not(target_os = "macos"))]
pub fn install(_app: &AppHandle) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn course(site: &str, id: i64, name: &str, pinned: bool) -> md_store::Course {
        md_store::Course {
            site_id: site.into(),
            id,
            name: name.into(),
            short_name: String::new(),
            pinned,
        }
    }

    fn titles(entries: &[Entry]) -> Vec<String> {
        entries
            .iter()
            .map(|e| match e {
                Entry::Item { title, .. } => title.clone(),
                Entry::Heading(title) => format!("# {title}"),
                Entry::Separator => "-".into(),
            })
            .collect()
    }

    #[test]
    fn empty_menu_offers_only_quick_open() {
        let entries = entries(false, &[], &[], &[], |_| None);
        assert_eq!(titles(&entries), vec!["Quick Open…"]);
        let entries = entries_fr();
        assert_eq!(titles(&entries), vec!["Ouverture rapide…"]);
    }

    fn entries_fr() -> Vec<Entry> {
        entries(true, &[], &[], &[], |_| None)
    }

    #[test]
    fn sessions_pins_and_recents_are_grouped_bounded_and_deduplicated() {
        let courses: Vec<_> = (1..=7)
            .map(|i| course("a", i, &format!("Pinned {i}"), true))
            .chain([course("a", 20, "Plain", false)])
            .collect();
        let recent = vec![
            course("a", 1, "Pinned 1", true),
            course("a", 20, "Plain", false),
            course("b", 30, "Elsewhere", false),
        ];
        let sessions = vec![("tray-timetable:x".to_owned(), "Law · 09:00".to_owned())];
        let entries = entries(false, &sessions, &courses, &recent, |site| {
            (site == "b").then(|| "Other".to_owned())
        });
        assert_eq!(
            titles(&entries),
            vec![
                "Law · 09:00",
                "-",
                "# Pinned Courses",
                "Pinned 1",
                "Pinned 2",
                "Pinned 3",
                "Pinned 4",
                "Pinned 5",
                "-",
                "# Recent Courses",
                "Plain",
                "Elsewhere — Other",
                "-",
                "Quick Open…",
            ]
        );
        assert!(entries.contains(&Entry::Item {
            id: "dock-course:b:30".into(),
            title: "Elsewhere — Other".into(),
        }));
        assert_eq!(
            entries.first(),
            Some(&Entry::Item {
                id: "tray-timetable:x".into(),
                title: "Law · 09:00".into()
            })
        );
    }

    #[test]
    fn long_course_names_are_shortened() {
        let long = "A".repeat(80);
        let entries = entries(false, &[], &[course("a", 1, &long, true)], &[], |_| None);
        let Entry::Item { title, .. } = &entries[1] else {
            panic!("course item expected");
        };
        assert_eq!(title.chars().count(), 40);
    }
}
