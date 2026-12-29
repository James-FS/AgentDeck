//! Explicit, local-only import for the Kimi Code wire format. No registration,
//! watcher, credentials, transcript, or changes to the selected directory.
use super::{
    collect::RefreshUsage,
    ingest::*,
    manual::{directories, next_line},
    *,
};
use crate::{agents::usage::valid_id, backup};
use serde::de::IgnoredAny;
use std::{
    fs::File,
    io::{BufReader, Read, Seek},
    path::Path,
    sync::Arc,
};

pub const SOURCE: &str = "kimi-code";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    cwd: Option<String>,
    forked_from: Option<IgnoredAny>,
}
#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Call {
    time: i64,
    agent_id: Option<String>,
    model: String,
    usage: Counts,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Counts {
    input_other: i64,
    input_cache_creation: i64,
    input_cache_read: Option<i64>,
    cache_reported: Option<bool>,
    output: i64,
}

fn key(dir: &Path) -> UsageResult<&str> {
    dir.file_name()
        .and_then(|v| v.to_str())
        .and_then(valid_id)
        .ok_or(UsageError::InvalidRecord)
}

// usage.record is the settlement. step.end can mirror it on either side.
// The agent's wire file is append-only. The settlement ordinal is stable
// across a copied file and does not collapse equal usage in distinct steps.
fn read_wire(
    stream: impl Read,
    session: &str,
    agent: &str,
    state: &State,
) -> UsageResult<Vec<SourceRecord>> {
    let mut rows = Vec::new();
    let mut pending_seed = state.forked_from.is_some();
    let mut lines = BufReader::new(stream);
    let mut line = Vec::new();
    let mut ordinal = 0u64;
    let project: Option<Arc<str>> = state.cwd.as_deref().map(Into::into);
    while next_line(&mut lines, &mut line)? {
        let event: Envelope =
            serde_json::from_slice(&line).map_err(|_| UsageError::InvalidRecord)?;
        if event.kind == "forked" {
            rows.clear();
            pending_seed = false;
            ordinal = 0;
            continue;
        }
        if event.kind != "usage.record" || pending_seed {
            continue;
        }
        let call: Call = serde_json::from_slice(&line).map_err(|_| UsageError::InvalidRecord)?;
        if !(1..=253_402_300_799_999).contains(&call.time)
            || call.agent_id.as_deref().is_some_and(|id| id != agent)
            || valid_id(&call.model).is_none()
        {
            return Err(UsageError::InvalidRecord);
        }
        let u = call.usage;
        if u.cache_reported == Some(false) && u.input_cache_read.is_some_and(|n| n != 0) {
            return Err(UsageError::InvalidRecord);
        }
        ordinal += 1;
        rows.push(SourceRecord {
            record_key: serde_json::json!([session, agent, ordinal]).to_string(),
            legacy_key: None,
            session_id: session.to_owned(),
            occurred_at_ms: call.time,
            model: Some(call.model),
            project_id: project.clone(),
            account_id: None,
            semantics: TokenSemantics::KimiSplit,
            delta: Some(Tokens {
                input_uncached: Some(u.input_other),
                cache_read: u
                    .input_cache_read
                    .filter(|_| u.cache_reported != Some(false)),
                cache_write: Some(u.input_cache_creation),
                output_total: Some(u.output),
                reasoning: None,
            }),
            snapshot: None,
            request_duration_ms: None,
            ttft_ms: None,
            generation_ms: None,
        });
    }
    if pending_seed {
        return Err(UsageError::InvalidRecord);
    }
    Ok(rows)
}

fn import_wire(
    db: &mut Connection,
    session: &Path,
    agent: &Path,
    state: &State,
) -> UsageResult<ScanResult> {
    let path = agent.join("wire.jsonl");
    backup::check(&path)?;
    if !path.metadata()?.is_file() {
        return Err(UsageError::InvalidRecord);
    }
    let mut file = File::open(path)?;
    let source = Source {
        source_key: SOURCE,
        instance_id: SOURCE,
    };
    scan_file(db, source, &mut file, false, false, |file, _, size| {
        // The final fork boundary is only known after reading the complete stream.
        file.rewind()?;
        let records = read_wire(file.take(size), key(session)?, key(agent)?, state)?;
        Ok(ReadBatch {
            turns: Vec::new(),
            end: size,
            records,
            quota: None,
        })
    })
}

