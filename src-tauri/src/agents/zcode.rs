//! ZCode 4.2.1 local metering ledger. No message, tool, raw usage or credential columns.
use super::usage::valid_id;
use crate::{
    resources::digest,
    usage::{UsageError, UsageResult, ingest::*},
};
use rusqlite::{Connection, OptionalExtension, Row};
use std::path::{Path, PathBuf};

pub const SOURCE: &str = "zcode";

pub fn ledger(home: &Path) -> PathBuf {
    home.join(".zcode/cli/db/db.sqlite")
}

#[derive(Default, PartialEq)]
pub struct Position {
    pub row: u64,
    pub identity: Vec<u8>,
}

pub struct Batch {
    pub end: Position,
    pub restart: bool,
    pub records: Vec<SourceRecord>,
    pub skipped: u32,
}

fn completed(row: &Row<'_>, key: String) -> UsageResult<SourceRecord> {
    let session: String = row.get(3)?;
    let model: String = row.get(4)?;
    let at: i64 = row.get(5)?;
    let input: i64 = row.get(6)?;
    let output: i64 = row.get(7)?;
    let read: i64 = row.get(8)?;
    let write: i64 = row.get(9)?;
    let reasoning: i64 = row.get(10)?;
    let total: i64 = row.get(11)?;
    if valid_id(&session).is_none()
        || !(1..=253_402_300_799_999).contains(&at)
        || [input, output, read, write, reasoning, total]
            .iter()
            .any(|v| *v < 0)
        || read > input
        || write > input - read
        || reasoning > output
        || input.checked_add(output) != Some(total)
    {
        return Err(UsageError::InvalidRecord);
    }
    let duration = row.get::<_, Option<i64>>(12)?.filter(|n| *n > 0);
    let ttft = row
        .get::<_, Option<i64>>(13)?
        .filter(|n| *n >= 0 && duration.is_none_or(|d| *n <= d));
    let project: Option<String> = row.get(14)?;
    Ok(SourceRecord {
        record_key: key,
        legacy_key: None,
        session_id: session,
        model: valid_id(&model).map(str::to_owned),
        project_id: project.map(Into::into),
        account_id: None,
        occurred_at_ms: at,
        semantics: TokenSemantics::ZCodeInclusiveInput,
        delta: Some(Tokens {
            input_uncached: Some(input - read - write),
            output_total: Some(output),
            cache_read: Some(read),
            cache_write: Some(write),
            reasoning: Some(reasoning),
        }),
        snapshot: None,
        request_duration_ms: duration,
        ttft_ms: ttft,
        // Whole-request duration only supports the existing estimated rate.
        generation_ms: None,
    })
}

pub fn read(db: &Connection, previous: &Position, full: bool) -> UsageResult<Batch> {
    let tables: u32 = db.query_row(
        "SELECT count(*) FROM pragma_table_list WHERE schema='main' AND type='table'
        AND name IN ('model_usage','session')",
        [],
        |r| r.get(0),
    )?;
    if tables != 2 {
        return Err(UsageError::UnsupportedLayout);
    }
    let mut stmt = db.prepare(
        "SELECT m.rowid,m.id,m.status,m.session_id,m.model_id,m.started_at,
         m.input_tokens,m.output_tokens,m.cache_read_input_tokens,m.cache_creation_input_tokens,
         m.reasoning_tokens,m.computed_total_tokens,m.duration_ms,m.time_to_first_token_ms,s.directory
         FROM model_usage m LEFT JOIN session s ON s.id=m.session_id
         WHERE m.rowid>?1 ORDER BY m.rowid"
    ).map_err(|_| UsageError::UnsupportedLayout)?;
    let restart = full
        || (previous.row != 0
            && db
                .query_row(
                    "SELECT id FROM model_usage WHERE rowid=?",
                    [previous.row],
                    |r| r.get::<_, String>(0),
                )
                .optional()?
                .is_none_or(|id| digest(id.as_bytes()).as_bytes() != previous.identity));
    let mut end = if restart {
        Position::default()
    } else {
        Position {
            row: previous.row,
            identity: previous.identity.clone(),
        }
    };
    let mut rows = stmt.query([end.row])?;
    let mut records = Vec::new();
    let mut skipped = 0;
    let mut pending = false;
    while let Some(row) = rows.next()? {
        let id: String = row.get(1)?;
        if id.is_empty() {
            return Err(UsageError::InvalidRecord);
        }
        let key = digest(id.as_bytes());
        let status: String = row.get(2)?;
        match status.as_str() {
            "completed" => match completed(row, key.clone()) {
                Ok(record) => records.push(record),
                Err(UsageError::InvalidRecord) => skipped += 1,
                Err(error) => return Err(error),
            },
            "error" | "cancelled" => {}
            _ => pending = true,
        }
        // In-flight requests can settle out of order. Keep their suffix in
        // the next scan; later completed attempts are already idempotent.
        if !pending {
            end = Position {
                row: row.get(0)?,
                identity: key.into_bytes(),
            };
        }
    }
    Ok(Batch {
        end,
        restart,
        records,
        skipped,
    })
}
