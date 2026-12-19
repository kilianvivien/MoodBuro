//! Whether macOS lets MoodBuro show notifications (audit R4, plan H4).
//!
//! The notification plugin reports every desktop permission as granted and every
//! delivery as successful, so MoodBuro reads the authorization itself through
//! `UNUserNotificationCenter`. The answer only drives a notice pointing to System
//! Settings: it never retries, queues or suppresses a notification.
use serde::Serialize;
use std::sync::atomic::{AtomicU8, Ordering};
use tauri::{AppHandle, Emitter};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Permission {
    /// Notifications are allowed.
    On,
    /// The user turned MoodBuro's notifications off in System Settings.
    Off,
    /// Not known: not checked yet, not a bundled app (`tauri dev`), never decided, or
    /// not macOS.
    Unknown,
}

impl Permission {
    fn code(self) -> u8 {
        match self {
            Self::Unknown => 0,
            Self::On => 1,
            Self::Off => 2,
        }
    }
    fn from_code(code: u8) -> Self {
        match code {
            1 => Self::On,
            2 => Self::Off,
            _ => Self::Unknown,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn current() -> Permission {
    Permission::from_code(CURRENT.load(Ordering::Relaxed))
}

/// Records a fresh answer and tells the shell when it changed.
fn update(app: &AppHandle, permission: Permission) {
    if CURRENT.swap(permission.code(), Ordering::Relaxed) != permission.code() {
        crate::diagnostics::record(
            crate::diagnostics::Category::Notifications,
            match permission {
                Permission::On => "permission: on",
                Permission::Off => "permission: off in System Settings",
                Permission::Unknown => "permission: unknown",
            },
        );
        let _ = app.emit_to("shell", "notifications://permission", permission);
    }
}

/// Maps `UNAuthorizationStatus`. Only an explicit denial counts as off: an app that has
/// never been asked (the plugin delivers without asking) stays unknown.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn from_status(status: isize) -> Permission {
    match status {
        1 => Permission::Off,
        2..=4 => Permission::On,
        _ => Permission::Unknown,
    }
}

/// Asks macOS again; the answer arrives asynchronously through `update`.
#[cfg(target_os = "macos")]
pub fn check(app: &AppHandle) {
    use block2::RcBlock;
    use objc2_foundation::NSBundle;
    use objc2_user_notifications::{UNNotificationSettings, UNUserNotificationCenter};
    use std::ptr::NonNull;

    // `currentNotificationCenter` raises an exception outside an app bundle.
    let bundle = NSBundle::mainBundle();
    let bundled =
        bundle.bundleIdentifier().is_some() && bundle.bundlePath().to_string().ends_with(".app");
    if !bundled {
        update(app, Permission::Unknown);
        return;
    }
    let app_for_errors = app.clone();
    let app = app.clone();
    let reply = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
        // SAFETY: the framework passes a valid settings object for this call.
        let status = unsafe { settings.as_ref() }.authorizationStatus();
        update(&app, from_status(status.0));
    });
    // An Objective-C exception (an unexpected bundle or signing state) would abort the
    // app; caught, it only leaves the permission unknown.
    let asked = objc2::exception::catch(std::panic::AssertUnwindSafe(|| {
        UNUserNotificationCenter::currentNotificationCenter()
            .getNotificationSettingsWithCompletionHandler(&reply);
    }));
    if asked.is_err() {
        update(&app_for_errors, Permission::Unknown);
    }
}

#[cfg(not(target_os = "macos"))]
pub fn check(app: &AppHandle) {
    update(app, Permission::Unknown);
}

/// Opens MoodBuro's page in System Settings › Notifications.
pub fn open_settings(app: &AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let id = &app.config().identifier;
    if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return Err("Could not open System Settings.".into());
    }
    app.opener()
        .open_url(
            format!("x-apple.systempreferences:com.apple.Notifications-Settings.extension?id={id}"),
            None::<&str>,
        )
        .map_err(|_| "Could not open System Settings.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_explicit_denial_is_off() {
        // NotDetermined, Denied, Authorized, Provisional, Ephemeral, then unknown values.
        assert_eq!(from_status(0), Permission::Unknown);
        assert_eq!(from_status(1), Permission::Off);
        assert_eq!(from_status(2), Permission::On);
        assert_eq!(from_status(3), Permission::On);
        assert_eq!(from_status(4), Permission::On);
        assert_eq!(from_status(9), Permission::Unknown);
        for permission in [Permission::On, Permission::Off, Permission::Unknown] {
            assert_eq!(Permission::from_code(permission.code()), permission);
        }
        assert_eq!(serde_json::to_string(&Permission::Off).unwrap(), "\"off\"");
    }
}
