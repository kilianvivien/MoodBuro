//! Main-thread public WKDownload handles; opaque native state never crosses IPC.
use objc2::rc::Retained;
use objc2_foundation::NSProgressReporting;
use objc2_web_kit::WKDownload;
use std::{cell::RefCell, collections::HashMap, time::Instant};
use tauri::{AppHandle, Emitter, Manager};
struct Native {
    download: Retained<WKDownload>,
    created: Instant,
    delegate: Retained<Delegate>,
}
thread_local! {static ACTIVE:RefCell<HashMap<(String,String),Native>>=RefCell::new(HashMap::new());}
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub id: String,
    pub received: u64,
    pub total: Option<u64>,
}
use crate::downloads::{handle_attempt, report_error, Origin};
use objc2::{
    define_class, msg_send,
    runtime::{NSObject, ProtocolObject},
    DefinedClass, MainThreadOnly,
};
use objc2_foundation::{
    MainThreadMarker, NSData, NSError, NSHTTPURLResponse, NSObjectProtocol, NSString,
    NSURLResponse, NSURL,
};
use objc2_web_kit::WKDownloadDelegate;
use tauri::webview::DownloadEvent;

struct Attempt {
    app: AppHandle,
    site: String,
    user: i64,
    origin: Origin,
    source: url::Url,
    base: url::Url,
    started: std::cell::Cell<bool>,
}
impl Attempt {
    fn key(&self) -> (String, String) {
        (self.site.clone(), self.origin.token.clone())
    }
    fn finish(&self, success: bool) {
        if self.started.replace(false) {
            handle_attempt(
                &self.app,
                &self.site,
                DownloadEvent::Finished {
                    url: self.source.clone(),
                    path: None,
                    success,
                },
                Some(self.user),
                Some(&self.origin),
            );
        } else if !success {
            report_error(&self.app, Some(&self.origin), "Could not save this file.");
        }
        let _retained = ACTIVE.with(|active| active.borrow_mut().remove(&self.key()));
    }
}

