use super::*;
use crate::{library, resources};
use notify::{EventKind, RecursiveMode, Watcher, event::ModifyKind};
use std::{
    collections::BTreeSet,
    path::Path,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

enum Signal {
    Configure,
    Stop,
    Paths(Vec<PathBuf>, bool),
    Rescan,
    Error(DesktopError),
}
pub(super) struct Worker {
    tx: Sender<Signal>,
    thread: Mutex<Option<thread::JoinHandle<()>>>,
}
impl Worker {
    pub fn start(app: AppHandle) -> Self {
        let (tx, rx) = mpsc::channel();
        let send = tx.clone();
        let thread = thread::spawn(move || run(app, send, rx));
        Self {
            tx,
            thread: Mutex::new(Some(thread)),
        }
    }
    pub fn configure(&self) {
        if self.tx.send(Signal::Configure).is_err() {
            eprintln!("watcher stopped")
        }
    }
    pub fn stop(&self) {
        if self.tx.send(Signal::Stop).is_err() {
            eprintln!("watcher disconnected")
        }
        self.thread
            .lock()
            .unwrap()
            .take()
            .unwrap()
            .join()
            .expect("watcher thread");
    }
}
fn failure(e: notify::Error) -> DesktopError {
    eprintln!("watch: {e}");
    match e.kind {
        notify::ErrorKind::PathNotFound => DesktopError::WatchPathMissing,
        notify::ErrorKind::Io(_) => DesktopError::WatchIo,
        _ => DesktopError::WatchNotify,
    }
}
fn watch(tx: Sender<Signal>) -> notify::Result<notify::RecommendedWatcher> {
    notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let message = match event {
            Ok(e) if e.need_rescan() => Signal::Rescan,
            Ok(e) if e.kind.is_create() || e.kind.is_modify() || e.kind.is_remove() => {
                // Windows gives Modify(Any) for changed files. Ownership and
                // link count are verified again by the incremental collector.
                let content = matches!(
                    e.kind,
                    EventKind::Modify(ModifyKind::Data(_) | ModifyKind::Any)
                );
                Signal::Paths(e.paths, content)
            }
            Ok(_) => return,
            Err(e) => Signal::Error(failure(e)),
        };
        // The receiver is dropped on shutdown. A pending Windows callback may still run.
        if tx.send(message).is_err() {
            eprintln!("watcher closed during notification")
        }
    })
}
#[derive(Default, PartialEq)]
struct Sources {
    roots: Vec<PathBuf>,
    logs: Vec<PathBuf>,
    conversations: Vec<PathBuf>,
    zcode: Option<PathBuf>,
    workbuddy: Vec<PathBuf>,
    client_roots: Vec<PathBuf>,
    projects: Vec<PathBuf>,
    library: PathBuf,
}
fn sources(app: &AppHandle) -> Result<Sources, DesktopError> {
    let db = commands::open_index(app).map_err(|_| DesktopError::Database)?;
    let mut s = Sources::default();
    let (home, _) = commands::roots(app).map_err(|_| DesktopError::WatchIo)?;
    for (_, root) in crate::agents::workbuddy::roots(&home) {
        if root.is_dir() && crate::backup::check(&root).is_ok() {
            let logs = root.join("projects");
            if logs.is_dir() && crate::backup::check(&logs).is_ok() {
                s.roots.push(logs);
            }
            s.workbuddy.push(root.clone());
            s.roots.push(root);
        }
    }
    let ledger = crate::agents::zcode::ledger(&home);
    let dir = ledger.parent().unwrap();
    if dir.is_dir() && crate::backup::check(dir).is_ok() {
        s.roots.push(dir.to_owned());
        s.zcode = Some(ledger);
    }
    for dir in crate::agents::antigravity::roots(&home) {
        if dir.is_dir() && crate::backup::check(&dir).is_ok() {
            s.conversations.push(dir.clone());
            s.roots.push(dir);
        }
    }
    for a in resources::agents(&db).map_err(|_| DesktopError::Database)? {
        if let Some(shared) =
            crate::agents::shared_skills(&a).map_err(|_| DesktopError::WatchSharedSkills)?
        {
            s.client_roots.push(shared.clone());
            s.roots.push(shared);
        }
        let path = PathBuf::from(a.root);
        s.logs
            .push(path.join(crate::agents::usage::directory(a.client)));
        s.client_roots.push(path.clone());
        s.roots.push(path);
    }
    for p in resources::inventory::projects(&db).map_err(|_| DesktopError::Database)? {
        s.projects.push(p.root().into());
        s.roots.push(p.root().into())
    }
    s.library = library::root(&db).map_err(|_| DesktopError::Library)?;
    if s.library.try_exists().map_err(|_| DesktopError::Library)? {
        s.roots.push(s.library.clone())
    }
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("AGENTDECK_P0_FIXTURE") {
        s.roots.push(dir.into())
    }
    s.roots.sort();
    s.roots.dedup();
    Ok(s)
}
#[derive(Default)]
struct Batch {
    resources: bool,
    usage: bool,
    library: bool,
    project_changed: bool,
    full_usage: bool,
    dirty: BTreeSet<PathBuf>,
}
// For registered projects only, resource discovery reads the documented
// client configuration/skill roots (not source code or compiled output).
fn below(path: &Path, root: &Path) -> bool {
    // The common notification keeps the watch root's spelling. Only perform
    // Windows ordinal path comparisons for a possible case/spelling alias.
    if path.starts_with(root) {
        return true;
    }
    #[cfg(windows)]
    {
        path.ancestors()
            .any(|parent| resources::same_entry(parent, root).unwrap_or(false))
    }
    #[cfg(not(windows))]
    false
}
fn project_resource(path: &Path, project: &Path) -> bool {
    resources::same_entry(path, project).unwrap_or(true)
        || [".agents", ".codex", ".claude", ".dsh", ".mcp.json"]
            .iter()
            .any(|relative| below(path, &project.join(relative)))
}

