pub(crate) mod extension_activity;
mod startup;
pub mod summary;
mod tray;
mod watch;
use crate::{
    commands::{self, ResourcesChanged},
    usage,
};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager, RunEvent};
use tauri_specta::Event;

#[derive(Serialize, Deserialize, Type, Debug, Clone, Copy)]
pub enum DesktopError {
    Database,
    Library,
    Settings,
    Unsupported,
    StartupRead,
    StartupWrite,
    InvalidQuery,
    InvalidLanguage,
    TraySetup,
    TrayMenu,
    WatchPathMissing,
    WatchIo,
    WatchNotify,
    WatchSharedSkills,
    Window,
    Busy,
    Scan,
    Usage,
    Event,
}
impl From<rusqlite::Error> for DesktopError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}
impl From<tauri::Error> for DesktopError {
    fn from(_: tauri::Error) -> Self {
        Self::Event
    }
}
#[derive(Serialize, Deserialize, Type, Clone, Event)]
pub struct ScanProgress {
    task_id: u32,
    stage: String,
    progress: u32,
    done: bool,
    error: Option<DesktopError>,
}
#[derive(Serialize, Deserialize, Type, Clone, Event)]
pub struct UsageUpdated {
    pub source: String,
    pub records_changed: bool,
    pub quota_changed: bool,
    #[specta(type=Option<f64>)]
    pub range_start: Option<i64>,
    #[specta(type=Option<f64>)]
    pub range_end: Option<i64>,
}
#[derive(Serialize, Deserialize, Type, Clone, Event)]
pub struct QuotaUpdated {
    pub instance_id: String,
    #[specta(type=Option<f64>)]
    pub snapshot_at: Option<i64>,
    pub status: String,
}
#[derive(Serialize, Deserialize, Type, Clone, Event)]
pub struct DesktopAction {
    route: String,
}
#[derive(Serialize, Deserialize, Type, Clone, Event)]
pub struct DesktopStateChanged {}
#[derive(Serialize, Type)]
pub struct DesktopState {
    extensions: Vec<crate::extensions::ExtensionInfo>,
    collection_paused: bool,
    autostart_enabled: Option<bool>,
    autostart_supported: bool,
    autostart_error: Option<DesktopError>,
    tray_ready: bool,
    tray_reason: Option<DesktopError>,
    version: String,
    app_data_dir: PathBuf,
    watcher_sources: Vec<PathBuf>,
    watcher_error: Option<DesktopError>,
    refresh_error: Option<DesktopError>,
    scan_failure: Option<crate::resources::Failure>,
    usage_failed: bool,
    library_error: Option<DesktopError>,
    #[specta(type=Option<f64>)]
    last_scan_at: Option<i64>,
    #[specta(type=Option<f64>)]
    last_usage_refresh_at: Option<i64>,
}
#[derive(Default)]
struct Activity {
    paused: bool,
    sources: Vec<PathBuf>,
    error: Option<DesktopError>,
    scan_failure: Option<crate::resources::Failure>,
    usage_failed: bool,
    library_error: Option<DesktopError>,
    language: tray::Language,
    scan: Option<i64>,
    usage: Option<i64>,
    live: usage::live::ActivityMap,
}
struct Desktop {
    dir: PathBuf,
    startup: startup::Autostart,
    activity: Mutex<Activity>,
    tray: Result<tray::Items, DesktopError>,
    pinned: AtomicBool,
    worker: OnceLock<watch::Worker>,
    refresh: Mutex<()>,
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}
pub(crate) fn isolated() -> bool {
    cfg!(debug_assertions) && std::env::var_os("AGENTDECK_TEST_ROOT").is_some()
}
pub fn state(app: &AppHandle) -> DesktopState {
    let d = app.state::<Desktop>();
    let enabled = d.startup.enabled();
    let a = d.activity.lock().unwrap();
    DesktopState {
        extensions: app.state::<crate::extensions::Registry>().list(),
        collection_paused: a.paused,
        autostart_enabled: enabled.ok(),
        autostart_error: enabled.err(),
        autostart_supported: d.startup.supported(),
        tray_ready: d.tray.is_ok(),
        tray_reason: d.tray.as_ref().err().cloned(),
        version: app.package_info().version.to_string(),
        app_data_dir: d.dir.clone(),
        watcher_sources: a.sources.clone(),
        watcher_error: a.error,
        refresh_error: a.refresh_error(),
        scan_failure: a.scan_failure.clone(),
        usage_failed: a.usage_failed,
        library_error: a.library_error,
        last_scan_at: a.scan,
        last_usage_refresh_at: a.usage,
    }
}
pub(crate) fn changed(app: &AppHandle) {
    if let Err(e) = (DesktopStateChanged {}).emit(app) {
        eprintln!("desktop event: {e}")
    }
}
pub fn startup(app: &AppHandle, enabled: bool) -> Result<DesktopState, DesktopError> {
    app.state::<Desktop>().startup.set(enabled)?;
    changed(app);
    Ok(state(app))
}
impl Activity {
    fn refresh_error(&self) -> Option<DesktopError> {
        self.scan_failure
            .as_ref()
            .map(|_| DesktopError::Scan)
            .or(self.library_error)
            .or(self.usage_failed.then_some(DesktopError::Usage))
    }