// WKDownload's delegate is weak. Keep one delegate per native transfer, so
// cancellation, duplicate clicks and late callbacks cannot affect another attempt.
define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Attempt]
    #[name = "MoodBuroDownloadDelegate"]
    struct Delegate;
    unsafe impl NSObjectProtocol for Delegate {}
    unsafe impl WKDownloadDelegate for Delegate {
        #[unsafe(method(download:decideDestinationUsingResponse:suggestedFilename:completionHandler:))]
        fn destination(
            &self,
            _download: &WKDownload,
            response: &NSURLResponse,
            name: &NSString,
            handler: &block2::DynBlock<dyn Fn(*mut NSURL)>,
        ) {
            let a = self.ivars();
            let mut path = std::path::PathBuf::from(name.to_string());
            let final_url = response
                .URL()
                .and_then(|u| u.absoluteString())
                .and_then(|s| url::Url::parse(&s.to_string()).ok());
            let failed = response
                .downcast_ref::<NSHTTPURLResponse>()
                .is_some_and(|r| !(200..300).contains(&r.statusCode()));
            if !final_url.is_some_and(|url| {
                md_moodle::navigation(&a.base, &url) == md_moodle::Navigation::Allow
            }) {
                report_error(
                    &a.app,
                    Some(&a.origin),
                    "This download is outside the organisation’s secure site.",
                );
            } else if failed {
                report_error(&a.app, Some(&a.origin), "Could not save this file.");
            } else if handle_attempt(
                &a.app,
                &a.site,
                DownloadEvent::Requested {
                    url: a.source.clone(),
                    destination: &mut path,
                },
                Some(a.user),
                Some(&a.origin),
            ) {
                a.started.set(true);
                let file = NSURL::fileURLWithPath_isDirectory(
                    &NSString::from_str(&path.to_string_lossy()),
                    false,
                );
                handler.call((Retained::as_ptr(&file).cast_mut(),));
                return;
            }
            let _retained = ACTIVE.with(|active| active.borrow_mut().remove(&a.key()));
            handler.call((std::ptr::null_mut(),));
        }
        #[unsafe(method(downloadDidFinish:))]
        fn done(&self, _download: &WKDownload) {
            self.ivars().finish(true);
        }
        #[unsafe(method(download:didFailWithError:resumeData:))]
        fn failed(&self, _download: &WKDownload, _error: &NSError, _data: Option<&NSData>) {
            self.ivars().finish(false);
        }
    }
);
pub fn register(
    app: &AppHandle,
    site: &str,
    user: i64,
    base: &url::Url,
    label: &str,
    download: &WKDownload,
    open_after: bool,
) {
    let source = unsafe { download.originalRequest() }
        .and_then(|r| r.URL())
        .and_then(|u| u.absoluteString())
        .and_then(|u| url::Url::parse(&u.to_string()).ok());
    let origin = Origin::new(label, open_after);
    let Some(source) = source else {
        report_error(app, Some(&origin), "Could not save this file.");
        return;
    };
    let attempt = Attempt {
        app: app.clone(),
        site: site.into(),
        user,
        origin,
        source,
        base: base.clone(),
        started: std::cell::Cell::new(false),
    };
    let key = attempt.key();
    let mtm = MainThreadMarker::new().expect("WebKit callback on main thread");
    let allocated = mtm.alloc::<Delegate>().set_ivars(attempt);
    let delegate: Retained<Delegate> = unsafe { msg_send![super(allocated), init] };
    let native = Native {
        download: unsafe { Retained::retain(std::ptr::from_ref(download).cast_mut()) }
            .expect("live WebKit download"),
        delegate: delegate.clone(),
        created: Instant::now(),
    };
    ACTIVE.with(|active| active.borrow_mut().insert(key, native));
    unsafe { download.setDelegate(Some(ProtocolObject::from_ref(&*delegate))) };
}
pub fn poll(app: &AppHandle) {
    let mut progress = Vec::new();
    ACTIVE.with(|active| {
        active.borrow_mut().retain(|(site, url), native| {
            if let Some((id, _)) = crate::downloads::live_info(app, site, url) {
                let p = native.download.progress();
                let total = p.totalUnitCount();
                let value = Progress {
                    id,
                    received: p.completedUnitCount().max(0) as u64,
                    total: (total > 0).then_some(total as u64),
                };
                if let Some(target) = native.delegate.ivars().origin.popup() {
                    let _ = app.emit_to(
                        &target,
                        "downloads://progress",
                        std::slice::from_ref(&value),
                    );
                }
                progress.push(value);
                true
            } else {
                if native.delegate.ivars().started.get() {
                    return false;
                }
                if native.created.elapsed().as_secs() >= 120 {
                    report_error(
                        app,
                        Some(&native.delegate.ivars().origin),
                        "Could not save this file.",
                    );
                    return false;
                }
                true
            }
        })
    });
    let _ = app.emit_to("shell", "downloads://progress", &progress);
    if let Some(window) = app.get_window("main") {
        use tauri::window::{ProgressBarState, ProgressBarStatus};
        let total: u64 = progress
            .iter()
            .filter_map(|p| p.total)
            .fold(0, u64::saturating_add);
        let received: u64 = progress
            .iter()
            .map(|p| p.received)
            .fold(0, u64::saturating_add);
        let status = if progress.is_empty() {
            ProgressBarStatus::None
        } else if total == 0 || progress.iter().any(|p| p.total.is_none()) {
            ProgressBarStatus::Indeterminate
        } else {
            ProgressBarStatus::Normal
        };
        let _ = window.set_progress_bar(ProgressBarState {
            status: Some(status),
            progress: (total > 0).then(|| {
                received
                    .saturating_mul(100)
                    .checked_div(total)
                    .unwrap_or(0)
                    .min(100)
            }),
        });
    }
}
pub async fn cancel(app: &AppHandle, site: String, source: String) -> Result<(), String> {
    let (send, receive) = tokio::sync::oneshot::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let entry = ACTIVE.with(|active| active.borrow_mut().remove(&(site, source)));
        if let Some(native) = entry {
            let send = std::sync::Mutex::new(Some(send));
            let callback = block2::RcBlock::new(move |_: *mut objc2_foundation::NSData| {
                if let Some(send) = send.lock().ok().and_then(|mut s| s.take()) {
                    let _ = send.send(Ok(()));
                }
            });
            unsafe {
                native.download.cancel(Some(&callback));
            }
        } else {
            let _ = send.send(Err(
                "This download cannot be cancelled here. Return to Moodle.".to_string(),
            ));
        }
        poll(&handle);
    })
    .map_err(|_| "Could not cancel the download.")?;
    receive
        .await
        .map_err(|_| "Could not cancel the download.".to_string())?
}
pub fn install(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || poll(&handle));
        }
    });
}
