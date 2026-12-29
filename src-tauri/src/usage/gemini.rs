//! Gemini CLI appends the complete message again when counters arrive.
//! Its per-message counters are not cumulative snapshots.
use super::{
    collect::RefreshUsage,
    ingest::*,
    manual::{directories, next_line},
    *,
};
use crate::{
    agents::usage::{time, valid_id},
    backup,
};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufReader, Read, Seek},
    path::Path,
};

pub const SOURCE: &str = "gemini-cli";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    session_id: String,
    directories: Option<Vec<String>>,
}
#[derive(Deserialize)]
struct Message {
    #[serde(rename = "type")]
    kind: Option<String>,
    id: Option<String>,
    timestamp: Option<serde_json::Value>,
    model: Option<String>,
    tokens: Option<Counts>,
}
#[derive(Deserialize)]
struct Counts {
    input: i64,
    cached: i64,
    output: i64,
    thoughts: i64,
    tool: i64,
    total: i64,
}
impl Counts {
    fn tokens(self) -> UsageResult<Tokens> {
        let total = [self.input, self.output, self.thoughts, self.tool]
            .into_iter()
            .try_fold(0i64, |sum, n| if n < 0 { None } else { sum.checked_add(n) });
        if total != Some(self.total) || !(0..=self.input).contains(&self.cached) {
            return Err(UsageError::InvalidRecord);
        }
        Ok(Tokens {
            input_uncached: Some(self.input - self.cached + self.tool),
            cache_read: Some(self.cached),
            cache_write: None,
            output_total: Some(self.output + self.thoughts),
            reasoning: Some(self.thoughts),
        })
    }
}

fn parse(reader: impl Read) -> UsageResult<Vec<SourceRecord>> {
    let mut input = BufReader::new(reader);
    let mut line = Vec::new();
    next_line(&mut input, &mut line)?;
    let header: Session = serde_json::from_slice(&line).map_err(|_| UsageError::InvalidRecord)?;
    let session = valid_id(&header.session_id).ok_or(UsageError::InvalidRecord)?;
    let project = header
        .directories
        .filter(|roots| roots.len() == 1)
        .map(|mut roots| std::sync::Arc::<str>::from(roots.remove(0)));
    let mut messages = BTreeMap::new();
    while next_line(&mut input, &mut line)? {
        let msg: Message = serde_json::from_slice(&line).map_err(|_| UsageError::InvalidRecord)?;
        if msg.kind.as_deref() != Some("gemini") {
            continue;
        }
        let Some(counts) = msg.tokens else { continue };
        let id = msg
            .id
            .as_deref()
            .and_then(valid_id)
            .ok_or(UsageError::InvalidRecord)?;
        let occurred_at_ms = msg
            .timestamp
            .as_ref()
            .and_then(time)
            .ok_or(UsageError::InvalidRecord)?;
        let tokens = counts.tokens()?;
        // A rewrite with the same id is the same model response. Rewinding a
        // conversation does not refund calls that already consumed tokens.
        messages.insert(
            id.to_owned(),
            SourceRecord {
                record_key: serde_json::json!([session, id]).to_string(),
                session_id: session.into(),
                legacy_key: None,
                occurred_at_ms,
                project_id: project.clone(),
                model: msg.model.filter(|m| valid_id(m).is_some()),
                account_id: None,
                semantics: TokenSemantics::GeminiInclusivePrompt,
                delta: Some(tokens),
                snapshot: None,
                request_duration_ms: None,
                ttft_ms: None,
                generation_ms: None,
            },
        );
    }
    Ok(messages.into_values().collect())
}

fn scan_dir(db: &mut Connection, path: &Path, report: &mut RefreshUsage) -> UsageResult<()> {
    backup::check(path)?;
    for entry in fs::read_dir(path)? {
        let path = entry?.path();
        match path.extension().and_then(|s| s.to_str()) {
            Some("jsonl") => {}
            Some("json") => {
                report.unsupported_files += 1;
                continue;
            }
            _ => continue,
        }
        if backup::check(&path).is_err() {
            report.unsafe_entries += 1;
            continue;
        }
        if !path.metadata()?.is_file() {
            continue;
        }
        let mut file = File::open(path)?;
        let result = scan_file(
            db,
            Source {
                source_key: SOURCE,
                instance_id: SOURCE,
            },
            &mut file,
            false,
            false,
            |file, _, size| {
                file.rewind()?;
                Ok(ReadBatch {
                    turns: Vec::new(),
                    end: size,
                    records: parse(file.take(size))?,
                    quota: None,
                })
            },
        );
        match result {
            Ok(batch) => {
                report.scanned_files += 1;
                report.inserted += batch.inserted as u32
            }
            Err(UsageError::InvalidRecord | UsageError::ReadFailed) => {
                report.unreadable_sessions += 1
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub fn import(db: &mut Connection, root: &Path) -> UsageResult<RefreshUsage> {
    let mut report = RefreshUsage::default();
    let base = root.join("tmp");
    if !base.try_exists()? {
        return Err(UsageError::NoSessions);
    }
    for project in directories(&base, &mut report)? {
        let chats = project.join("chats");
        if !chats.try_exists()? {
            continue;
        }
        scan_dir(db, &chats, &mut report)?;
        for subagent in directories(&chats, &mut report)? {
            scan_dir(db, &subagent, &mut report)?;
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn gemini_full_messages_are_idempotent_and_split_correctly() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mut db = crate::storage::open(&root.join("index.db")).unwrap();
        let dir = root.join("tmp/demo/chats");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session-1.jsonl");
        let meta = json!({"sessionId":"g1","directories":["private-root"]});
        let mut msg = json!({"id":"m1","model":"gemini","type":"gemini","content":"PRIVATE_RESPONSE","timestamp":"2026-12-20T01:23:45.000Z"});
        let first = msg.to_string();
        msg["tokens"] =
            json!({"input":100,"cached":30,"output":50,"tool":10,"thoughts":15,"total":175});
        fs::write(&path, format!("{meta}\n{first}\n{msg}\n{msg}\n")).unwrap();
        assert_eq!(import(&mut db, root).unwrap().inserted, 1);
        let id = serde_json::json!([SOURCE, "g1"]).to_string();
        let t = session(&db, id).unwrap().unwrap();
        assert_eq!(
            (
                t.input_uncached,
                t.cache_hits,
                t.cache_input,
                t.output_total,
                t.reasoning
            ),
            (Some(80), Some(30), Some(110), Some(65), Some(15))
        );
        msg["tokens"]["total"] = json!(200);
        fs::write(&path, format!("{meta}\n{msg}\n")).unwrap();
        assert_eq!(import(&mut db, root).unwrap().unreadable_sessions, 1);
        drop(db);
        let raw = fs::read(root.join("index.db")).unwrap();
        assert!(!raw.windows(16).any(|s| s == b"PRIVATE_RESPONSE"));
    }
}
