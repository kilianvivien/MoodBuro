//! Finder Services prepares the same draft as a drop. Only the user can send it.
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSApplication, NSPasteboard, NSPasteboardTypeFileURL};
use objc2_foundation::NSString;
use std::{cell::OnceCell, path::PathBuf};
use tauri::AppHandle;

thread_local! {
    static PROVIDER: OnceCell<Retained<UploadService>> = const { OnceCell::new() };
}

fn local_path(value: &str) -> Option<PathBuf> {
    let url = tauri::Url::parse(value).ok()?;
    if url.scheme() != "file"
        || url.host().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    url.to_file_path().ok()
}

fn selection(board: &NSPasteboard) -> Option<PathBuf> {
    let items = board.pasteboardItems()?;
    if items.count() != 1 {
        return None;
    }
    let value = items
        .objectAtIndex(0)
        .stringForType(unsafe { NSPasteboardTypeFileURL })?;
    local_path(&value.to_string())
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = AppHandle]
    #[name = "MoodBuroUploadService"]
    struct UploadService;

    impl UploadService {
        #[unsafe(method(uploadToMoodBuro:userData:error:))]
        fn upload(&self, board: &NSPasteboard, _data: Option<&NSString>, error: *mut *mut NSString) {
            let app = self.ivars();
            if selection(board).is_some_and(|path| crate::uploads::drop_file(app, &[path]).is_ok()) {
                return;
            }
            if !error.is_null() {
                let message = if crate::menus::french(app) {
                    "Impossible de préparer l’envoi. Sélectionnez un seul fichier ordinaire de 32 Mo maximum."
                } else {
                    "Could not prepare the upload. Select one regular file up to 32 MB."
                };
                // AppKit provides an optional out parameter for an autoreleased error string.
                unsafe { *error = Retained::autorelease_return(NSString::from_str(message)) };
            }
        }
    }
);

pub fn install(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        PROVIDER.with(|slot| {
            let provider = slot.get_or_init(|| unsafe {
                msg_send![super(UploadService::alloc(mtm).set_ivars(handle)), init]
            });
            // Keep the provider alive for the lifetime of the main thread.
            unsafe {
                NSApplication::sharedApplication(mtm)
                    .setServicesProvider(Some(provider as &AnyObject))
            };
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_local_file_urls_are_accepted() {
        assert_eq!(
            local_path("file:///tmp/a%20b%23.pdf"),
            Some("/tmp/a b#.pdf".into())
        );
        for value in [
            "https://example.org/a",
            "file://server/path",
            "/tmp/file",
            "file:///tmp/a?b",
        ] {
            assert_eq!(local_path(value), None);
        }
    }
}
