//! Saved sessions shared by Agenda, the toolbar and the tray.
use super::{account, code, supported_site, Source};
use crate::AppState;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

/// Shared display fields for the assistant and the saved-timetable surfaces.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionCard {
    pub date: String,
    pub last_date: String,
    pub start: Option<String>,
    pub end: Option<String>,
    pub location: Option<String>,
    pub all_day: bool,
    pub tentative: bool,
    pub remote: bool,
}

/// The display payload saved with each session (`md_inspcal::week::Session`).
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct SavedSession {
    title: String,
    pub module: Option<String>,
    pub location: Option<String>,
    pub location_note: Option<String>,
    pub speakers: Vec<String>,
    pub cohort_label: Option<String>,
    pub preparation: Option<String>,
    pub remote: bool,
    start: Option<String>,
    end: Option<String>,
}

/// Bounded, single-line text from a saved week.
pub(crate) fn clip(text: &str, limit: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    flat.chars().take(limit).collect()
}

impl SavedSession {
    pub fn read(row: &md_store::StoredSession) -> Self {
        serde_json::from_str(&row.payload).unwrap_or_default()
    }

    pub fn text(text: &Option<String>, limit: usize) -> Option<String> {
        text.as_deref()
            .map(|text| clip(text, limit))
            .filter(|text| !text.is_empty())
    }

    pub fn title(&self) -> String {
        let title = clip(&self.title, 200);
        if title.is_empty() {
            "—".into()
        } else {
            title
        }
    }

