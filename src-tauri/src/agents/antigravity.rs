//! Antigravity App 2.43 / agy 1.6. Only decode metering metadata.
//! The model lives on the generation; the timestamp and origin live on the step.
use super::usage::valid_id;
use crate::{
    resources::digest,
    usage::{UsageError, UsageResult, ingest::*},
};
use prost::Message;
use rusqlite::{Connection, OptionalExtension};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
};
use uuid::Uuid;

pub const SOURCE: &str = "antigravity";

pub fn roots(home: &Path) -> [PathBuf; 2] {
    ["antigravity", "antigravity-cli"]
        .map(|name| home.join(".gemini").join(name).join("conversations"))
}

#[derive(Clone, Message)]
struct Generation {
    #[prost(message, optional, tag = "1")]
    chat: Option<Chat>,
    #[prost(uint64, repeated, tag = "2")]
    steps: Vec<u64>,
}

#[derive(Clone, Message)]
struct Chat {
    #[prost(message, optional, tag = "4")]
    usage: Option<Meter>,
    #[prost(message, repeated, tag = "17")]
    retries: Vec<Attempt>,
    #[prost(string, tag = "19")]
    model: String,
}

#[derive(Clone, Message)]
struct Step {
    #[prost(message, optional, tag = "8")]
    time: Option<Timestamp>,
    #[prost(message, optional, tag = "9")]
    usage: Option<Meter>,
    #[prost(message, optional, tag = "20")]
    reference: Option<Reference>,
    #[prost(message, repeated, tag = "28")]
    retries: Vec<Attempt>,
}

#[derive(Clone, Message)]
struct Reference {
    #[prost(string, tag = "4")]
    origin: String,
}

#[derive(Clone, Message)]
struct Timestamp {
    #[prost(int64, tag = "1")]
    seconds: i64,
    #[prost(uint32, tag = "2")]
    nanos: u32,
}

#[derive(Clone, Message)]
struct Attempt {
    #[prost(message, optional, tag = "2")]
    usage: Option<Meter>,
}

#[derive(Clone, Message)]
struct Meter {
    #[prost(uint32, optional, tag = "2")]
    input: Option<u32>,
    #[prost(uint32, optional, tag = "3")]
    output: Option<u32>,
    #[prost(uint32, tag = "4")]
    write: u32,
    #[prost(uint32, tag = "5")]
    read: u32,
    #[prost(uint32, optional, tag = "9")]
    thinking: Option<u32>,
    #[prost(bytes, tag = "11")]
    response: Vec<u8>,
}

#[derive(Clone, Message)]
struct Trajectory {
    #[prost(message, repeated, tag = "1")]
    workspaces: Vec<Workspace>,
}

#[derive(Clone, Message)]
struct Workspace {
    #[prost(string, tag = "1")]
    uri: String,
}

impl Meter {
    fn recorded(&self) -> bool {
        self.input.is_some()
            || self.output.is_some()
            || self.write != 0
            || self.read != 0
            || self.thinking.is_some()
    }

    fn tokens(&self) -> UsageResult<Tokens> {
        if self.response.is_empty()
            || self
                .thinking
                .is_some_and(|n| self.output.is_none_or(|total| n > total))
        {
            return Err(UsageError::InvalidRecord);
        }
        // Proto3 omits zero cache counters. Field 3 already includes field 9.
        Ok(Tokens {
            input_uncached: self.input.map(i64::from),
            output_total: self.output.map(i64::from),
            cache_read: Some(self.read.into()),
            cache_write: Some(self.write.into()),
            reasoning: self.thinking.map(i64::from),
        })
    }
}

fn workspace(db: &Connection) -> UsageResult<Option<Arc<str>>> {
    let bytes: Option<Vec<u8>> = db
        .query_row("SELECT data FROM trajectory_metadata_blob", [], |row| {
            row.get(0)
        })
        .optional()?;
    let Some(bytes) = bytes else { return Ok(None) };
    let trajectory = Trajectory::decode(bytes.as_slice()).map_err(|_| UsageError::InvalidRecord)?;
    let [workspace] = trajectory.workspaces.as_slice() else {
        return Ok(None);
    };
    Ok(tauri::Url::parse(&workspace.uri)
        .ok()
        .filter(|url| url.scheme() == "file" && url.host_str().is_none())
        .and_then(|url| url.to_file_path().ok())
        .and_then(|path| path.to_str().map(Arc::from)))
}

struct Call {
    primary: Meter,
    time: Option<Timestamp>,
    reference: Option<Reference>,
    retries: Vec<Attempt>,
    model: Option<String>,
}