pub fn import(db: &mut Connection, root: &Path) -> UsageResult<RefreshUsage> {
    let base = root.join("sessions");
    if !base.try_exists()? {
        return Err(UsageError::NoSessions);
    }
    let mut report = RefreshUsage::default();
    for project in directories(&base, &mut report)? {
        for session in directories(&project, &mut report)? {
            let metadata = session.join("state.json");
            let agents = session.join("agents");
            if !metadata.try_exists()? || !agents.try_exists()? {
                continue;
            }
            backup::check(&metadata)?;
            let state: State = serde_json::from_reader(BufReader::new(File::open(metadata)?))
                .map_err(|_| UsageError::InvalidRecord)?;
            for agent in directories(&agents, &mut report)? {
                if !agent.join("wire.jsonl").try_exists()? {
                    continue;
                }
                match import_wire(db, &session, &agent, &state) {
                    Ok(result) => {
                        report.scanned_files += 1;
                        report.inserted += result.inserted as u32;
                    }
                    Err(UsageError::InvalidRecord | UsageError::ReadFailed) => {
                        report.unreadable_sessions += 1
                    }
                    Err(error) => return Err(error),
                }
            }
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{fs, path::PathBuf};

    fn source(root: &Path, session: &str, agent: &str, wire: &str, fork: bool) -> PathBuf {
        let dir = root.join("sessions/wd_demo").join(session);
        let path = dir.join("agents").join(agent).join("wire.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut state = json!({"cwd":"demo","customTitle":"PRIVATE_TITLE"});
        if fork {
            state["forkedFrom"] = json!({"id":"parent"});
        }
        fs::write(dir.join("state.json"), state.to_string()).unwrap();
        fs::write(&path, wire).unwrap();
        path
    }
    fn call(time: u64, model: &str) -> String {
        format!(
            "{}\n",
            json!({"type":"usage.record","model":model,"time":time,"usage":{"inputOther":30,"inputCacheRead":60,"inputCacheCreation":10,"output":25}})
        )
    }
    #[test]
    fn imports_settlements_only_and_ignores_fork_prefixes() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let index = root.join("index.db");
        let mut db = crate::storage::open(&index).unwrap();
        let wire = format!(
            "{}\n{}{}\n",
            json!({"type":"step.end","usage":{"inputOther":30,"output":25}}),
            call(10, "kimi/k3"),
            json!({"type":"turn.prompt","content":"PRIVATE_BODY"})
        );
        let main = source(root, "parent", "main", &wire, false);
        source(root, "parent", "agent-1", &call(10, "kimi/k3"), false);
        let fork = format!(
            "{wire}{}\n{}",
            json!({"type":"forked"}),
            call(15, "kimi/k2")
        );
        source(root, "child", "main", &fork, true);
        source(root, "partial", "main", &wire, true);
        let result = import(&mut db, root).unwrap();
        assert_eq!(
            (
                result.scanned_files,
                result.inserted,
                result.unreadable_sessions
            ),
            (3, 3, 1)
        );
        assert_eq!(import(&mut db, root).unwrap().inserted, 0);
        assert_eq!(fs::read_to_string(&main).unwrap(), wire);
        let row = session(&db, json!([SOURCE, "parent"]).to_string())
            .unwrap()
            .unwrap();
        assert_eq!(
            (
                row.requests,
                row.cache_hits,
                row.cache_input,
                row.output_total
            ),
            (2, Some(120), Some(200), Some(50))
        );
        assert_eq!(row.unavailable, 2);
        assert_eq!(row.models, ["kimi/k3"]);
        assert_eq!(row.instance_id.as_deref(), Some(SOURCE));
        fs::write(&main, format!("{wire}{}", call(20, "kimi/k3"))).unwrap();
        assert_eq!(import(&mut db, root).unwrap().inserted, 1);
        assert_eq!(
            clear(
                &mut db,
                ClearScope {
                    start_ms: 10,
                    end_ms: 11,
                    session_id: None,
                    source_key: Some(SOURCE.into())
                }
            )
            .unwrap(),
            2
        );
        fs::write(
            &main,
            format!("{wire}{}{}", call(20, "kimi/k3"), call(30, "kimi/k3")),
        )
        .unwrap();
        assert_eq!(import(&mut db, root).unwrap().inserted, 1);
        drop(db);
        let contents = fs::read(index).unwrap();
        for text in ["PRIVATE_TITLE", "PRIVATE_BODY"] {
            assert!(!contents.windows(text.len()).any(|v| v == text.as_bytes()));
        }
    }
    #[test]
    fn rejects_incomplete_wires_and_never_invents_a_cache_hit() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let mut db = crate::storage::open(&root.join("test.db")).unwrap();
        assert!(matches!(import(&mut db, root), Err(UsageError::NoSessions)));
        let wire = format!(
            "{}\n",
            json!({"type":"usage.record","time":1,"model":"test","agentId":"main","usage":{"inputOther":30,"output":4,"inputCacheCreation":0,"inputCacheRead":0,"cacheReported":false}})
        );
        let path = source(root, "s", "main", &format!("{wire}{{"), false);
        assert_eq!(import(&mut db, root).unwrap().unreadable_sessions, 1);
        fs::write(&path, wire).unwrap();
        assert_eq!(import(&mut db, root).unwrap().inserted, 1);
        let row = session(&db, json!([SOURCE, "s"]).to_string())
            .unwrap()
            .unwrap();
        assert_eq!(
            (row.cache_read, row.cache_samples, row.cache_input),
            (None, 0, None)
        );
    }

    #[cfg(windows)]
    #[test]
    fn ignores_redirected_sessions() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let mut db = crate::storage::open(&root.join("test.db")).unwrap();
        source(root, "s", "main", &call(1, "kimi"), false);
        let link = root.join("sessions/junction");
        junction::create(root.join("sessions/wd_demo"), &link).unwrap();
        let result = import(&mut db, root).unwrap();
        assert_eq!((result.unsafe_entries, result.inserted), (1, 1));
        junction::delete(link).unwrap();
    }
}