impl Batch {
    fn add(&mut self, s: &Sources, paths: Vec<PathBuf>, content: bool) {
        for mut p in paths {
            let buddy = s.workbuddy.iter().find(|root| p.starts_with(root));
            if let Some(root) = buddy {
                let logs = root.join("projects");
                if p == logs {
                    if !s.roots.contains(&logs) || !logs.is_dir() {
                        self.reconcile();
                    }
                    continue;
                }
                if p.parent() == Some(root.as_path())
                    && matches!(
                        p.file_name().and_then(|v| v.to_str()),
                        Some("workbuddy.db" | "workbuddy.db-wal")
                    )
                {
                    p.set_extension("db");
                } else if !p.starts_with(&logs) || p.extension().is_none_or(|v| v != "jsonl") {
                    continue;
                }
            }
            let zcode = s.zcode.as_ref().is_some_and(|db| p.parent() == db.parent());
            if zcode {
                if !matches!(
                    p.file_name().and_then(|f| f.to_str()),
                    Some("db.sqlite" | "db.sqlite-wal")
                ) {
                    continue;
                }
                p.set_extension("sqlite");
            }
            let conversation = s.conversations.iter().any(|root| below(&p, root));
            if buddy.is_some() || zcode || conversation || s.logs.iter().any(|root| below(&p, root))
            {
                // SQLite readers touch shared memory. Only actual databases
                // and WAL changes can publish usage, including checkpoints.
                if conversation
                    && !matches!(
                        p.extension().and_then(|ext| ext.to_str()),
                        Some("db" | "db-wal")
                    )
                {
                    continue;
                }
                self.usage = true;
                if (buddy.is_none() && !conversation && !zcode && !content)
                    || self.dirty.len() >= 1024
                {
                    self.full_usage = true;
                    self.dirty.clear();
                } else if !self.full_usage {
                    self.dirty.insert(if conversation {
                        p.with_extension("db")
                    } else {
                        p
                    });
                }
            } else if !s.library.as_os_str().is_empty() && below(&p, &s.library) {
                self.library = true;
            } else if s.client_roots.iter().any(|root| below(&p, root)) {
                self.resources = true;
            } else if s.projects.iter().any(|root| below(&p, root)) {
                if s.projects.iter().any(|root| project_resource(&p, root)) {
                    self.resources = true;
                } else {
                    self.project_changed = true;
                }
            } else {
                self.resources = true;
            }
        }
    }
    fn reconcile(&mut self) {
        self.resources = true;
        self.usage = true;
        self.full_usage = true;
        self.dirty.clear();
    }
    fn source(&self) -> &'static str {
        if self.library {
            "library"
        } else {
            "filesystem"
        }
    }
    fn pending(&self) -> bool {
        self.resources || self.usage || self.library || self.project_changed
    }
}

