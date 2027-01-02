//! Parser boundary. source_key is stable across rotations; file_id identifies the physical stream.
//! Parsers provide stable request/attempt keys, registered project roots and proven account IDs only.
pub mod collect;
mod gemini;
mod kimi;
pub mod live;
pub mod manual;
mod opencode;
mod query;
pub(crate) mod turns;
pub use query::*;
#[cfg(test)]
mod query_tests;
#[cfg(test)]
mod tests;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use specta::Type;
#[derive(Debug, Serialize, Type)]
pub enum UsageError {
    Database,
    InvalidRange,
    InvalidRecord,
    NoSessions,
    ActiveDatabase,
    UnsupportedLayout,
    StaleCursor,
    ReadFailed,
}
impl From<rusqlite::Error> for UsageError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}
impl From<std::io::Error> for UsageError {
    fn from(_: std::io::Error) -> Self {
        Self::ReadFailed
    }
}
pub type UsageResult<T> = Result<T, UsageError>;
pub mod ingest {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::{
        fs::File,
        io::{BufRead, BufReader, Read, Seek, SeekFrom},
    };
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum TokenSemantics {
        ClaudeUncachedSplit,
        DeepSeekInclusivePrompt,
        HarnessSplit,
        KimiSplit,
        GeminiInclusivePrompt,
        OpenCodeSplit,
        AntigravityDesktopSplit,
        AntigravityCliSplit,
        ZCodeInclusiveInput,
        WorkBuddyInclusiveInput,
        CodexDeltaOrSnapshot,
        CodexThread,
    }
    #[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
    pub struct Tokens {
        pub input_uncached: Option<i64>,
        pub output_total: Option<i64>,
        pub cache_read: Option<i64>,
        pub cache_write: Option<i64>,
        pub reasoning: Option<i64>,
    }
    #[derive(Serialize, Deserialize)]
    struct CounterBaseline {
        #[serde(flatten)]
        tokens: Tokens,
        #[serde(default)]
        codex_response: bool,
    }
    impl Tokens {
        fn fields(self) -> [Option<i64>; 5] {
            [
                self.input_uncached,
                self.output_total,
                self.cache_read,
                self.cache_write,
                self.reasoning,
            ]
        }
        // Codex has always included cache creation in total input. Older
        // snapshots lack the split, so only their combined value is comparable.
        pub(crate) fn codex_unsplit(mut self) -> Self {
            if let Some(write) = self.cache_write.take() {
                self.input_uncached = self.input_uncached.map(|input| input + write);
            }
            self
        }
        fn diff(self, base: Self) -> (Self, bool) {
            let mut reset = false;
            let mut diff = |a: Option<i64>, b| {
                a.zip(b).map(|(x, y): (i64, i64)| {
                    reset |= x < y;
                    x - y
                })
            };
            let t = Self {
                input_uncached: diff(self.input_uncached, base.input_uncached),
                output_total: diff(self.output_total, base.output_total),
                cache_read: diff(self.cache_read, base.cache_read),
                cache_write: diff(self.cache_write, base.cache_write),
                reasoning: diff(self.reasoning, base.reasoning),
            };
            (if reset { self } else { t }, reset)
        }
    }
    pub struct SourceRecord {
        pub record_key: String,
        pub legacy_key: Option<String>,
        pub session_id: String,
        pub occurred_at_ms: i64,
        pub model: Option<String>,
        pub project_id: Option<std::sync::Arc<str>>,
        pub account_id: Option<String>,
        pub semantics: TokenSemantics,
        /// When both exist for a response, only delta is counted. Supply the snapshot to advance the baseline.
        pub delta: Option<Tokens>,
        pub snapshot: Option<Tokens>,
        pub request_duration_ms: Option<i64>,
        pub ttft_ms: Option<i64>,
        pub generation_ms: Option<i64>,
    }
    pub struct Source<'a> {
        pub source_key: &'a str,
        pub instance_id: &'a str,
    }
    pub struct CursorUpdate {
        pub file_id: String,
        pub byte_offset: u64,
        pub last_size: u64,
        pub last_mtime: i64,
        pub generation: i64,
        pub revision: i64,
        pub checkpoint: Vec<u8>,
        pub restart: bool,
    }
    #[cfg(windows)]
    pub(super) fn physical(file: &File) -> UsageResult<String> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::*;
        let mut info = FILE_ID_INFO::default();
        // The file stays open and info is a writable FILE_ID_INFO.
        if unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileIdInfo,
                (&raw mut info).cast(),
                size_of::<FILE_ID_INFO>() as u32,
            )
        } == 0
        {
            return Err(UsageError::ReadFailed);
        }
        Ok(format!(
            "{:x}:{:x?}",
            info.VolumeSerialNumber, info.FileId.Identifier
        ))
    }
    #[cfg(unix)]
    pub(super) fn physical(file: &File) -> UsageResult<String> {
        use std::os::unix::fs::MetadataExt;
        let m = file.metadata()?;
        Ok(format!("{}:{}", m.dev(), m.ino()))
    }
    fn checkpoint(f: &mut File, end: u64) -> UsageResult<Vec<u8>> {
        let n = end.min(4096);
        f.seek(SeekFrom::Start(end - n))?;
        let mut buf = vec![0; n as usize];
        f.read_exact(&mut buf)?;
        Ok(Sha256::digest(buf).to_vec())
    }
    #[derive(Default)]
    pub struct DecodedLine {
        pub record: Option<SourceRecord>,
        pub quota: Option<crate::quota::Snapshot>,
        pub turn: Option<super::turns::Event>,
        pub activity: Option<(String, live::Activity)>,
    }
    pub struct ScanResult {
        pub inserted: usize,
        pub quota_changed: bool,
        pub existing_records_changed: bool,
    }
    /// Only LF-terminated records are passed to the decoder. A decoder error aborts the batch.
    #[cfg(test)]
    pub fn scan(
        db: &mut Connection,
        source: Source,
        file: &mut File,
        mut decode: impl FnMut(u64, &[u8]) -> UsageResult<Option<SourceRecord>>,
    ) -> UsageResult<usize> {
        scan_mode(db, source, file, false, false, |_, _| {
            Ok(move |offset, line: &[u8]| {
                Ok(DecodedLine {
                    record: decode(offset, line)?,
                    ..Default::default()
                })
            })
        })
        .map(|result| result.inserted)
    }
    pub fn scan_mode<F>(
        db: &mut Connection,
        source: Source,
        file: &mut File,
        full: bool,
        backfill: bool,
        init: impl FnOnce(&mut File, u64) -> UsageResult<F>,
    ) -> UsageResult<ScanResult>
    where
        F: FnMut(u64, &[u8]) -> UsageResult<DecodedLine>,
    {
        scan_file(db, source, file, full, backfill, |file, mut pos, size| {
            let cursor = pos;
            if backfill {
                pos = 0;
            }
            let mut decode = init(file, pos)?;
            file.seek(SeekFrom::Start(pos))?;
            let mut lines = BufReader::new((&mut *file).take(size - pos));
            let mut records = Vec::new();
            let mut turns = Vec::new();
            let mut quota: Option<crate::quota::Snapshot> = None;
            let mut buf = Vec::new();
            loop {
                buf.clear();
                lines.read_until(b'\n', &mut buf)?;
                if buf.last() != Some(&b'\n') {
                    break;
                }
                let DecodedLine {
                    record,
                    quota: snapshot,
                    turn,
                    activity: _,
                } = decode(pos, &buf)?;
                turns.extend(turn);
                if pos < cursor {
                    pos += buf.len() as u64;
                    continue;
                }
                records.extend(record);
                if let Some(snapshot) = snapshot
                    && quota
                        .as_ref()
                        .is_none_or(|old| old.fetched_at_ms < snapshot.fetched_at_ms)
                {
                    quota = Some(snapshot);
                }
                pos += buf.len() as u64;
            }
            Ok(ReadBatch {
                end: pos,
                turns,
                records,
                quota,
            })
        })
    }

    pub(super) struct ReadBatch {
        pub end: u64,
        pub turns: Vec<super::turns::Event>,
        pub records: Vec<SourceRecord>,
        pub quota: Option<crate::quota::Snapshot>,
    }

    pub(super) fn scan_file(
        db: &mut Connection,
        source: Source,
        file: &mut File,
        full: bool,
        backfill: bool,
        read: impl FnOnce(&mut File, u64, u64) -> UsageResult<ReadBatch>,
    ) -> UsageResult<ScanResult> {
        let id = physical(file)?;
        let m = file.metadata()?;
        let size = m.len();
        let time = m
            .modified()?
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| UsageError::ReadFailed)?
            .as_millis() as i64;
        let old=db.query_row("SELECT byte_offset,generation,revision,checkpoint,last_size,last_mtime FROM usage_cursors WHERE file_id=?",[&id],|r|Ok((r.get::<_,u64>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?,r.get::<_,Vec<u8>>(3)?,r.get::<_,u64>(4)?,r.get::<_,i64>(5)?))).optional()?;
        let (mut pos, mut generation, revision, mark, last, mtime) = old.unwrap_or_default();
        let restart = revision > 0
            && (size < last || checkpoint(file, pos)? != mark || (size == last && time != mtime));
        if restart || full {
            pos = 0;
        }
        if restart {
            generation += 1;
        }
        if !backfill && !full && !restart && revision > 0 && last == size && mtime == time {
            return Ok(ScanResult {
                inserted: 0,
                quota_changed: false,
                existing_records_changed: false,
            });
        }
        let ReadBatch {
            end,
            records,
            turns,
            quota,
        } = read(file, pos, size)?;
        if file.metadata()?.modified()? != m.modified()? {
            return Err(UsageError::StaleCursor);
        }
        commit_scan(
            db,
            source,
            CursorUpdate {
                file_id: id,
                byte_offset: end,
                last_size: size,
                last_mtime: time,
                generation,
                revision,
                checkpoint: checkpoint(file, end)?,
                restart: restart || full,
            },
            records,
            turns,
            quota.as_ref(),
        )
    }

    #[cfg(test)]
    pub fn ingest_batch(
        db: &mut Connection,
        s: Source,
        c: CursorUpdate,
        records: Vec<SourceRecord>,
    ) -> UsageResult<usize> {
        Ok(commit_scan(db, s, c, records, Vec::new(), None)?.inserted)
    }

    pub(super) fn commit_scan(
        db: &mut Connection,
        s: Source,
        c: CursorUpdate,
        records: Vec<SourceRecord>,
        turns: Vec<super::turns::Event>,
        quota: Option<&crate::quota::Snapshot>,
    ) -> UsageResult<ScanResult> {
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let owner = tx
            .query_row(
                "SELECT source_key FROM usage_cursors WHERE file_id=?",
                [&c.file_id],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        let key = owner.as_deref().unwrap_or(s.source_key);
        if key != s.source_key {
            return Err(UsageError::StaleCursor);
        }
        tx.execute(
            "INSERT INTO usage_sources VALUES(?,?) ON CONFLICT DO NOTHING",
            params![key, s.instance_id],
        )?;
        if tx.execute("INSERT INTO usage_cursors VALUES(?,?,?,?,?,?,?,?,1) ON CONFLICT(file_id) DO UPDATE SET turns_indexed=1,byte_offset=excluded.byte_offset,last_size=excluded.last_size,last_mtime=excluded.last_mtime,generation=excluded.generation,checkpoint=excluded.checkpoint,revision=excluded.revision WHERE revision=?",
params![c.file_id,key,c.byte_offset,c.last_size,c.last_mtime,c.generation,c.checkpoint,c.revision+1,c.revision])?==0{return Err(UsageError::StaleCursor)}
        if c.restart {
            tx.execute("DELETE FROM usage_baselines WHERE file_id=?", [&c.file_id])?;
        }
        let projects = tx
            .prepare("SELECT root FROM registered_projects")?
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut count = 0;
        let mut existing_records_changed = false;
        let mut legacy_matches = std::collections::HashSet::new();
        for mut r in records {
            // Never open a path supplied by a log. Only match registered roots.
            let mut project = None;
            if let Some(cwd) = r.project_id.as_deref().filter(|s| !s.is_empty()) {
                for root in &projects {
                    if crate::resources::same_entry(root.as_ref(), cwd.as_ref())? {
                        if project.is_some() {
                            // Distinct registered roots may differ only by case.
                            project = None;
                            break;
                        }
                        project = Some(root);
                    }
                }
            }
            if r.record_key.is_empty()
                || r.session_id.is_empty()
                || r.delta
                    .into_iter()
                    .chain(r.snapshot)
                    .flat_map(Tokens::fields)
                    .flatten()
                    .any(|v| v < 0)
            {
                return Err(UsageError::InvalidRecord);
            }
            let mut usage = r.delta;
            if let Some(now) = r.snapshot {
                // Thread totals keep increasing when the selected model changes.
                // Attribute the delta to the model, never partition this baseline by it.
                let codex_thread = r.semantics == TokenSemantics::CodexThread;
                let codex_response = codex_thread && usage.is_some();
                let model = if codex_thread {
                    ""
                } else {
                    r.model.as_deref().unwrap_or_default()
                };
                let previous=tx.query_row("SELECT counters FROM usage_baselines WHERE file_id=? AND session_id=? AND model=?",params![c.file_id,r.session_id,model],|row|row.get::<_,String>(0)).optional()?;
                let mut duplicate = false;
                let (delta, reset) = match previous.as_deref() {
                    Some(v) => {
                        let base: CounterBaseline =
                            serde_json::from_str(v).map_err(|_| UsageError::Database)?;
                        duplicate = (usage.is_none() || codex_thread) && now == base.tokens;
                        if duplicate && (!codex_response || base.codex_response) {
                            continue;
                        }
                        let (delta, reset) = if matches!(
                            r.semantics,
                            TokenSemantics::CodexThread | TokenSemantics::CodexDeltaOrSnapshot
                        ) && now.cache_write.is_some()
                            != base.tokens.cache_write.is_some()
                        {
                            now.codex_unsplit().diff(base.tokens.codex_unsplit())
                        } else {
                            now.diff(base.tokens)
                        };
                        // A mirror that does not advance the response baseline cannot
                        // replace it, even if the cache-write split differs.
                        if codex_thread
                            && !codex_response
                            && base.codex_response
                            && (reset || delta.fields().into_iter().flatten().all(|v| v == 0))
                        {
                            continue;
                        }
                        (delta, reset)
                    }
                    None => (now, false),
                };
                if reset {
                    tx.execute(
                        "UPDATE usage_cursors SET generation=generation+1 WHERE file_id=?",
                        [&c.file_id],
                    )?;
                }
                tx.execute(
                    "INSERT OR REPLACE INTO usage_baselines VALUES(?,?,?,?)",
                    params![
                        c.file_id,
                        r.session_id,
                        model,
                        serde_json::to_string(&CounterBaseline {
                            tokens: now,
                            codex_response
                        })
                        .map_err(|_| UsageError::InvalidRecord)?
                    ],
                )?;
                if duplicate
                    || (previous.is_some()
                        && usage.is_none()
                        && codex_thread
                        && delta.fields().into_iter().flatten().all(|v| v == 0))
                {
                    continue;
                }
                usage.get_or_insert(delta);
            }
            if c.restart && let Some(legacy) = r.legacy_key.take()
                && !legacy_matches.contains(&legacy)
                && tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM usage_records WHERE source_key=? AND record_key=? AND occurred_at_ms=? AND session_id=? AND semantics IN ('CodexDeltaOrSnapshot','CodexThread'))",
                    params![key, legacy, r.occurred_at_ms, r.session_id],
                    |row| row.get::<_, bool>(0),
                )?
            {
                legacy_matches.insert(legacy.clone());
                r.record_key = legacy;
            }
            let t = usage.ok_or(UsageError::InvalidRecord)?;
            let (ms, quality) = match (t.output_total, r.generation_ms, r.request_duration_ms) {
                (Some(_), Some(n), _) if n > 0 => (Some(n), "Measured"),
                (Some(_), None, Some(n)) if n > 0 => (Some(n), "Estimated"),
                _ => (None, "Unavailable"),
            };
            let inserted=tx.execute("INSERT INTO usage_records(source_key,record_key,session_id,occurred_at_ms,model,project_id,account_id,semantics,input_uncached,output_total,cache_read,cache_write,reasoning,request_duration_ms,ttft_ms,effective_ms,speed_quality) SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17 WHERE NOT EXISTS(SELECT 1 FROM usage_exclusions e WHERE ?4>=start_ms AND ?4<end_ms AND (e.source_key IS NULL OR e.source_key=?1) AND (e.session_id IS NULL OR e.session_id=?3)) ON CONFLICT(source_key,record_key) DO NOTHING",
params![key,r.record_key,r.session_id,r.occurred_at_ms,r.model,project,r.account_id,format!("{:?}",r.semantics),t.input_uncached,t.output_total,t.cache_read,t.cache_write,t.reasoning,r.request_duration_ms,r.ttft_ms,ms,quality])?;
            count += inserted;
            if inserted == 0 && c.restart && (project.is_some() || r.model.is_some()) {
                existing_records_changed |= tx.execute("UPDATE usage_records SET project_id=coalesce(project_id,?1), model=coalesce(model,?2)
                    WHERE source_key=?3 AND record_key=?4 AND occurred_at_ms=?5
                    AND ((project_id IS NULL AND ?1 IS NOT NULL) OR (model IS NULL AND ?2 IS NOT NULL))",
                    params![project,r.model,key,r.record_key,r.occurred_at_ms])? > 0;
            }
        }
        existing_records_changed |= super::turns::store(&tx, key, turns)?;
        let quota_changed = if let Some(snapshot) = quota {
            crate::quota::store_local(&tx, s.instance_id, snapshot)
                .map_err(|_| UsageError::Database)?
        } else {
            false
        };
        tx.commit()?;
        Ok(ScanResult {
            inserted: count,
            quota_changed,
            existing_records_changed,
        })
    }
}
