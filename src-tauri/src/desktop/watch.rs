use super::*;
use crate::{library, resources};
use notify::{RecursiveMode, Watcher};
use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

enum Signal {
    Configure,
    Stop,
    Paths(Vec<PathBuf>),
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
            Ok(e) if e.kind.is_create() || e.kind.is_modify() || e.kind.is_remove() => {
                Signal::Paths(e.paths)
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
    library: PathBuf,
}
fn sources(app: &AppHandle) -> Result<Sources, DesktopError> {
    let db = commands::open_index(app).map_err(|_| DesktopError::Database)?;
    let mut s = Sources::default();
    for a in resources::agents(&db).map_err(|_| DesktopError::Database)? {
        if let Some(shared) = crate::agents::shared_skills(&a).map_err(|_| DesktopError::Scan)? {
            s.roots.push(shared);
        }
        let path = PathBuf::from(a.root);
        s.logs
            .push(path.join(crate::agents::usage::directory(a.client)));
        s.roots.push(path);
    }
    for p in resources::inventory::projects(&db).map_err(|_| DesktopError::Database)? {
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
}
impl Batch {
    fn add(&mut self, s: &Sources, paths: Vec<PathBuf>) {
        for p in paths {
            if s.logs.iter().any(|root| p.starts_with(root)) {
                self.usage = true
            } else if p.starts_with(&s.library) {
                self.library = true
            } else {
                self.resources = true
            }
        }
    }
    fn source(&self) -> &'static str {
        if self.library {
            "library"
        } else {
            "filesystem"
        }
    }
    fn pending(&self) -> bool {
        self.resources || self.usage || self.library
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
                if desired != current || watcher.is_none() {
                    watcher = None;
                    let mut active = vec![];
                    if !desired.roots.is_empty() {
                        match watch(tx.clone()) {
                            Ok(mut w) => {
                                for path in &desired.roots {
                                    match w.watch(path, RecursiveMode::Recursive) {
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
                } else if inactive {
                    batch.resources = true;
                    batch.usage = true
                }
                inactive = paused;
                changed(&app);
            }
            Some(Signal::Error(e)) => {
                d.activity.lock().unwrap().error = Some(e);
                changed(&app)
            }
            Some(Signal::Paths(paths)) => {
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
                    batch.add(&current, paths)
                }
            }
            None => {
                pending_since = None;
                let b = std::mem::take(&mut batch);
                if d.activity.lock().unwrap().paused {
                    continue;
                }
                if let Err(e) = refresh(&app, b.resources, b.usage, b.source().into(), true) {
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
    let Signal::Paths(paths) = rx.recv_timeout(Duration::from_secs(3)).unwrap() else {
        panic!("expected file notification")
    };
    batch.add(&sources, paths);
    while let Some(Signal::Paths(paths)) = next(&rx, true) {
        batch.add(&sources, paths)
    }
    assert!(batch.resources && !batch.usage);
    batch = Batch::default();
    batch.add(&sources, vec![dir.path().join("sessions/log.jsonl")]);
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
    batch.add(&sources, vec![sources.library.join("item/SKILL.md")]);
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