fn next(rx: &Receiver<Signal>, pending: bool) -> Option<Signal> {
    if !pending {
        return Some(rx.recv().expect("watcher control"));
    }
    match rx.recv_timeout(Duration::from_millis(350)) {
        Ok(s) => Some(s),
        Err(RecvTimeoutError::Timeout) => None,
        Err(RecvTimeoutError::Disconnected) => unreachable!(),
    }
}
fn run(app: AppHandle, tx: Sender<Signal>, rx: Receiver<Signal>) {
    let d = app.state::<Desktop>();
    let mut watcher = None;
    let mut current = Sources::default();
    let mut batch = Batch::default();
    let mut inactive = true;
    let mut pending_since = None;
    loop {
        // Bound the debounce under continuous writes, even when notifications
        // arrive faster than the quiet period.
        let ready = batch.usage
            && pending_since.is_some_and(|t: Instant| t.elapsed() >= Duration::from_secs(1));
        match if ready {
            None
        } else {
            next(&rx, batch.pending())
        } {
            Some(Signal::Stop) => break,
            Some(Signal::Configure) => {
                let paused = d.activity.lock().unwrap().paused;
                let mut error = None;
                let desired = if paused {
                    Sources::default()
                } else {
                    match sources(&app) {
                        Ok(s) => s,
                        Err(e) => {
                            error = Some(e);
                            Sources::default()
                        }
                    }
                };
                let reconfigured = desired != current;
                if reconfigured || watcher.is_none() {
                    watcher = None;
                    let mut active = vec![];
                    if !desired.roots.is_empty() {
                        match watch(tx.clone()) {
                            Ok(mut w) => {
                                for path in &desired.roots {
                                    let mode = if desired.workbuddy.contains(path)
                                        || desired.conversations.contains(path)
                                        || desired
                                            .zcode
                                            .as_ref()
                                            .is_some_and(|db| db.parent() == Some(path))
                                    {
                                        RecursiveMode::NonRecursive
                                    } else {
                                        RecursiveMode::Recursive
                                    };
                                    match w.watch(path, mode) {
                                        Ok(()) => active.push(path.clone()),
                                        Err(e) => error = Some(failure(e)),
                                    }
                                }
                                watcher = Some(w);
                            }
                            Err(e) => error = Some(failure(e)),
                        }
                    }
                    let mut a = d.activity.lock().unwrap();
                    a.sources = active;
                    a.error = error;
                    current = desired;
                } else if error.is_some() {
                    d.activity.lock().unwrap().error = error
                }
                if paused {
                    pending_since = None;
                    batch = Batch::default()
                } else if inactive || reconfigured {
                    batch.reconcile();
                }
                inactive = paused;
                changed(&app);
            }
            Some(Signal::Error(e)) => {
                d.activity.lock().unwrap().error = Some(e);
                if !d.activity.lock().unwrap().paused {
                    batch.reconcile();
                    batch.library = true;
                }
                changed(&app)
            }
            Some(Signal::Rescan) => {
                if !d.activity.lock().unwrap().paused {
                    batch.reconcile();
                    batch.library = true;
                }
            }
            Some(Signal::Paths(paths, content)) => {
                if !d.activity.lock().unwrap().paused {
                    let paths = paths
                        .into_iter()
                        .filter(|p| {
                            p.starts_with(&current.library)
                                || !p.starts_with(&d.dir)
                                || current.roots.iter().any(|root| {
                                    root != &d.dir
                                        && root.starts_with(&d.dir)
                                        && p.starts_with(root)
                                })
                        })
                        .collect();
                    batch.add(&current, paths, content)
                }
            }
            None => {
                pending_since = None;
                let b = std::mem::take(&mut batch);
                if d.activity.lock().unwrap().paused {
                    continue;
                }
                if b.project_changed && !b.resources && !b.library {
                    if let Err(error) = (ResourcesChanged {
                        source: "project".into(),
                    })
                    .emit(&app)
                    {
                        eprintln!("project event: {error}");
                    }
                    if !b.usage {
                        continue;
                    }
                }
                let dirty = (!b.full_usage).then_some(&b.dirty);
                if let Err(e) =
                    refresh_scoped(&app, b.resources, b.usage, b.source().into(), true, dirty)
                {
                    eprintln!("automatic refresh: {e:?}");
                }
            }
        }
        if batch.usage {
            pending_since.get_or_insert_with(Instant::now);
        }
    }
}

