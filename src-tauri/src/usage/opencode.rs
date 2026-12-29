//! Read a closed local OpenCode database as a standalone, immutable snapshot.
//! No ATTACH, journal recovery, extension loading, or access to message bodies.
use super::{collect::RefreshUsage, ingest::*, *};
use crate::{agents::usage::valid_id, backup};
use rusqlite::OpenFlags;
use std::{
    fs::{self, File},
    path::Path,
};

pub const SOURCE: &str = "opencode";

fn closed(path: &Path) -> UsageResult<File> {
    let file = path.join("opencode.db");
    if !file.try_exists()? {
        return Err(UsageError::NoSessions);
    }
    backup::check(&file)?;
    if !file.metadata()?.is_file() {
        return Err(UsageError::ReadFailed);
    }
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Refuse concurrent writers and replacement while querying this snapshot.
        options.share_mode(1);
    }
    let handle = options.open(file).map_err(|e| {
        if e.raw_os_error() == Some(32) {
            UsageError::ActiveDatabase
        } else {
            UsageError::ReadFailed
        }
    })?;
    for suffix in ["-wal", "-journal", "-shm"] {
        let sidecar = path.join(format!("opencode.db{suffix}"));
        match fs::symlink_metadata(sidecar) {
            Ok(_) => return Err(UsageError::ActiveDatabase),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(UsageError::ReadFailed),
        }
    }
    Ok(handle)
}

fn snapshot(file: &Path) -> UsageResult<Connection> {
    let mut url = tauri::Url::from_file_path(file).map_err(|_| UsageError::ReadFailed)?;
    url.set_query(Some("mode=ro&immutable=1"));
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let source =
        Connection::open_with_flags(url.as_str(), flags).map_err(|_| UsageError::ReadFailed)?;
    source.execute_batch(
        "PRAGMA trusted_schema=OFF;PRAGMA query_only=ON;PRAGMA temp_store=MEMORY;",
    )?;
    Ok(source)
}

fn layout(db: &Connection) -> rusqlite::Result<bool> {
    let table = |name: &str| {
        db.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_list WHERE schema='main' AND type='table' AND name=?1)",[name],|r|r.get::<_,bool>(0))
    };
    let modern = table("session_message")? && table("session_v2")?;
    let old = table("message")? && table("session")?;
    if !modern && !old {
        return Err(rusqlite::Error::InvalidQuery);
    }
    if old && modern {
        // Do not count retained v1 rows alongside their migrated equivalents.
        let unmigrated: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM session WHERE id NOT IN (SELECT id FROM session_v2))",
            [],
            |r| r.get(0),
        )?;
        if unmigrated {
            return Err(rusqlite::Error::InvalidQuery);
        }
    }
    Ok(modern)
}

fn records(db: &Connection, report: &mut RefreshUsage) -> rusqlite::Result<Vec<SourceRecord>> {
    let modern = layout(db)?;
    let (tables, kind, model, fork) = if modern {
        (
            "session_message m JOIN session_v2 s ON m.session_id=s.id",
            "m.type='assistant'",
            "$.model.id",
            "s.fork_session_id IS NOT NULL",
        )
    } else {
        (
            "message m JOIN session s ON m.session_id=s.id",
            "json_extract(m.data,'$.role')='assistant'",
            "$.modelID",
            "0",
        )
    };
    let mut stmt = db.prepare(&format!(
        "SELECT m.id,m.session_id,s.directory,{fork},
        json_extract(m.data,'{model}'),json_extract(m.data,'$.tokens.input'),
        json_extract(m.data,'$.tokens.output'),json_extract(m.data,'$.tokens.reasoning'),
        json_extract(m.data,'$.tokens.cache.read'),json_extract(m.data,'$.tokens.cache.write'),
        json_extract(m.data,'$.time.created'),json_extract(m.data,'$.time.firstToken'),
        json_extract(m.data,'$.time.streamed'),json_extract(m.data,'$.time.completed')
        FROM {tables} WHERE {kind} AND json_type(m.data,'$.tokens')='object'"
    ))?;
    let mut rows = stmt.query([])?;
    let mut records = Vec::new();
    while let Some(r) = rows.next()? {
        let completed: Option<i64> = r.get(13)?;
        let Some(end) = completed else {
            report.skipped_lines += 1;
            continue;
        };
        // Forked sessions may carry copies of the parent's responses. Without
        // an exact ownership boundary it is safer to expose the excluded count.
        if r.get::<_, bool>(3)? {
            report.skipped_lines += 1;
            continue;
        }
        let message: String = r.get(0)?;
        let session_id: String = r.get(1)?;
        let model: String = r.get(4)?;
        let numbers: [i64; 5] = [r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?];
        let [input, output, reasoning, read, write] = numbers;
        if valid_id(&message).is_none()
            || valid_id(&session_id).is_none()
            || valid_id(&model).is_none()
            || !(1..=253_402_300_799_999).contains(&end)
            || numbers.into_iter().any(|v| v < 0)
            || output.checked_add(reasoning).is_none()
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let start: i64 = r.get(10)?;
        // completed may include tool execution. Only streamed closes the
        // provider response. Never convert whole-step time to token speed.
        let streamed = r
            .get::<_, Option<i64>>(12)?
            .filter(|v| modern && start > 0 && start < *v && *v <= end);
        let first = r
            .get::<_, Option<i64>>(11)?
            .filter(|v| streamed.is_some_and(|s| start <= *v && *v < s));
        let cwd: Option<String> = r.get(2)?;
        records.push(SourceRecord {
            record_key: serde_json::json!([session_id, message]).to_string(),
            session_id,
            legacy_key: None,
            occurred_at_ms: end,
            model: Some(model),
            project_id: cwd.map(Into::into),
            account_id: None,
            semantics: TokenSemantics::OpenCodeSplit,
            delta: Some(Tokens {
                input_uncached: Some(input),
                cache_read: Some(read),
                cache_write: Some(write),
                output_total: Some(output + reasoning),
                reasoning: Some(reasoning),
            }),
            snapshot: None,
            request_duration_ms: streamed.map(|v| v - start),
            ttft_ms: first.map(|v| v - start),
            generation_ms: streamed.zip(first).map(|(end, first)| end - first),
        });
    }
    Ok(records)
}

