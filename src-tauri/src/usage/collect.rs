use super::{ingest::*, *};
use crate::{
    agents::{harness::session::Artifact, usage as adapter},
    backup, resources,
};
use std::{
    collections::BTreeMap,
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

pub fn refresh(db: &mut Connection, full: bool) -> UsageResult<RefreshUsage> {
    let agents = resources::agents(db).map_err(|_| UsageError::Database)?;
    let mut report = RefreshUsage::default();
    for (physical_id, entries) in discover(&agents, &mut report)? {
        let Some(candidate) = owner(db, &physical_id, &entries)? else {
            report.ambiguous_files += 1;
            continue;
        };
        backup::check(&candidate.path)?;
        let mut file = File::open(&candidate.path)?;
        if physical(&file)? != physical_id {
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
        report.quota_updates += u32::from(result.quota_changed);
    }
    Ok(report)
}

#[cfg(test)]
mod tests;
