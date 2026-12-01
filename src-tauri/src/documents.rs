//! Rust-owned native document windows. Document paths and contents never cross IPC.
//! Quick Look handles parsing and drawing; no document HTML enters a webview.
use tauri::AppHandle;

pub fn supported(filename: &str) -> bool {
    std::path::Path::new(filename)
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "pdf" | "docx" | "xlsx" | "pptx"
            )
        })
}

#[cfg(any(target_os = "macos", test))]
fn timetable_pdf(filename: &std::path::Path, wwwroot: &str) -> bool {
    filename
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
        && md_inspcal::supports_site(wwwroot)
}

pub async fn preview(app: &AppHandle, id: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let (send, receive) = tokio::sync::oneshot::channel();
        let handle = app.clone();
        let id = id.to_owned();
        app.run_on_main_thread(move || {
            let _ = send.send(native::open(&handle, &id));
        })
        .map_err(|_| "Could not preview this document.")?;
        receive
            .await
            .map_err(|_| "Could not preview this document.")?
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, id);
        Err("Document preview is currently available on macOS. Use Open in Default App.".into())
    }
}

/// Previews a saved offline copy. The copy is resolved by the caller from identifiers;
/// its path is revalidated here and again whenever the reader opens or reveals it.
pub async fn preview_offline(
    app: &AppHandle,
    site: &str,
    course: i64,
    user: i64,
    copy: &md_store::OfflineCopy,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let (send, receive) = tokio::sync::oneshot::channel();
        let handle = app.clone();
        let site = site.to_owned();
        let copy = copy.clone();
        app.run_on_main_thread(move || {
            let _ = send.send(native::open_offline(&handle, &site, course, user, &copy));
        })
        .map_err(|_| "Could not preview this document.")?;
        receive
            .await
            .map_err(|_| "Could not preview this document.")?
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, site, course, user, copy);
        Err("Document preview is currently available on macOS. Use Open in Default App.".into())
    }
}

/// Closing an account's native windows releases Quick Look's access to those files.
pub fn close_site(app: &AppHandle, site: &str) {
    use tauri::Manager;
    let prefix = format!("document-{site}-");
    for (label, window) in app.windows() {
        if label.starts_with(&prefix) {
            let _ = window.close();
        }
    }
}

#[cfg(target_os = "macos")]
mod native {
    use super::*;
    use crate::{timetable::Source, AppState};
    use tauri::Manager;

    pub fn open(app: &AppHandle, id: &str) -> Result<(), String> {
        // Resolve a completed managed download by ID, rejecting missing files,
        // symlinks and paths outside ~/Moodle. Never accept a frontend path/URL.
        let path = crate::downloads::path(app, id, false, false)?;
        if !supported(&path.to_string_lossy()) {
            return Err("This document type cannot be previewed.".into());
        }
        let state = app.state::<AppState>();
        let store = state
            .store
            .lock()
            .map_err(|_| "Site storage unavailable.")?;
        let item = store
            .download(id)
            .map_err(|_| "Could not read download history.")?
            .ok_or("This download is unavailable.")?;
        let timetable = store
            .sites()
            .ok()
            .and_then(|sites| {
                sites
                    .into_iter()
                    .find(|site| site.id == item.site_id && timetable_pdf(&path, &site.wwwroot))
            })
            .map(|site| {
                timetable_action(
                    app,
                    site.id,
                    site.user_id,
                    Source::Download {
                        download_id: item.id.clone(),
                    },
                )
            });
        drop(store);
        let handle = app.clone();
        let download = id.to_owned();
        window(
            app,
            format!("document-{}-{}", item.site_id, item.id),
            &item.filename,
            &path,
            Box::new(move || crate::downloads::path(&handle, &download, false, true)),
            timetable,
        )
    }
    pub fn open_offline(
        app: &AppHandle,
        site: &str,
        course: i64,
        user: i64,
        copy: &md_store::OfflineCopy,
    ) -> Result<(), String> {
        let path = crate::offline::copy_path(app, site, course, user, &copy.id)?;
        if !supported(&path.to_string_lossy()) {
            return Err("This document type cannot be previewed.".into());
        }
        let handle = app.clone();
        let (site_id, copy_id) = (site.to_owned(), copy.id.clone());
        let timetable = crate::timetable::supported_site(app, site, user)
            .ok()
            .filter(|site| timetable_pdf(&path, &site.wwwroot))
            .map(|site| {
                timetable_action(
                    app,
                    site.id,
                    user,
                    Source::OfflineCopy {
                        course_id: course,
                        copy_id: copy.id.clone(),
                    },
                )
            });
        window(
            app,
            // Same prefix as downloads: `close_site` and the three-window limit apply.
            format!("document-{site}-{}", copy.id),
            &copy.filename,
            &path,
            Box::new(move || crate::offline::copy_path(&handle, &site_id, course, user, &copy_id)),
            timetable,
        )
    }
    fn timetable_action(
        app: &AppHandle,
        site: String,
        user: i64,
        source: Source,
    ) -> crate::native_preview::OpenTimetable {
        let app = app.clone();
        Box::new(move || {
            crate::timetable::upcoming::open_reader_source(&app, &site, user, source.clone())
        })
    }