#[cfg(test)]
pub(super) fn directory_event() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    let mut w = watch(tx.clone()).unwrap();
    w.watch(dir.path(), RecursiveMode::Recursive).unwrap();
    let p = dir.path().join("sample");
    std::fs::write(&p, "one").unwrap();
    std::fs::write(&p, "two").unwrap();
    let mut batch = Batch::default();
    let sources = Sources {
        library: dir.path().join("library"),
        logs: vec![dir.path().join("sessions")],
        ..Default::default()
    };
    let Signal::Paths(paths, content) = rx.recv_timeout(Duration::from_secs(3)).unwrap() else {
        panic!("expected file notification")
    };
    batch.add(&sources, paths, content);
    while let Some(Signal::Paths(paths, content)) = next(&rx, true) {
        batch.add(&sources, paths, content)
    }
    assert!(batch.resources && !batch.usage);
    batch = Batch::default();
    batch.add(&sources, vec![dir.path().join("sessions/log.jsonl")], true);
    assert!(batch.usage && !batch.resources);
    let thread = thread::spawn(move || {
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(2)),
            Ok(Signal::Stop)
        ));
        drop(w);
    });
    let worker = Worker {
        tx,
        thread: Mutex::new(Some(thread)),
    };
    worker.stop();
    std::fs::write(&p, "after stop").unwrap();
    assert!(worker.tx.send(Signal::Configure).is_err());
}

#[test]
fn library_review_also_runs_in_a_mixed_batch() {
    let dir = tempfile::tempdir().unwrap();
    let sources = Sources {
        library: dir.path().join("library"),
        ..Default::default()
    };
    let mut batch = Batch::default();
    batch.add(&sources, vec![sources.library.join("item/SKILL.md")], false);
    assert!(batch.pending() && !batch.resources && !batch.usage);
    let db = crate::storage::open(&dir.path().join("skills.db")).unwrap();
    db.execute_batch("PRAGMA query_only=ON").unwrap();
    let activity = Mutex::new(Activity::default());
    let event = review_library(&db, &activity, batch.source())
        .unwrap()
        .unwrap();
    assert_eq!(event.source, "library");
    batch.add(
        &sources,
        vec![dir.path().join("client/skills/one/SKILL.md")],
        true,
    );
    assert!(batch.resources && batch.library);
    assert_eq!(batch.source(), "library");
    assert!(activity.lock().unwrap().scan.is_some());
    db.execute_batch("PRAGMA query_only=OFF; DROP TABLE distributions")
        .unwrap();
    assert!(matches!(
        review_library(&db, &activity, batch.source()),
        Err(DesktopError::Library)
    ));
}