    pub fn card(&self, row: &md_store::StoredSession) -> SessionCard {
        SessionCard {
            date: row.date.clone(),
            last_date: row.last_date.clone(),
            start: (!row.all_day).then(|| Self::text(&self.start, 5)).flatten(),
            end: (!row.all_day).then(|| Self::text(&self.end, 5)).flatten(),
            location: Self::text(&self.location, 120)
                .or_else(|| Self::text(&self.location_note, 120)),
            all_day: row.all_day,
            tentative: row.tentative,
            remote: self.remote,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpcomingSession {
    pub week_key: String,
    pub uid: String,
    pub title: String,
    pub module: Option<String>,
    pub start_at: Option<i64>,
    pub end_at: Option<i64>,
    pub location_note: Option<String>,
    #[serde(flatten)]
    pub card: SessionCard,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpcomingSessions {
    pub has_saved_week: bool,
    pub coverage: Vec<(String, String)>,
    pub sessions: Vec<UpcomingSession>,
}

fn upcoming_range(from: &str, days: u32) -> Result<String, String> {
    let date = chrono::NaiveDate::parse_from_str(from, "%Y-%m-%d")
        .ok()
        .filter(|date| {
            (1..=31).contains(&days)
                && date.to_string() == from
                && from.len() == 10
                && from >= "0001-01-01"
        })
        .ok_or(code::INVALID_RANGE)?;
    date.checked_add_days(chrono::Days::new(u64::from(days - 1)))
        .map(|date| date.to_string())
        .filter(|until| until.len() == 10)
        .ok_or_else(|| code::INVALID_RANGE.into())
}

fn read_upcoming(
    store: &md_store::Store,
    site: &str,
    user: i64,
    from: &str,
    days: u32,
) -> Result<UpcomingSessions, String> {
    account(store, site, user)?;
    let until = upcoming_range(from, days)?;
    let coverage = store
        .timetable_coverage(site, user, from, &until)
        .map_err(|_| code::STORAGE)?;
    let sessions = store
        .timetable_sessions_between(site, user, from, &until)
        .map_err(|_| code::STORAGE)?
        .into_iter()
        .map(|(week_key, row)| {
            let saved = SavedSession::read(&row);
            UpcomingSession {
                week_key,
                card: saved.card(&row),
                uid: row.uid,
                title: saved.title(),
                module: SavedSession::text(&saved.module, 160),
                start_at: row.start_at,
                end_at: row.end_at,
                location_note: SavedSession::text(&saved.location_note, 120),
            }
        })
        .collect();
    Ok(UpcomingSessions {
        has_saved_week: !coverage.is_empty(),
        coverage,
        sessions,
    })
}

pub fn read(
    app: &AppHandle,
    site: &str,
    user: i64,
    from: &str,
    days: u32,
) -> Result<UpcomingSessions, String> {
    let state = app.state::<AppState>();
    let store = state.store.lock().map_err(|_| code::STORAGE)?;
    read_upcoming(&store, site, user, from, days)
}

pub fn changed(app: &AppHandle) {
    let _ = app.emit_to("shell", "timetable://changed", ());
    let _ = crate::tray::refresh(app, &crate::notifications::statuses(app));
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionTarget {
    date: String,
    uid: Option<String>,
    week_key: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum NavigationTarget {
    Saved { show: SessionTarget },
    Read { source: Source },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Navigation {
    site_id: String,
    user_id: i64,
    #[serde(flatten)]
    target: NavigationTarget,
}

fn navigate(app: &AppHandle, target: Navigation) -> Result<(), String> {
    supported_site(app, &target.site_id, target.user_id)?;
    crate::tray::show(app);
    app.emit_to("shell", "shell://navigate", &target)
        .map_err(|_| code::SOURCE_UNAVAILABLE.into())
}

#[cfg(target_os = "macos")]
pub fn open_reader_source(
    app: &AppHandle,
    site_id: &str,
    user_id: i64,
    source: Source,
) -> Result<(), String> {
    navigate(
        app,
        Navigation {
            site_id: site_id.to_owned(),
            user_id,
            target: NavigationTarget::Read { source },
        },
    )
}

const NEXT_MENU_PREFIX: &str = "timetable-next:";
const TRAY_MENU_PREFIX: &str = "timetable-tray:";
const NEXT_DAYS: u32 = 7;

fn next_sessions<'a>(
    sessions: &'a [UpcomingSession],
    now: i64,
    today: &str,
    through: &str,
) -> Vec<&'a UpcomingSession> {
    let until = now + i64::from(NEXT_DAYS) * 86_400;
    let mut list: Vec<_> = sessions
        .iter()
        .filter(|session| {
            if let Some(start) = session.start_at.filter(|_| !session.card.all_day) {
                start <= until && (start >= now || session.end_at.unwrap_or(start) > now)
            } else {
                session.card.last_date.as_str() >= today && session.card.date.as_str() <= through
            }
        })
        .collect();
    list.sort_by(|a, b| {
        let start = |session: &UpcomingSession| session.start_at.filter(|_| !session.card.all_day);
        match (start(a), start(b)) {
            (Some(a), Some(b)) => a.cmp(&b),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.card.date.cmp(&b.card.date),
        }
        .then_with(|| a.uid.cmp(&b.uid))
    });
    list.truncate(4);
    list
}

fn session_label(session: &UpcomingSession, fr: bool) -> String {
    let day = chrono::NaiveDate::parse_from_str(&session.card.date, "%Y-%m-%d");
    let date = day
        .map(|day| {
            use chrono::Datelike;
            const DAYS: [&str; 7] = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."];
            const MONTHS: [&str; 12] = [
                "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.",
                "nov.", "déc.",
            ];
            if fr {
                format!(
                    "{} {} {}",
                    DAYS[day.weekday().num_days_from_monday() as usize],
                    day.day(),
                    MONTHS[day.month0() as usize]
                )
            } else {
                day.format("%a %-d %b").to_string()
            }
        })
        .unwrap_or_else(|_| session.card.date.clone());
    let tr = |en, french| if fr { french } else { en };
    let time = match (&session.card.start, &session.card.end) {
        (Some(start), Some(end)) => format!("{start}–{end}"),
        (Some(start), None) => start.clone(),
        _ if session.card.all_day => tr("All day", "Toute la journée").into(),
        _ => tr("Time unset", "Sans heure").into(),
    };
    let mut label = format!("{date} {time} · {}", compact_label(&session.title, 48));
    if let Some(location) = &session.card.location {
        label.push_str(&format!(" · {}", compact_label(location, 24)));
    }
    if session.card.remote {
        label.push_str(tr(" · Remote", " · À distance"));
    }
    if session.card.tentative {
        label.push_str(tr(" · Tentative", " · Provisoire"));
    }
    label
}

fn compact_label(text: &str, limit: usize) -> String {
    let mut trimmed = clip(text, limit);
    if text.chars().count() > limit {
        trimmed.push('…');
    }
    // Muda interprets "&" as a mnemonic marker, including in PDF-supplied names.
    trimmed.replace('&', "&&")
}

pub fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64)
}

fn session_target(session: &UpcomingSession) -> SessionTarget {
    SessionTarget {
        date: session.card.date.clone(),
        uid: Some(session.uid.clone()),
        week_key: Some(session.week_key.clone()),
    }
}

pub fn open_reminder(
    app: &AppHandle,
    site: &str,
    user: i64,
    week: &str,
    uid: &str,
    start: i64,
) -> Result<(), String> {
    let date = {
        let state = app.state::<AppState>();
        let store = state.store.lock().map_err(|_| code::STORAGE)?;
        account(&store, site, user)?;
        store
            .timetable_week(site, user, week)
            .map_err(|_| code::STORAGE)?
            .and_then(|(_, sessions)| {
                sessions.into_iter().find(|session| {
                    session.uid == uid
                        && !session.cancelled
                        && !session.all_day
                        && session.start_at == Some(start)
                })
            })
            .map(|session| session.date)
            .ok_or("TIMETABLE_REMINDER_SESSION_MISSING")?
    };
    navigate(
        app,
        Navigation {
            site_id: site.to_owned(),
            user_id: user,
            target: NavigationTarget::Saved {
                show: SessionTarget {
                    date,
                    uid: Some(uid.to_owned()),
                    week_key: Some(week.to_owned()),
                },
            },
        },
    )
}

pub fn show_next(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let site_id = state
        .active
        .lock()
        .map_err(|_| code::STORAGE)?
        .clone()
        .ok_or("TIMETABLE_NO_ACTIVE_SITE")?;
    let now = now_seconds();
    let today = md_inspcal::week::paris_date(now);
    let through = upcoming_range(&today, NEXT_DAYS + 1)?;
    let (user_id, result) = {
        let store = state.store.lock().map_err(|_| code::STORAGE)?;
        let site = store
            .sites()
            .map_err(|_| code::STORAGE)?
            .into_iter()
            .find(|site| site.id == site_id)
            .ok_or(code::ACCOUNT_CHANGED)?;
        (
            site.user_id,
            read_upcoming(&store, &site_id, site.user_id, &today, NEXT_DAYS + 1)?,
        )
    };
    let show = next_sessions(&result.sessions, now, &today, &through)
        .first()
        .map(|session| session_target(session))
        .unwrap_or(SessionTarget {
            date: today,
            uid: None,
            week_key: None,
        });
    navigate(
        app,
        Navigation {
            site_id,
            user_id,
            target: NavigationTarget::Saved { show },
        },
    )
}

fn navigation_id(
    prefix: &str,
    site: &str,
    user: i64,
    show: SessionTarget,
) -> serde_json::Result<String> {
    let target = Navigation {
        site_id: site.to_owned(),
        user_id: user,
        target: NavigationTarget::Saved { show },
    };
    serde_json::to_string(&target).map(|value| format!("{prefix}{value}"))
}

fn in_progress(session: &UpcomingSession, now: i64, today: &str) -> bool {
    if session.card.all_day {
        return session.card.date.as_str() <= today;
    }
    session.start_at.is_some_and(|start| start <= now)
        && session.end_at.is_some_and(|end| end > now)
}

pub struct TrayTimetable {
    pub item: Option<(String, String)>,
    pub next_refresh: i64,
}

pub fn tray_next(
    app: &AppHandle,
    site: &md_store::Site,
    fr: bool,
    now: i64,
) -> Option<TrayTimetable> {
    if !md_inspcal::supports_site(&site.wwwroot) {
        return None;
    }
    let today = md_inspcal::week::paris_date(now);
    let through = upcoming_range(&today, NEXT_DAYS + 1).ok()?;
    let result = read(app, &site.id, site.user_id, &today, NEXT_DAYS + 1).ok()?;
    let tomorrow = upcoming_range(&today, 2).ok()?;
    // Paris midnight is one or two hours before UTC midnight on that date.
    let utc_midnight = chrono::NaiveDate::parse_from_str(&tomorrow, "%Y-%m-%d")
        .ok()?
        .and_hms_opt(0, 0, 0)?
        .and_utc()
        .timestamp();
    let paris_midnight = if md_inspcal::week::paris_date(utc_midnight - 7200) == tomorrow {
        utc_midnight - 7200
    } else {
        utc_midnight - 3600
    };
    let next_refresh = result
        .sessions
        .iter()
        .filter(|s| !s.card.all_day)
        .filter_map(|s| Some((s.start_at?, s.end_at)))
        .flat_map(|(start, end)| {
            [
                start - i64::from(NEXT_DAYS) * 86_400,
                start,
                end.unwrap_or(start + 1),
            ]
        })
        .filter(|&time| time > now)
        .fold(paris_midnight, i64::min);
    let sessions = next_sessions(&result.sessions, now, &today, &through);
    let item = sessions.first().and_then(|session| {
        let label = match (in_progress(session, now, &today), fr) {
            (true, false) => "Now",
            (true, true) => "En cours",
            (false, false) => "Next",
            (false, true) => "À suivre",
        };
        let id = navigation_id(
            TRAY_MENU_PREFIX,
            &site.id,
            site.user_id,
            session_target(session),
        )
        .ok()?;
        Some((id, format!("{label} · {}", session_label(session, fr))))
    });
    Some(TrayTimetable { item, next_refresh })
}

pub fn popup_next(app: &AppHandle, site_id: String, user_id: i64, left: f64) -> Result<(), String> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder};
    const FAILED: &str = "Could not show upcoming timetable sessions.";
    if !left.is_finite() {
        return Err(FAILED.into());
    }
    let window = app.get_window("main").ok_or(FAILED)?;
    let now = now_seconds();
    let today = md_inspcal::week::paris_date(now);
    let through = upcoming_range(&today, NEXT_DAYS + 1)?;
    let result = read(app, &site_id, user_id, &today, NEXT_DAYS + 1)?;
    let sessions = next_sessions(&result.sessions, now, &today, &through);
    let fr = crate::menus::french(app);
    let tr = |en, french| if fr { french } else { en };
    let show_id =
        |show| navigation_id(NEXT_MENU_PREFIX, &site_id, user_id, show).map_err(|_| FAILED);
    let mut menu = MenuBuilder::new(app);
    let heading = if let Some(session) = sessions.first() {
        if in_progress(session, now, &today) {
            tr("Now", "En cours")
        } else {
            tr("Next", "À suivre")
        }
    } else if result.has_saved_week {
        tr(
            "No sessions in the next 7 days",
            "Aucune séance dans les 7 prochains jours",
        )
    } else {
        tr("No saved timetable week", "Aucune semaine enregistrée")
    };
    menu = menu.item(
        &MenuItemBuilder::new(heading)
            .enabled(false)
            .build(app)
            .map_err(|_| FAILED)?,
    );
    for (index, session) in sessions.into_iter().enumerate() {
        if index == 1 {
            menu = menu.item(
                &MenuItemBuilder::new(tr("Later", "Plus tard"))
                    .enabled(false)
                    .build(app)
                    .map_err(|_| FAILED)?,
            );
        }
        let id = show_id(session_target(session))?;
        menu = menu.item(
            &MenuItemBuilder::with_id(id, session_label(session, fr))
                .build(app)
                .map_err(|_| FAILED)?,
        );
    }
    let id = show_id(SessionTarget {
        date: today,
        uid: None,
        week_key: None,
    })?;
    let menu = menu
        .separator()
        .item(
            &MenuItemBuilder::with_id(id, tr("Show Timetable", "Afficher l’emploi du temps"))
                .build(app)
                .map_err(|_| FAILED)?,
        )
        .build()
        .map_err(|_| FAILED)?;
    let width = window
        .inner_size()
        .map_err(|_| FAILED)?
        .to_logical::<f64>(window.scale_factor().map_err(|_| FAILED)?)
        .width;
    window
        .popup_menu_at(
            &menu,
            tauri::LogicalPosition::new(left.clamp(0.0, width), crate::windows::TOOLBAR),
        )
        .map_err(|_| FAILED.into())
}

pub fn handle_next_menu(app: &AppHandle, id: &str) -> bool {
    let (value, from_tray) = if let Some(value) = id.strip_prefix(NEXT_MENU_PREFIX) {
        (value, false)
    } else if let Some(value) = id.strip_prefix(TRAY_MENU_PREFIX) {
        (value, true)
    } else {
        return false;
    };
    if let Ok(target) = serde_json::from_str::<Navigation>(value) {
        let state = app.state::<AppState>();
        let still_active = from_tray
            || state
                .active
                .lock()
                .is_ok_and(|active| active.as_ref() == Some(&target.site_id));
        if still_active {
            let _ = navigate(app, target);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upcoming_reads_only_current_supported_accounts_and_real_bounded_ranges() {
        let store = md_store::Store::open(":memory:").unwrap();
        let site = md_store::Site {
            id: "supported".into(),
            wwwroot: md_inspcal::supported_origin()
                .unwrap()
                .ascii_serialization(),
            user_id: 7,
            name: "Example".into(),
            full_name: "Learner".into(),
        };
        store.insert(&site).unwrap();
        store
            .insert(&md_store::Site {
                id: "other".into(),
                wwwroot: "https://example.org/".into(),
                ..site.clone()
            })
            .unwrap();
        let read = |id, user, from, days| read_upcoming(&store, id, user, from, days);
        assert_eq!(
            read("supported", 8, "2026-03-29", 7).err().as_deref(),
            Some(code::ACCOUNT_CHANGED)
        );
        assert_eq!(
            read("other", 7, "2026-03-29", 7).err().as_deref(),
            Some(code::UNSUPPORTED_SITE)
        );
        for (from, days) in [
            ("2026-3-29", 1),
            ("2026-02-29", 7),
            ("2026-03-29", 32),
            ("2026-03-29", 0),
            ("9999-12-31", 2),
        ] {
            assert_eq!(
                read("supported", 7, from, days).err().as_deref(),
                Some(code::INVALID_RANGE)
            );
        }
        let empty = read("supported", 7, "2026-03-29", 31).unwrap();
        assert!(!empty.has_saved_week);
        assert!(empty.sessions.is_empty());

        let week = md_store::TimetableWeek {
            site_id: site.id.clone(),
            user_id: site.user_id,
            week_key: "week".into(),
            source_ref: "download:example".into(),
            filename: "Example.pdf".into(),
            source_sha256: "".into(),
            week_start: "2026-03-29".into(),
            week_end: "2026-03-30".into(),
            promotion: None,
            cohort: "ALL".into(),
            parsed_json: "{}".into(),
            choices_json: "{}".into(),
            options_json: "{}".into(),
            selected_json: "{}".into(),
            parser_version: "".into(),
            rules_version: "".into(),
            adapter_contract: 1,
            revision: 0,
            created_at: 0,
            updated_at: 0,
        };
        let start = chrono::DateTime::parse_from_rfc3339("2026-03-29T07:00:00Z")
            .unwrap()
            .timestamp();
        let row = md_store::SessionWrite {
            uid: "session".into(), date: "2026-03-29".into(), last_date: "2026-03-29".into(),
            start_at: Some(start), end_at: Some(start + 3600), all_day: false, tentative: true,
            timing: "2026-03-29|09:00|10:00".into(),
            payload: r#"{"title":"Public Finance","start":"09:00","end":"10:00","locationNote":"West building"}"#.into(),
        };
        store
            .commit_timetable_week(&week, std::slice::from_ref(&row), None, "first", 1)
            .unwrap();
        let result = read("supported", 7, "2026-03-29", 1).unwrap();
        assert!(result.has_saved_week);
        assert_eq!(
            result.coverage,
            [("2026-03-29".into(), "2026-03-30".into())]
        );
        let outside = read("supported", 7, "2026-03-31", 1).unwrap();
        assert!(outside.coverage.is_empty());
        let session = &result.sessions[0];
        assert_eq!(session.week_key, "week");
        assert_eq!(session.start_at, Some(start));
        assert_eq!(session.card.start.as_deref(), Some("09:00"));
        assert_eq!(session.card.location.as_deref(), Some("West building"));
        assert_eq!(session.location_note, session.card.location);
        assert!(session.card.tentative);
        assert!(session_label(session, true).starts_with("dim. 29 mars 09:00–10:00"));
        assert!(in_progress(session, start, "2026-03-29"));
        assert!(
            next_sessions(&result.sessions, start + 3600, "2026-03-29", "2026-04-05").is_empty()
        );
        store
            .commit_timetable_week(&week, &[], Some(1), "replacement", 2)
            .unwrap();
        let cancelled = read("supported", 7, "2026-03-29", 1).unwrap();
        assert!(cancelled.has_saved_week);
        assert!(cancelled.sessions.is_empty());
    }
}