    fn window(
        app: &AppHandle,
        label: String,
        title: &str,
        path: &std::path::Path,
        resolve: crate::native_preview::ResolvePath,
        timetable: Option<crate::native_preview::OpenTimetable>,
    ) -> Result<(), String> {
        let appearance = app
            .state::<AppState>()
            .store
            .lock()
            .map_err(|_| "Site storage unavailable.")?
            .settings()
            .unwrap_or_default()
            .appearance;
        if let Some(window) = app.get_window(&label) {
            let _ = window.show();
            return window
                .set_focus()
                .map_err(|_| "Could not preview this document.".into());
        }
        if app
            .windows()
            .keys()
            .filter(|s| s.starts_with("document-"))
            .count()
            >= 3
        {
            return Err("Close a document preview before opening another.".into());
        }
        let theme = match appearance {
            md_store::Appearance::Light => Some(tauri::Theme::Light),
            md_store::Appearance::Dark => Some(tauri::Theme::Dark),
            md_store::Appearance::System => None,
        };
        let window = tauri::WindowBuilder::new(app, &label)
            .title(title)
            .inner_size(900., 720.)
            .min_inner_size(480., 360.)
            .theme(theme)
            .visible(false)
            .build()
            .map_err(|_| "Could not preview this document.")?;
        let result = crate::native_preview::mount(
            &window,
            path,
            crate::menus::french(app),
            resolve,
            timetable,
        )
        .and_then(|()| {
            window
                .show()
                .map_err(|_| "Could not preview this document.")?;
            window
                .set_focus()
                .map_err(|_| "Could not preview this document.".into())
        });
        if result.is_err() {
            let _ = window.close();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_pdf_from_the_supported_site_gets_the_timetable_action() {
        let site = md_inspcal::supported_origin()
            .unwrap()
            .ascii_serialization();
        let path = std::path::Path::new;
        assert!(timetable_pdf(path("lecture.PDF"), &site));
        assert!(!timetable_pdf(path("lecture.docx"), &site));
        assert!(!timetable_pdf(path("lecture.pdf"), "https://example.org"));
    }

    #[test]
    fn only_supported_documents_enter_the_native_reader() {
        for name in ["notes.PDF", "lesson.docx", "budget.xlsx", "slides.pptx"] {
            assert!(supported(name));
        }
        for name in [
            "lesson.docm",
            "budget.xlsm",
            "notes.pdf.app",
            "page.html",
            "script",
            "file.docx.exe",
        ] {
            assert!(!supported(name));
        }
    }
}