#[test]
fn workbuddy_routes_only_metering_events_to_the_usage_collector() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join(".workbuddy");
    let s = Sources {
        workbuddy: vec![root.clone()],
        ..Default::default()
    };
    let mut batch = Batch::default();
    batch.add(
        &s,
        vec![
            root.join("workbuddy.db-shm"),
            root.join("config.json"),
            root.join("projects/project/other.txt"),
        ],
        true,
    );
    assert!(!batch.pending());
    let file = root.join("projects/project/session/subagents/agent.jsonl");
    batch.add(
        &s,
        vec![
            root.join("workbuddy.db-wal"),
            root.join("workbuddy.db"),
            file.clone(),
        ],
        false,
    );
    assert!(batch.usage && !batch.resources && !batch.full_usage);
    assert_eq!(
        batch.dirty,
        BTreeSet::from([root.join("workbuddy.db"), file])
    );
}

#[test]
fn zcode_wal_and_database_events_share_one_dirty_ledger() {
    let tmp = tempfile::tempdir().unwrap();
    let db = crate::agents::zcode::ledger(tmp.path());
    let sources = Sources {
        zcode: Some(db.clone()),
        ..Default::default()
    };
    let mut batch = Batch::default();
    batch.add(
        &sources,
        vec![
            db.with_extension("sqlite-shm"),
            db.with_file_name("other.sqlite"),
        ],
        false,
    );
    assert!(!batch.pending());
    batch.add(
        &sources,
        vec![db.with_extension("sqlite-wal"), db.clone()],
        false,
    );
    assert!(batch.usage && !batch.resources && !batch.full_usage);
    assert_eq!(batch.dirty, BTreeSet::from([db]));
}

#[test]
fn antigravity_watches_commits_without_listening_to_its_own_shm_reads() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("00000000-0000-4000-8000-000000000001.db");
    let source = rusqlite::Connection::open(&path).unwrap();
    source
        .execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE steps(idx INTEGER)")
        .unwrap();
    let sources = Sources {
        conversations: vec![dir.path().into()],
        ..Default::default()
    };
    let mut batch = Batch::default();
    batch.add(&sources, vec![path.with_extension("db-shm")], false);
    assert!(!batch.pending());
    let (tx, rx) = mpsc::channel();
    let mut watcher = watch(tx).unwrap();
    watcher
        .watch(dir.path(), RecursiveMode::NonRecursive)
        .unwrap();
    source.execute_batch("INSERT INTO steps VALUES(1)").unwrap();
    let mut saw_wal = false;
    while let Ok(Signal::Paths(paths, content)) = rx.recv_timeout(Duration::from_secs(2)) {
        saw_wal |= paths.contains(&path.with_extension("db-wal"));
        batch.add(&sources, paths, content);
        if saw_wal {
            break;
        }
    }
    assert!(saw_wal && batch.usage && !batch.resources && !batch.full_usage);
    assert_eq!(batch.dirty, BTreeSet::from([path]));
}

#[test]
fn ordinary_project_writes_do_not_rescan_client_resources_and_usage_tracks_dirty_paths() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    let logs = dir.path().join("client/sessions");
    let sources = Sources {
        projects: vec![project.clone()],
        logs: vec![logs.clone()],
        client_roots: vec![dir.path().join("client")],
        ..Default::default()
    };
    let mut batch = Batch::default();
    batch.add(&sources, vec![project.join("target/debug/output")], false);
    assert!(batch.project_changed && !batch.resources && !batch.usage);
    batch.add(
        &sources,
        vec![project.join(".agents/skills/example/SKILL.md")],
        true,
    );
    assert!(batch.resources);
    let mut batch = Batch::default();
    let file = logs.join("rollout.jsonl");
    batch.add(&sources, vec![file.clone(), file.clone()], true);
    assert!(batch.usage && !batch.full_usage);
    assert_eq!(batch.dirty, BTreeSet::from([file.clone()]));
    batch.add(&sources, vec![file], false);
    assert!(batch.full_usage && batch.dirty.is_empty());
    batch.reconcile();
    assert!(batch.resources && batch.usage && batch.full_usage);
}