fn calls(db: &Connection, skipped: &mut u32) -> UsageResult<BTreeMap<u64, Call>> {
    let mut calls = BTreeMap::new();
    let mut stmt = db
        .prepare("SELECT idx,metadata FROM steps WHERE metadata IS NOT NULL")
        .map_err(|_| UsageError::UnsupportedLayout)?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let bytes = row
            .get_ref(1)?
            .as_blob()
            .map_err(|_| UsageError::InvalidRecord)?;
        let step = Step::decode(bytes).map_err(|_| UsageError::InvalidRecord)?;
        if let Some(primary) = step.usage.filter(Meter::recorded) {
            calls.insert(
                row.get(0)?,
                Call {
                    primary,
                    time: step.time,
                    reference: step.reference,
                    retries: step.retries,
                    model: None,
                },
            );
        }
    }
    // A generation may reference multiple steps, but only one carries its
    // counters. Some CLI steps have no generation and keep an unknown model.
    let mut stmt = db
        .prepare("SELECT data FROM gen_metadata")
        .map_err(|_| UsageError::UnsupportedLayout)?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let bytes = row
            .get_ref(0)?
            .as_blob()
            .map_err(|_| UsageError::InvalidRecord)?;
        let generation = Generation::decode(bytes).map_err(|_| UsageError::InvalidRecord)?;
        let chat = generation.chat.ok_or(UsageError::UnsupportedLayout)?;
        let Some(primary) = chat.usage.filter(Meter::recorded) else {
            continue;
        };
        let mut indices = generation
            .steps
            .into_iter()
            .filter(|i| calls.contains_key(i));
        let Some(index) = indices.next() else {
            *skipped += 1;
            continue;
        };
        if indices.next().is_some() {
            return Err(UsageError::UnsupportedLayout);
        }
        let call = calls.get_mut(&index).unwrap();
        if call.primary.tokens()? != primary.tokens()? {
            return Err(UsageError::InvalidRecord);
        }
        call.model = valid_id(&chat.model).map(str::to_owned);
        call.retries.extend(chat.retries.into_iter().filter(|a| {
            a.usage
                .as_ref()
                .is_some_and(|retry| retry.response != primary.response)
        }));
    }
    Ok(calls)
}

pub fn read(
    db: &Connection,
    session: Uuid,
    semantics: TokenSemantics,
    skipped: &mut u32,
) -> UsageResult<Vec<SourceRecord>> {
    let tables: u32 = db.query_row(
        "SELECT count(*) FROM pragma_table_list WHERE schema='main' AND type='table'
         AND name IN ('gen_metadata','steps','trajectory_metadata_blob')",
        [],
        |r| r.get(0),
    )?;
    if tables != 3 {
        return Err(UsageError::UnsupportedLayout);
    }
    let project = workspace(db)?;
    let mut records = Vec::new();
    let mut seen = HashMap::new();
    for step in calls(db, skipped)?.into_values() {
        let origin = step
            .reference
            .and_then(|r| Uuid::try_parse(&r.origin).ok())
            .ok_or(UsageError::InvalidRecord)?;
        // A fork copies its parent's history. Only the origin owns its usage.
        if origin != session {
            continue;
        }
        let time = step.time.ok_or(UsageError::InvalidRecord)?;
        if !(1..=253_402_300_799).contains(&time.seconds) || time.nanos >= 1_000_000_000 {
            return Err(UsageError::InvalidRecord);
        }
        let at = time.seconds * 1000 + i64::from(time.nanos / 1_000_000);
        // The same primary response can occur in both retry lists. Distinct
        // attempts keep their own response IDs, even with identical counts.
        for meter in std::iter::once(step.primary).chain(
            step.retries
                .into_iter()
                .filter_map(|a| a.usage)
                .filter(Meter::recorded),
        ) {
            let tokens = meter.tokens()?;
            let key = digest(&meter.response);
            if let Some(previous) = seen.insert(key.clone(), tokens) {
                if previous != tokens {
                    return Err(UsageError::InvalidRecord);
                }
                continue;
            }
            records.push(SourceRecord {
                record_key: key,
                legacy_key: None,
                session_id: session.to_string(),
                occurred_at_ms: at,
                model: step.model.clone(),
                project_id: project.clone(),
                account_id: None,
                semantics,
                delta: Some(tokens),
                snapshot: None,
                request_duration_ms: None,
                ttft_ms: None,
                generation_ms: None,
            });
        }
    }
    Ok(records)
}
