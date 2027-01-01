use super::*;
use crate::agents::zcode::ledger;

fn create(home: &Path) -> Connection {
    let file = ledger(home);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let db = Connection::open(file).unwrap();
    db.execute_batch(
        "CREATE TABLE session(id TEXT PRIMARY KEY,directory TEXT,title TEXT);
    CREATE TABLE model_usage(id TEXT PRIMARY KEY,status TEXT,session_id TEXT,model_id TEXT,
    started_at INTEGER,input_tokens INTEGER,output_tokens INTEGER,cache_read_input_tokens INTEGER,
    cache_creation_input_tokens INTEGER,reasoning_tokens INTEGER,computed_total_tokens INTEGER,
    duration_ms INTEGER,time_to_first_token_ms INTEGER,raw_usage_json TEXT);
    INSERT INTO session VALUES('ses_1','known','PRIVATE_TITLE');",
    )
    .unwrap();
    db
}

fn insert(db: &Connection, id: &str, status: &str) {
    db.execute("INSERT INTO model_usage VALUES(?,?,'ses_1','glm-test',123456,100,30,40,15,8,130,1500,200,'PRIVATE_USAGE')",params![id,status]).unwrap();
}

fn rows(db: &Connection) -> Vec<UsageGroup> {
    groups(
        db,
        UsageQuery {
            instance_id: Some(SOURCE.into()),
            ..query::whole_session()
        },
        None,
        None,
    )
    .unwrap()
}

#[test]
fn wal_out_of_order_checkpoint_clear_and_fresh_index_match() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let file = ledger(home);
    let dirty = BTreeSet::from([file.clone()]);
    let index = home.join("index.db");
    let mut db = crate::storage::open(&index).unwrap();
    db.execute("INSERT INTO registered_projects VALUES('known')", [])
        .unwrap();
    let source = create(home);
    source
        .execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;")
        .unwrap();
    insert(&source, "PRIVATE_RESPONSE", "completed");
    insert(&source, "pending", "running");
    insert(&source, "later", "completed");
    insert(&source, "error", "error");
    insert(&source, "cancelled", "cancelled");
    let before = fs::read(&file).unwrap();
    let wal = file.with_extension("sqlite-wal");
    let log = fs::read(&wal).unwrap();
    let result = refresh_home(&mut db, home, false, None).unwrap();
    assert_eq!(
        (result.inserted, result.scanned_files, result.skipped_lines),
        (2, 1, 0)
    );
    assert_eq!(fs::read(&wal).unwrap(), log);
    assert_eq!(
        db.query_row("SELECT byte_offset FROM usage_cursors", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    let row = rows(&db).remove(0);
    assert_eq!(
        (row.start_ms, row.requests, row.complete_tokens),
        (123456, 2, 2)
    );
    assert_eq!(row.project_id.as_deref(), Some("known"));
    assert_eq!(row.models, ["glm-test"]);
    assert_eq!(
        (
            row.input_uncached,
            row.cache_read,
            row.cache_write,
            row.cache_input
        ),
        (Some(90), Some(80), Some(30), Some(200))
    );
    assert_eq!(
        (
            row.output_total,
            row.reasoning,
            row.avg_ttft_ms,
            row.avg_request_ms
        ),
        (Some(60), Some(16), Some(200.), Some(1500.))
    );
    assert_eq!((row.measured_tps, row.estimated_tps), (None, Some(20.)));
    source
        .execute_batch(
            "BEGIN IMMEDIATE; UPDATE model_usage SET status='completed' WHERE id='pending';",
        )
        .unwrap();
    assert_eq!(
        refresh_home(&mut db, home, false, Some(&dirty))
            .unwrap()
            .inserted,
        0
    );
    source.execute_batch("COMMIT").unwrap();
    assert_eq!(
        refresh_home(&mut db, home, false, Some(&dirty))
            .unwrap()
            .inserted,
        1
    );
    assert_eq!(fs::read(&file).unwrap(), before);
    assert_eq!(
        db.query_row("SELECT byte_offset FROM usage_cursors", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        5
    );
    drop(db);
    let mut db = crate::storage::open(&index).unwrap();
    assert_eq!(
        refresh_home(&mut db, home, false, None).unwrap().inserted,
        0
    );
    let mut fresh = crate::storage::open(&home.join("fresh.db")).unwrap();
    fresh
        .execute("INSERT INTO registered_projects VALUES('known')", [])
        .unwrap();
    assert_eq!(
        refresh_home(&mut fresh, home, true, None).unwrap().inserted,
        3
    );
    assert_eq!(
        serde_json::to_value(rows(&db)).unwrap(),
        serde_json::to_value(rows(&fresh)).unwrap()
    );
    assert_eq!(
        clear(
            &mut db,
            ClearScope {
                start_ms: 123456,
                end_ms: 123457,
                source_key: Some(SOURCE.into()),
                session_id: None
            }
        )
        .unwrap(),
        3
    );
    assert_eq!(refresh_home(&mut db, home, true, None).unwrap().inserted, 0);
    assert!(rows(&db).is_empty());
    drop(db);
    let data = fs::read(index).unwrap();
    for secret in ["PRIVATE_RESPONSE", "PRIVATE_USAGE", "PRIVATE_TITLE"] {
        assert!(!data.windows(secret.len()).any(|s| s == secret.as_bytes()));
    }
}

#[test]
fn rejects_inconsistent_usage_and_rescans_reused_rowids() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let mut db = crate::storage::open(&home.join("index.db")).unwrap();
    let source = create(home);
    for id in ["ok", "cache", "thinking", "badtotal"] {
        insert(&source, id, "completed")
    }
    source
        .execute_batch(
            "UPDATE model_usage SET cache_read_input_tokens=86 WHERE id='cache';
        UPDATE model_usage SET reasoning_tokens=31 WHERE id='thinking';
        UPDATE model_usage SET computed_total_tokens=999 WHERE id='badtotal';",
        )
        .unwrap();
    drop(source);
    let result = refresh_home(&mut db, home, false, None).unwrap();
    assert_eq!((result.inserted, result.skipped_lines), (1, 3));
    let db2 = Connection::open(ledger(home)).unwrap();
    db2.execute_batch("DELETE FROM model_usage;").unwrap();
    insert(&db2, "new", "completed");
    drop(db2);
    assert_eq!(
        refresh_home(&mut db, home, false, None).unwrap().inserted,
        1
    );
    assert_eq!(rows(&db)[0].requests, 2);
}

#[test]
fn unsupported_and_linked_databases_do_not_enter_index() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let mut db = crate::storage::open(&home.join("index.db")).unwrap();
    let source = create(home);
    source
        .execute_batch("DROP TABLE model_usage; CREATE VIEW model_usage AS SELECT * FROM session")
        .unwrap();
    drop(source);
    assert_eq!(
        refresh_home(&mut db, home, false, None)
            .unwrap()
            .unsupported_files,
        1
    );
    fs::hard_link(ledger(home), home.join("link")).unwrap();
    assert_eq!(
        refresh_home(&mut db, home, false, None)
            .unwrap()
            .unreadable_sessions,
        1
    );
    assert!(rows(&db).is_empty());
}
