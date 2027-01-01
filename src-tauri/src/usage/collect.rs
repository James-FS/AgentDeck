mod antigravity;
mod sqlite;
mod workbuddy;
mod zcode;

use super::{ingest::*, *};
use crate::{
    agents::{harness::session::Artifact, usage as adapter},
    backup, resources,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{Read, Seek},
    path::{Path, PathBuf},
};

#[derive(Default, Serialize, Type)]
pub struct RefreshUsage {
    pub scanned_files: u32,
    pub inserted: u32,
    pub unsupported_files: u32,
    pub unreadable_sessions: u32,
    pub skipped_lines: u32,
    pub unsafe_entries: u32,
    pub ambiguous_files: u32,
    pub quota_updates: u32,
    #[serde(skip)]
    pub activity: live::ActivityMap,
    #[serde(skip)]
    pub existing_records_changed: bool,
}

struct Candidate<'a> {
    agent: &'a resources::Agent,
    path: PathBuf,
    artifact: Option<Artifact>,
}

fn discover<'a>(
    agents: &'a [resources::Agent],
    report: &mut RefreshUsage,
) -> UsageResult<BTreeMap<String, Vec<Candidate<'a>>>> {
    let mut files: BTreeMap<String, Vec<Candidate<'a>>> = BTreeMap::new();
    for agent in agents {
        let root = Path::new(&agent.root).join(adapter::directory(agent.client));
        if !root.try_exists()? {
            continue;
        }
        let mut dirs = vec![root];
        while let Some(dir) = dirs.pop() {
            if backup::check(&dir).is_err() {
                report.unsafe_entries += 1;
                continue;
            }
            let mut artifacts = Vec::new();
            for entry in fs::read_dir(dir)? {
                let path = entry?.path();
                if backup::check(&path).is_err() {
                    report.unsafe_entries += 1;
                    continue;
                }
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                if agent.client == resources::Client::DeepSeekHarness
                    && let Some(artifact) = Artifact::from_path(&path)
                {
                    artifacts.push((artifact, path));
                    continue;
                }
                match path.extension().and_then(|s| s.to_str()) {
                    Some("jsonl") => {}
                    Some("zst" | "zstd" | "sqlite" | "db" | "sqlite3") => {
                        report.unsupported_files += 1;
                        continue;
                    }
                    _ => continue,
                }
                let id = physical(&File::open(&path)?)?;
                files.entry(id).or_default().push(Candidate {
                    agent,
                    path,
                    artifact: None,
                });
            }
            // Each Harness session directory can retain earlier format generations.
            // Two encodings of the latest generation do not establish an owner.
            if let Some(version) = artifacts.iter().map(|(a, _)| a.version).max() {
                artifacts.retain(|(a, _)| a.version == version);
                if artifacts.len() != 1 {
                    report.ambiguous_files += artifacts.len() as u32;
                    continue;
                }
                if version > 4 {
                    report.unsupported_files += 1;
                    continue;
                }
                for (artifact, path) in artifacts {
                    let id = physical(&File::open(&path)?)?;
                    files.entry(id).or_default().push(Candidate {
                        agent,
                        path,
                        artifact: Some(artifact),
                    });
                }
            }
        }
    }
    Ok(files)
}

fn owner<'a>(
    db: &Connection,
    physical_id: &str,
    entries: &'a [Candidate<'a>],
) -> UsageResult<Option<&'a Candidate<'a>>> {
    if entries
        .iter()
        .any(|entry| entry.agent.client != entries[0].agent.client)
    {
        return Ok(None);
    }
    let previous: Option<String> = db
        .query_row(
            "SELECT source_key FROM usage_cursors WHERE file_id=?",
            [physical_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(entries
        .iter()
        .filter(|entry| previous.as_ref().is_none_or(|id| entry.agent.id == *id))
        .min_by(|a, b| (&a.agent.id, &a.path).cmp(&(&b.agent.id, &b.path))))
}

// A modification to an already owned, single-link JSONL stream can skip
// discovery of unrelated history. New identities, overlapping roots, links,
// and Harness generation selection still require the full ownership check.
fn known_files<'a>(
    db: &Connection,
    agents: &'a [resources::Agent],
    paths: &BTreeSet<PathBuf>,
) -> UsageResult<Option<BTreeMap<String, Vec<Candidate<'a>>>>> {
    let mut files = BTreeMap::new();
    for path in paths {
        if path.extension().and_then(|s| s.to_str()) != Some("jsonl")
            || backup::check(path).is_err()
            || !path.is_file()
        {
            return Ok(None);
        }
        let mut matching = Vec::new();
        for agent in agents {
            let root = Path::new(&agent.root).join(adapter::directory(agent.client));
            for parent in path.ancestors().skip(1) {
                if resources::same_entry(parent, &root)? {
                    matching.push(agent);
                    break;
                }
            }
        }
        let [agent] = matching.as_slice() else {
            return Ok(None);
        };
        if agent.client == resources::Client::DeepSeekHarness {
            return Ok(None);
        }
        let Ok(file) = File::open(path) else {
            return Ok(None);
        };
        if !matches!(single_link(&file), Ok(true)) {
            return Ok(None);
        }
        let Ok(id) = physical(&file) else {
            return Ok(None);
        };
        let previous: Option<String> = db
            .query_row(
                "SELECT source_key FROM usage_cursors WHERE file_id=?",
                [&id],
                |r| r.get(0),
            )
            .optional()?;
        if previous.as_deref() != Some(agent.id.as_str()) {
            return Ok(None);
        }
        files.entry(id).or_insert_with(Vec::new).push(Candidate {
            agent,
            path: path.clone(),
            artifact: None,
        });
    }
    Ok(Some(files))
}

