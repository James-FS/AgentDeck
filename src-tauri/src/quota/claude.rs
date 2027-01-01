//! Optional status-line command. No session or account payload is stored.
use super::{
    QuotaError::{self, *},
    QuotaSource, QuotaWindow, Snapshot,
};
use crate::resources::Client;
use serde::Deserialize;
use std::{
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Status {
    rate_limits: Option<Limits>,
}
#[derive(Deserialize)]
struct Limits {
    five_hour: Option<Window>,
    seven_day: Option<Window>,
}
#[derive(Deserialize)]
struct Window {
    used_percentage: f64,
    resets_at: i64,
}

fn observe(input: impl Read, now: i64) -> Result<Option<Snapshot>, QuotaError> {
    const MAX: u64 = 1024 * 1024;
    let mut stream = input.take(MAX + 1);
    let status: Status = serde_json::from_reader(&mut stream).map_err(|_| InvalidSnapshot)?;
    if stream.limit() == 0 {
        return Err(InvalidSnapshot);
    }
    let Some(limits) = status.rate_limits else {
        return Ok(None);
    };
    let mut windows = Vec::new();
    for (slot, hours) in [(limits.five_hour, 5), (limits.seven_day, 168)] {
        let Some(w) = slot else { continue };
        if !(0.0..=100.0).contains(&w.used_percentage) {
            return Err(InvalidSnapshot);
        }
        let reset = w
            .resets_at
            .checked_mul(1000)
            .filter(|v| *v > now)
            .ok_or(InvalidSnapshot)?;
        windows.push(QuotaWindow {
            used_ratio: Some(w.used_percentage / 100.),
            period_ms: Some(hours * 3600000),
            reset_at_ms: Some(reset),
            ..Default::default()
        });
    }
    let Some(expires) = windows.iter().filter_map(|w| w.reset_at_ms).min() else {
        return Ok(None);
    };
    Ok(Some(Snapshot {
        source: QuotaSource::Local,
        windows,
        fetched_at_ms: now,
        expires_at_ms: Some(expires),
    }))
}

fn persist(dir: &Path, root: &Path, snapshot: &Snapshot) -> Result<(), QuotaError> {
    let path = dir.join("skills.db");
    crate::backup::check(&path).map_err(|_| Database)?;
    if dir
        .join("state.sqlite")
        .try_exists()
        .map_err(|_| Database)?
    {
        return Err(Database);
    }
    crate::backup::check(root).map_err(|_| InvalidInstance)?;
    let canonical = root.canonicalize().map_err(|_| InvalidInstance)?;
    let db =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    let agent = crate::resources::agents(&db)
        .map_err(|_| Database)?
        .into_iter()
        .find(|a| a.client == Client::ClaudeCode && canonical == Path::new(&a.root))
        .ok_or(InvalidInstance)?;
    if !dir
        .join("collection.paused")
        .try_exists()
        .map_err(|_| Database)?
    {
        super::store_local(&db, &agent.id, snapshot)?;
    }
    Ok(())
}
pub fn statusline() -> Result<(), QuotaError> {
    let Some(s) = observe(std::io::stdin().lock(), super::now_ms()?)? else {
        return Ok(());
    };
    let (dir, root) = if cfg!(debug_assertions) {
        let fixture = PathBuf::from(std::env::var_os("AGENTDECK_TEST_ROOT").ok_or(Database)?);
        (fixture.clone(), fixture.join(".claude"))
    } else {
        let dir =
            PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(Database)?).join("AgentDeck-v2");
        let root = match std::env::var_os("CLAUDE_CONFIG_DIR") {
            Some(path) => PathBuf::from(path),
            None => PathBuf::from(std::env::var_os("USERPROFILE").ok_or(InvalidInstance)?)
                .join(".claude"),
        };
        (dir, root)
    };
    persist(&dir, &root, &s)?;
    let labels = s
        .windows
        .iter()
        .map(|w| {
            format!(
                "{} {:.1}%",
                if w.period_ms == Some(18000000) {
                    "5h"
                } else {
                    "7d"
                },
                w.used_ratio.unwrap() * 100.
            )
        })
        .collect::<Vec<_>>();
    println!("{}", labels.join(" · "));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_status_ignores_context_and_protects_pause_and_identity() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(".claude");
        std::fs::create_dir_all(root.join("projects")).unwrap();
        let mut db = crate::storage::open(&dir.path().join("skills.db")).unwrap();
        let agents = crate::resources::initialize(&mut db, dir.path().into(), None).unwrap();
        let id = &agents
            .iter()
            .find(|a| a.client == Client::ClaudeCode)
            .unwrap()
            .id;
        let input=br#"{"session_id":"SYNTHETIC_PRIVATE","rate_limits":{"five_hour":{"used_percentage":10,"resets_at":100},"seven_day":{"used_percentage":35,"resets_at":800}}}"#;
        let s = observe(&input[..], 1).unwrap().unwrap();
        assert_eq!(s.expires_at_ms, Some(100000));
        assert_eq!(s.windows[1].period_ms, Some(604800000));
        assert!(
            observe(&br#"{"context_window":{"used_percentage":95}}"#[..], 1)
                .unwrap()
                .is_none()
        );
        assert!(matches!(observe(&input[..], 100000), Err(InvalidSnapshot)));
        assert_eq!(persist(dir.path(), dir.path(), &s), Err(InvalidInstance));
        persist(dir.path(), &root, &s).unwrap();
        std::fs::write(dir.path().join("collection.paused"), "").unwrap();
        persist(dir.path(), &root, &observe(&input[..], 2).unwrap().unwrap()).unwrap();
        let state = crate::quota::get(&db, id, None).unwrap();
        assert!(
            !serde_json::to_string(&state)
                .unwrap()
                .contains("SYNTHETIC_PRIVATE")
        );
        assert_eq!(state.snapshot.unwrap().fetched_at_ms, 1);
    }
}