pub fn import(db: &mut Connection, root: &Path) -> UsageResult<RefreshUsage> {
    let mut file = closed(root)?;
    let mut report = RefreshUsage::default();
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
            let path = root.join("opencode.db");
            let src = snapshot(&path)?;
            if physical(file)? != physical(&File::open(&path)?)? {
                return Err(UsageError::StaleCursor);
            }
            let records = records(&src, &mut report).map_err(|_| UsageError::UnsupportedLayout)?;
            Ok(ReadBatch {
                turns: Vec::new(),
                end: size,
                records,
                quota: None,
            })
        },
    )?;
    report.scanned_files = 1;
    report.inserted = result.inserted as u32;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn opencode_closed_database_preserves_bytes_and_excludes_migration_mirrors() {
        let tmp = tempfile::Builder::new()
            .prefix("usage #测试 ")
            .tempdir()
            .unwrap();
        let root = tmp.path();
        let path = root.join("opencode.db");
        let source = Connection::open(&path).unwrap();
        source
            .execute_batch(
                "CREATE TABLE session(id TEXT PRIMARY KEY,directory TEXT);
            CREATE TABLE message(id TEXT PRIMARY KEY,session_id TEXT,data TEXT);
            INSERT INTO session VALUES('s','work');
            CREATE TABLE session_v2(id TEXT PRIMARY KEY,directory TEXT,fork_session_id TEXT);
            CREATE TABLE session_message(id TEXT PRIMARY KEY,session_id TEXT,type TEXT,data TEXT);
            INSERT INTO session_v2 VALUES('s','work',NULL),('fork','work','s');",
            )
            .unwrap();
        let msg=json!({"role":"assistant","model":{"id":"opencode/model"},"modelID":"legacy","content":"PRIVATE_OPEN_CODE",
            "tokens":{"input":100,"output":40,"cache":{"read":150,"write":20},"reasoning":10},
            "time":{"created":100,"firstToken":300,"streamed":1300,"completed":9900}}).to_string();
        source
            .execute("INSERT INTO message VALUES('m','s',?1)", [&msg])
            .unwrap();
        source.execute("INSERT INTO session_message VALUES('m','s','assistant',?1),('f','fork','assistant',?1),('u','s','user',?1)",[&msg]).unwrap();
        drop(source);
        let before = fs::read(&path).unwrap();
        let mut db = crate::storage::open(&root.join("index.db")).unwrap();
        let report = import(&mut db, root).unwrap();
        assert_eq!((report.inserted, report.skipped_lines), (1, 1));
        assert_eq!(import(&mut db, root).unwrap().inserted, 0);
        let row = session(&db, json!([SOURCE, "s"]).to_string())
            .unwrap()
            .unwrap();
        assert_eq!(
            (
                row.cache_input,
                row.cache_hits,
                row.output_total,
                row.reasoning
            ),
            (Some(270), Some(150), Some(50), Some(10))
        );
        assert_eq!(
            (row.measured_tps, row.avg_ttft_ms, row.avg_request_ms),
            (Some(50.0), Some(200.0), Some(1200.0))
        );
        assert_eq!(row.models, ["opencode/model"]);
        assert_eq!(fs::read(&path).unwrap(), before);
        for suffix in ["-wal", "-shm", "-journal"] {
            assert!(!root.join(format!("opencode.db{suffix}")).exists());
        }
        fs::write(root.join("opencode.db-wal"), "active").unwrap();
        assert!(matches!(
            import(&mut db, root),
            Err(UsageError::ActiveDatabase)
        ));
        drop(db);
        assert!(
            !fs::read(root.join("index.db"))
                .unwrap()
                .windows(b"PRIVATE_OPEN_CODE".len())
                .any(|s| s == b"PRIVATE_OPEN_CODE")
        );
    }
}