#[cfg(unix)]
fn single_link(file: &File) -> UsageResult<bool> {
    use std::os::unix::fs::MetadataExt;
    Ok(file.metadata()?.nlink() == 1)
}

#[cfg(windows)]
fn single_link(file: &File) -> UsageResult<bool> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // The borrowed handle and writable output structure remain valid.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(info.nNumberOfLinks == 1)
}

/// Usage-only sources share the same refresh, without registering resource privileges.
pub(crate) fn refresh_home(
    db: &mut Connection,
    home: &Path,
    full: bool,
    dirty: Option<&BTreeSet<PathBuf>>,
) -> UsageResult<RefreshUsage> {
    let dirs = crate::agents::antigravity::roots(home);
    let ledger = crate::agents::zcode::ledger(home);
    let buddies = crate::agents::workbuddy::roots(home);
    let mut report = match dirty {
        None => refresh(db, full)?,
        Some(paths) => {
            let logs = paths
                .iter()
                .filter(|p| {
                    **p != ledger
                        && !dirs.iter().any(|d| p.starts_with(d))
                        && !buddies.iter().any(|(_, root)| p.starts_with(root))
                })
                .cloned()
                .collect();
            refresh_paths(db, full, Some(&logs))?
        }
    };
    antigravity::collect(db, dirs, full, dirty, &mut report)?;
    if dirty.is_none_or(|paths| paths.contains(&ledger)) {
        zcode::collect(db, &ledger, full, &mut report)?;
    }
    for (id, root) in buddies {
        workbuddy::collect(db, id, &root, full, dirty, &mut report)?;
    }
    Ok(report)
}

pub fn refresh(db: &mut Connection, full: bool) -> UsageResult<RefreshUsage> {
    refresh_paths(db, full, None)
}

pub(crate) fn refresh_paths(
    db: &mut Connection,
    full: bool,
    paths: Option<&BTreeSet<PathBuf>>,
) -> UsageResult<RefreshUsage> {
    let agents = resources::agents(db).map_err(|_| UsageError::Database)?;
    let mut report = RefreshUsage::default();
    let known = if !full {
        match paths {
            Some(paths) => known_files(db, &agents, paths)?,
            None => None,
        }
    } else {
        None
    };
    let incremental = known.is_some();
    let files = match known {
        Some(files) => files,
        None => discover(&agents, &mut report)?,
    };
    for (physical_id, entries) in files {
        let Some(candidate) = owner(db, &physical_id, &entries)? else {
            report.ambiguous_files += 1;
            continue;
        };
        backup::check(&candidate.path)?;
        let mut file = File::open(&candidate.path)?;
        if physical(&file)? != physical_id
            || (incremental && !matches!(single_link(&file), Ok(true)))
        {
            return Err(UsageError::StaleCursor);
        }
        let agent = candidate.agent;
        let source = Source {
            source_key: &agent.id,
            instance_id: &agent.id,
        };
        if let Some(artifact) = candidate.artifact {
            // Use the physical cursor to skip unchanged files. On change, decode
            // the complete stream: a compressed offset is not a JSON line offset.
            let result = scan_file(db, source, &mut file, full, false, |file, _, size| {
                file.rewind()?;
                let records = artifact.read(file.take(size))?;
                Ok(ReadBatch {
                    turns: Vec::new(),
                    end: size,
                    records,
                    quota: None,
                })
            });
            match result {
                Ok(batch) => {
                    report.scanned_files += 1;
                    report.inserted += batch.inserted as u32;
                    report.existing_records_changed |= batch.existing_records_changed;
                }
                Err(UsageError::ReadFailed | UsageError::InvalidRecord) => {
                    report.unreadable_sessions += 1
                }
                Err(error) => return Err(error),
            }
            continue;
        }
        let mut header = [0; 16];
        let n = file.read(&mut header)?;
        if header[..n].contains(&0)
            || header[..n].starts_with(&[0x28, 0xb5, 0x2f, 0xfd])
            || header[..n]
                .iter()
                .find(|b| !b.is_ascii_whitespace())
                .is_some_and(|b| *b != b'{')
        {
            report.unsupported_files += 1;
            continue;
        }
        file.rewind()?;
        // Replay only the timing metadata before the old cursor. Historical
        // token deltas, baselines and exclusions must not be replayed on upgrade.
        let backfill = agent.client == resources::Client::Codex
            && db.query_row(
                "SELECT EXISTS(SELECT 1 FROM usage_cursors WHERE file_id=? AND turns_indexed=0)",
                [&physical_id],
                |r| r.get::<_, bool>(0),
            )?;
        let result = scan_mode(db, source, &mut file, full, backfill, |file, pos| {
            let mut rollout = if agent.client == resources::Client::Codex {
                adapter::Rollout::load(file, pos)?
            } else {
                adapter::Rollout::default()
            };
            let skipped = &mut report.skipped_lines;
            let activity = &mut report.activity;
            Ok(move |offset, line: &[u8]| {
                let mut parsed = adapter::parse(
                    agent.client,
                    line,
                    &format!("local:{physical_id}:{offset}"),
                    &mut rollout,
                );
                if let Some((session, event)) = parsed.activity.take() {
                    let key = (agent.id.clone(), session);
                    if activity.get(&key).is_none_or(|prior| prior.at <= event.at) {
                        activity.insert(key, event);
                    }
                } else if parsed.record.is_none() && parsed.quota.is_none() && parsed.turn.is_none()
                {
                    *skipped += 1;
                }
                Ok(parsed)
            })
        })?;
        report.scanned_files += 1;
        report.inserted += result.inserted as u32;
        report.existing_records_changed |= result.existing_records_changed;
        report.quota_updates += u32::from(result.quota_changed);
    }
    Ok(report)
}

#[cfg(test)]
mod tests;
