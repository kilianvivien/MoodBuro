//! Native/CLI input waits here until the privileged shell is ready. Only the most
//! recent request is retained; no raw URL is logged, persisted or emitted.
use crate::AppState;
use md_moodle::deep_link::{Link, Route};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Default)]
pub struct Inbox {
    pending: Option<Request>,
}
enum Request {
    Link(Result<Link, ()>),
    #[cfg(target_os = "macos")]
    Spotlight(String),
}
#[derive(serde::Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Outcome {
    Site {
        site_id: String,
    },
    #[cfg(target_os = "macos")]
    Session {
        site_id: String,
        user_id: i64,
        week_key: String,
        date: String,
        uid: String,
    },
    Onboarding {
        url: String,
    },
}
pub fn receive(app: &AppHandle, input: &str) {
    enqueue(app, Request::Link(Link::parse(input).map_err(|_| ())));
}
#[cfg(target_os = "macos")]
pub fn receive_spotlight(app: &AppHandle, id: String) {
    enqueue(app, Request::Spotlight(id));
}
fn enqueue(app: &AppHandle, request: Request) {
    // This inbox is managed before plugin setup, so early second launches queue safely.
    app.state::<std::sync::Mutex<Inbox>>()
        .lock()
        .expect("link inbox")
        .pending = Some(request);
    if app.try_state::<AppState>().is_some() {
        crate::tray::show(app);
    }
    let _ = app.emit_to("shell", "deep-link://pending", ());
}
pub async fn open(app: &AppHandle) -> Result<Option<Outcome>, String> {
    let state = app.state::<AppState>();
    let inbox = app.state::<std::sync::Mutex<Inbox>>();
    let pending = inbox
        .lock()
        .map_err(|_| "Site state unavailable.")?
        .pending
        .take();
    let Some(pending) = pending else {
        return Ok(None);
    };
    let invalid = || md_moodle::Error::InvalidDeepLink.to_string();
    let (link, expected): (_, Option<(String, i64)>) = match &pending {
        Request::Link(parsed) => (parsed.clone().map_err(|_| invalid())?, None),
        #[cfg(target_os = "macos")]
        Request::Spotlight(key) => match crate::spotlight::resolve(app, key).ok_or_else(invalid)? {
            crate::spotlight::Target::Session {
                site,
                user,
                week,
                date,
                uid,
            } => {
                return Ok(Some(Outcome::Session {
                    site_id: site,
                    user_id: user,
                    week_key: week,
                    date,
                    uid,
                }))
            }
            crate::spotlight::Target::Page { site, user, link } => (
                Link::parse(&link).map_err(|_| invalid())?,
                Some((site, user)),
            ),
        },
    };
    let sites = state
        .store
        .lock()
        .map_err(|_| "Site storage unavailable.")?
        .sites()
        .map_err(|_| "Could not read sites.")?;
    let route = link
        .route(sites.iter().map(|s| (s.id.as_str(), s.wwwroot.as_str())))
        .map_err(|e| e.to_string())?;
    match route {
        Route::Site { id, target } => {
            if expected.as_ref().is_some_and(|(site, _)| site != &id) {
                return Err(invalid());
            }
            if let Err(error) = crate::commands::restore_site_for_user(
                app,
                &id,
                Some(target),
                expected.map(|(_, user)| user),
            )
            .await
            {
                // Retain the destination for a successful reconnect, unless a newer
                // request has already arrived. Credential errors remain sanitized.
                let mut inbox = inbox.lock().map_err(|_| "Site state unavailable.")?;
                if inbox.pending.is_none() {
                    inbox.pending = Some(pending);
                }
                return Err(error);
            }
            Ok(Some(Outcome::Site { site_id: id }))
        }
        Route::Onboarding { base } => {
            if expected.is_some() {
                return Err(invalid());
            }
            crate::windows::hide_sites(app).map_err(|_| "Could not show the local shell.")?;
            *state.active.lock().map_err(|_| "Site state unavailable.")? = None;
            Ok(Some(Outcome::Onboarding {
                url: base.to_string(),
            }))
        }
    }
}