    fn scanned(&mut self) {
        self.scan = Some(now());
        self.scan_failure = None;
    }

    fn pause(&mut self, path: PathBuf, paused: bool) -> std::io::Result<()> {
        if self.paused == paused {
            return Ok(());
        }
        if paused {
            std::fs::write(path, [])?
        } else if let Err(e) = std::fs::remove_file(path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            return Err(e);
        }
        self.paused = paused;
        self.live.clear();
        Ok(())
    }
}
#[test]
fn successful_rescan_clears_only_the_matching_fault() {
    let mut a = Activity {
        scan_failure: Some(crate::resources::IndexError::InvalidRoot.at("fixture")),
        usage_failed: true,
        error: Some(DesktopError::WatchIo),
        ..Activity::default()
    };
    assert!(matches!(a.refresh_error(), Some(DesktopError::Scan)));
    a.scanned();
    assert!(a.scan.is_some() && a.scan_failure.is_none());
    assert!(matches!(a.refresh_error(), Some(DesktopError::Usage)));
    assert!(matches!(a.error, Some(DesktopError::WatchIo)));
}

pub fn pause(app: &AppHandle, paused: bool) -> Result<DesktopState, DesktopError> {
    let d = app.state::<Desktop>();
    d.activity
        .lock()
        .unwrap()
        .pause(d.dir.join("collection.paused"), paused)
        .map_err(|_| DesktopError::Settings)?;
    let language = d.activity.lock().unwrap().language;
    if let Ok(items) = &d.tray
        && let Err(e) = tray::relabel(items, language, paused)
    {
        eprintln!("pause menu: {e}")
    }
    rewatch(app);
    changed(app);
    Ok(state(app))
}
pub fn set_language(app: &AppHandle, value: &str) -> Result<(), DesktopError> {
    let language = tray::Language::parse(value)?;
    let d = app.state::<Desktop>();
    let paused = d.activity.lock().unwrap().paused;
    let items = d.tray.as_ref().map_err(|e| *e)?;
    tray::relabel(items, language, paused).map_err(|e| {
        eprintln!("tray menu: {e}");
        DesktopError::TrayMenu
    })?;
    d.activity.lock().unwrap().language = language;
    Ok(())
}
pub fn rewatch(app: &AppHandle) {
    let d = app.state::<Desktop>();
    d.worker.get().unwrap().configure();
}
pub fn overview(app: &AppHandle) -> Result<summary::OverviewSummary, DesktopError> {
    let db = commands::open_index(app).map_err(|_| DesktopError::Database)?;
    let tx = db.unchecked_transaction()?;
    let d = app.state::<Desktop>();
    let error = {
        let a = d.activity.lock().unwrap();
        (a.error, a.refresh_error())
    };
    summary::summary(&tx, error)
}
pub fn library_created(app: &AppHandle) {
    rewatch(app);
    if let Err(e) = (ResourcesChanged {
        source: "library".into(),
    })
    .emit(app)
    {
        eprintln!("library event: {e}")
    }
}
pub fn scan_failed(app: &AppHandle, failure: &crate::resources::Failure) {
    app.state::<Desktop>().activity.lock().unwrap().scan_failure = Some(failure.clone());
    changed(app);
}
pub fn scan_completed(app: &AppHandle, source: String) {
    app.state::<Desktop>().activity.lock().unwrap().scanned();
    resource_event(app, source);
    rewatch(app);
}
pub fn resource_event(app: &AppHandle, source: String) {
    if let Err(e) = (ResourcesChanged { source }).emit(app) {
        eprintln!("resources event: {e}")
    }
    changed(app);
}
pub fn collect(
    app: &AppHandle,
    full: bool,
) -> Result<usage::collect::RefreshUsage, usage::UsageError> {
    collect_scoped(app, full, None)
}

fn collect_scoped(
    app: &AppHandle,
    full: bool,
    dirty: Option<&std::collections::BTreeSet<PathBuf>>,
) -> Result<usage::collect::RefreshUsage, usage::UsageError> {
    let mut db = commands::open_index(app).map_err(|_| usage::UsageError::Database)?;
    let before: i64 = db.query_row(
        "SELECT coalesce(max(rowid),0) FROM usage_records",
        [],
        |r| r.get(0),
    )?;
    let mut reconciled = false;
    let (home, _) = commands::roots(app).map_err(|_| usage::UsageError::ReadFailed)?;
    let mut collect = |paths| usage::collect::refresh_home(&mut db, &home, full, paths);
    let result = match dirty {
        Some(paths) => match collect(Some(paths)) {
            // Identity or checkpoint changed while processing a dirty path:
            // reconcile ownership and cursors once, not an unbounded retry.
            Err(usage::UsageError::StaleCursor) => {
                reconciled = true;
                collect(None)
            }
            other => other,
        },
        None => collect(None),
    };
    let mut report = match result {
        Ok(report) => report,
        Err(error) => {
            // A prior file may already have committed before this failure.
            if let Err(e) = (UsageUpdated {
                source: "all".into(),
                records_changed: true,
                quota_changed: true,
                range_start: None,
                range_end: None,
            })
            .emit(app)
            {
                eprintln!("usage event: {e}")
            }
            return Err(error);
        }
    };
    let activity_changed = !report.activity.is_empty();
    {
        let desktop = app.state::<Desktop>();
        let mut a = desktop.activity.lock().unwrap();
        let at = now();
        a.usage = Some(at);
        a.usage_failed = false;
        for (key, event) in std::mem::take(&mut report.activity) {
            if event.at <= at && a.live.get(&key).is_none_or(|prior| prior.at <= event.at) {
                a.live.insert(key, event);
            }
        }
        a.live.retain(|_, event| event.at > at - usage::live::HOUR);
    }
    // One notification per batch. A turn completion/backfill or replacement
    // can change older rows without inserting anything, so its range is unknown.
    let (source, start, end): (Option<String>, Option<i64>, Option<i64>) = db.query_row(
        "SELECT CASE WHEN count(DISTINCT source_key)=1 THEN min(source_key) END,
                min(occurred_at_ms),max(occurred_at_ms)+1 FROM usage_records WHERE rowid>?",
        [before],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let broad = full
        || reconciled
        || report.existing_records_changed
        || (report.inserted > 0 && start.is_none());
    if (broad || start.is_some() || report.quota_updates > 0 || activity_changed)
        && let Err(e) = (UsageUpdated {
            source: if broad {
                "all".into()
            } else {
                source.unwrap_or_else(|| "all".into())
            },
            records_changed: broad || start.is_some(),
            quota_changed: reconciled || report.quota_updates > 0,
            range_start: if broad { None } else { start },
            range_end: if broad { None } else { end },
        })
        .emit(app)
    {
        eprintln!("usage event: {e}")
    }
    changed(app);
    Ok(report)
}
// One pass over registered items and distributions. No file writes or recursive discovery.
fn review_library(
    db: &rusqlite::Connection,
    activity: &Mutex<Activity>,
    source: &str,
) -> Result<Option<ResourcesChanged>, DesktopError> {
    let tx = db.unchecked_transaction()?;
    crate::library::health(&tx).map_err(|_| DesktopError::Library)?;
    let mut a = activity.lock().unwrap();
    if a.paused {
        return Ok(None);
    }
    a.scan = Some(now());
    Ok(Some(ResourcesChanged {
        source: source.into(),
    }))
}
pub fn refresh(
    app: &AppHandle,
    resources: bool,
    usage: bool,
    source: String,
    automatic: bool,
) -> Result<(), DesktopError> {
    refresh_scoped(app, resources, usage, source, automatic, None)
}
fn refresh_scoped(
    app: &AppHandle,
    resources: bool,
    usage: bool,
    source: String,
    automatic: bool,
    dirty: Option<&std::collections::BTreeSet<PathBuf>>,
) -> Result<(), DesktopError> {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let d = app.state::<Desktop>();
    let _guard = if automatic {
        d.refresh.lock().unwrap()
    } else {
        d.refresh.try_lock().map_err(|_| DesktopError::Busy)?
    };
    let paused = || automatic && d.activity.lock().unwrap().paused;
    if paused() {
        return Ok(());
    }
    let task_id = NEXT.fetch_add(1, Ordering::Relaxed);
    let progress = |stage: &str, progress, done, error| {
        if let Err(e) = (ScanProgress {
            task_id,
            stage: stage.into(),
            progress,
            done,
            error,
        })
        .emit(app)
        {
            eprintln!("progress event: {e}")
        }
    };
    let result = (|| {
        if resources {
            progress("resources", 0, false, None);
            commands::refresh(app, None).map_err(|failure| {
                d.activity.lock().unwrap().scan_failure = Some(failure);
                DesktopError::Scan
            })?;
            scan_completed(app, source.clone());
        }
        if source == "library" || (!automatic && d.activity.lock().unwrap().library_error.is_some())
        {
            progress("library", 0, false, None);
            let check = rusqlite::Connection::open_with_flags(
                d.dir.join("skills.db"),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .map_err(DesktopError::from)
            .and_then(|db| review_library(&db, &d.activity, &source));
            d.activity.lock().unwrap().library_error = check.as_ref().err().copied();
            if let Some(event) = check?
                && !resources
                && let Err(e) = event.emit(app)
            {
                eprintln!("library event: {e}")
            }
        }
        if usage && !paused() {
            progress("usage", if resources { 50 } else { 0 }, false, None);
            collect_scoped(app, false, if resources { None } else { dirty }).map_err(|_| {
                d.activity.lock().unwrap().usage_failed = true;
                DesktopError::Usage
            })?;
        }
        Ok(())
    })();
    changed(app);
    progress("done", 100, true, result.err());
    result
}
pub fn live_monitor(app: &AppHandle) -> Result<usage::live::LiveMonitor, usage::UsageError> {
    let db = commands::open_index(app).map_err(|_| usage::UsageError::Database)?;
    let events = app.state::<Desktop>().activity.lock().unwrap().live.clone();
    usage::live::snapshot(&db, now(), events)
}
pub fn show_monitor(app: &AppHandle) -> Result<(), DesktopError> {
    tray::panel(app, true).map_err(|_| DesktopError::Window)
}
pub use tray::configure_panel;
pub fn open(app: &AppHandle, route: Option<String>) -> Result<(), DesktopError> {
    tray::open(app, route).map_err(|_| DesktopError::Window)
}
fn show_main(silent: bool, tray_ready: bool) -> bool {
    !silent || !tray_ready
}
#[test]
fn tray_startup() {
    assert!(!show_main(true, true));
    assert!(show_main(true, false));
    assert!(show_main(false, true));
}
#[cfg(all(windows, debug_assertions, feature = "exn-native-proof"))]
pub(crate) fn proof_popover(app: &AppHandle) -> Result<(), DesktopError> {
    if !isolated() {
        return Err(DesktopError::Unsupported);
    }
    tray::panel(app, true)?;
    Ok(())
}
pub fn run(api: tauri_specta::Builder<tauri::Wry>) {
    let cycle = std::env::args().any(|v| v == "--cycle");
    let silent = std::env::args().any(|v| v == "--silent");
    let invoke = api.invoke_handler();
    #[cfg(all(windows, debug_assertions, feature = "exn-native-proof"))]
    let fixture: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
        crate::extensions::panel_fixture::exn_fixture,
        crate::extensions::panel_fixture::exn_offline_canary,
        crate::extensions::panel_fixture::exn_fixture_manifest,
        crate::extensions::panel_fixture::exn_active_panel
    ];
    let app = tauri::Builder::default()
        .append_invoke_initialization_script(if cfg!(feature = "news-panel") {
            ";if(self===top)window.__AGENTDECK_NEWS__=true;"
        } else {
            ""
        })
        .manage(commands::DocumentSelectionState::default())
        .manage(crate::extensions::news::News::default())
        .invoke_handler(move |call| {
            #[cfg(all(windows, debug_assertions, feature = "exn-native-proof"))]
            if call.message.command() == "exn_active_panel" {
                if isolated() && call.message.webview_ref().label() == "extension-native-proof" {
                    return fixture(call);
                }
                call.resolver.reject(DesktopError::Unsupported);
                return true;
            }
            #[cfg(all(windows, debug_assertions, feature = "exn-native-proof"))]
            if matches!(
                call.message.command(),
                "exn_fixture" | "exn_offline_canary" | "exn_fixture_manifest"
            ) {
                if isolated()
                    && call.message.webview_ref().label() == "main"
                    && crate::extensions::authorized(&call.message)
                {
                    return fixture(call);
                }
                call.resolver.reject(DesktopError::Unsupported);
                return true;
            }
            if crate::extensions::authorized(&call.message) {
                invoke(call)
            } else {
                call.resolver.reject(DesktopError::Unsupported);
                true
            }
        })
        .setup(move |app| {
            #[cfg(all(windows, debug_assertions, feature = "exn-native-proof"))]
            if isolated() {
                eprintln!("EXN: native setup reached");
            }
            api.mount_events(app)?;
            let dir = commands::data_dir(app.handle())
                .map_err(|_| std::io::Error::other("app data directory unavailable"))?;
            crate::storage::prepare_directory(&dir)?;
            app.manage(crate::extensions::Registry::load(&dir)?);
            #[cfg(all(windows, debug_assertions, feature = "exn-native-proof"))]
            if isolated() {
                eprintln!("EXN: registry ready");
            }
            crate::extensions::listen(app.handle());
            let paused = dir.join("collection.paused").try_exists()?;
            let tray = tray::install(app.handle(), paused).map_err(|e| {
                eprintln!("tray setup: {e}");
                DesktopError::TraySetup
            });
            let show = show_main(silent, tray.is_ok());
            app.manage(Desktop {
                dir,
                startup: startup::Autostart::system(isolated())?,
                activity: Mutex::new(Activity {
                    paused,
                    ..Default::default()
                }),
                tray,
                pinned: AtomicBool::new(false),
                worker: OnceLock::new(),
                refresh: Mutex::new(()),
            });
            let desktop = app.state::<Desktop>();
            let worker = desktop
                .worker
                .get_or_init(|| watch::Worker::start(app.handle().clone()));
            worker.configure();
            if show {
                tray::open(app.handle(), None)?;
                #[cfg(all(windows, debug_assertions, feature = "exn-native-proof"))]
                if isolated() {
                    eprintln!("EXN: main window created");
                }
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("build app");
    let mut reopened = false;
    app.run(move |handle, event| match event {
        RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::Destroyed,
            ..
        } if label == "main" => {
            handle.state::<crate::extensions::news::News>().invalidate();
        }
        RunEvent::ExitRequested {
            api, code: None, ..
        } if cycle && !reopened => {
            api.prevent_exit();
            reopened = true;
            let h = handle.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(10));
                if let Err(e) = tray::open(&h, None) {
                    eprintln!("cycle: {e}");
                    h.exit(1)
                }
            });
        }
        RunEvent::ExitRequested {
            api, code: None, ..
        } if !cycle && handle.state::<Desktop>().tray.is_ok() => api.prevent_exit(),
        RunEvent::Exit => handle.state::<Desktop>().worker.get().unwrap().stop(),
        _ => (),
    });
}
#[test]
fn pause_resume() {
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("collection.paused");
    let mut a = Activity::default();
    a.pause(marker.clone(), true).unwrap();
    assert!(a.paused && marker.exists());
    a.pause(marker.clone(), false).unwrap();
    assert!(!a.paused && !marker.exists());
    a.pause(marker.clone(), true).unwrap();
    std::fs::remove_file(&marker).unwrap();
    a.pause(marker, false).unwrap();
    assert!(!a.paused);
}

#[test]
fn directory_event() {
    watch::directory_event()
}
