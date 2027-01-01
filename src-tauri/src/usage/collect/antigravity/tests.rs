use super::*;
use crate::agents::antigravity::roots;
use prost::encoding::encode_varint;

const FIRST: &str = "00000000-0000-4000-8000-000000000001";
const SECOND: &str = "00000000-0000-4000-8000-000000000002";

// Construct wire bytes independently of the production message definitions.
fn field(tag: u64, value: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    encode_varint(tag * 8 + 2, &mut out);
    encode_varint(value.len() as u64, &mut out);
    out.extend(value);
    out
}

fn meter(id: &str) -> Vec<u8> {
    // enum 99, uncached 10, total output 7, write 2, read 8, thinking 3, visible 4
    [
        vec![8, 99, 16, 10, 24, 7, 32, 2, 40, 8, 72, 3, 80, 4],
        field(11, id.as_bytes()),
    ]
    .concat()
}

fn step(origin: &str, id: &str) -> Vec<u8> {
    [
        field(8, &[8, 123, 16, 0xc0, 0x84, 0x3d]),
        field(9, &meter(id)),
        field(20, &field(4, origin.as_bytes())),
        field(28, &field(2, &meter(id))),
    ]
    .concat()
}

fn generation(index: u8, id: &str) -> Vec<u8> {
    let chat = [
        field(4, &meter(id)),
        field(17, &field(2, &meter(id))),
        field(17, &field(2, &meter("distinct_attempt"))),
        field(19, b"gemini-test"),
        field(21, b"PRIVATE_SENTINEL"),
    ]
    .concat();
    [field(1, &chat), field(2, &[0, 1, index])].concat()
}

fn create(root: &Path, name: &str) -> (PathBuf, Connection) {
    fs::create_dir_all(root).unwrap();
    let path = root.join(format!("{name}.db"));
    let source = Connection::open(&path).unwrap();
    source
        .execute_batch(
            "CREATE TABLE steps(idx INTEGER PRIMARY KEY, metadata BLOB, step_payload TEXT);
        CREATE TABLE gen_metadata(idx INTEGER PRIMARY KEY, data BLOB);
        CREATE TABLE trajectory_metadata_blob(data BLOB);",
        )
        .unwrap();
    (path, source)
}

fn append(source: &Connection, index: u8, origin: &str, id: &str) {
    source
        .execute(
            "INSERT INTO steps VALUES(?,?,'PRIVATE_SENTINEL')",
            params![index, step(origin, id)],
        )
        .unwrap();
}

#[test]
fn desktop_cli_history_matches_cache_math_filters_forks_and_clear() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let mut db = crate::storage::open(&home.join("index.db")).unwrap();
    let [app, cli] = roots(home);
    let (file, source) = create(&app, FIRST);
    let project = home.join("project");
    let url = tauri::Url::from_file_path(&project).unwrap();
    db.execute(
        "INSERT INTO registered_projects VALUES(?)",
        [project.to_str().unwrap()],
    )
    .unwrap();
    source
        .execute(
            "INSERT INTO trajectory_metadata_blob VALUES(?)",
            [field(1, &field(1, url.as_str().as_bytes()))],
        )
        .unwrap();
    append(&source, 5, FIRST, "private_response");
    source
        .execute(
            "INSERT INTO gen_metadata VALUES(0,?)",
            [generation(5, "private_response")],
        )
        .unwrap();
    drop(source);
    fs::create_dir_all(&cli).unwrap();
    fs::copy(&file, cli.join(file.file_name().unwrap())).unwrap();
    let (_, other) = create(&cli, SECOND);
    let workspace = field(1, &field(1, url.as_str().as_bytes()));
    other
        .execute(
            "INSERT INTO trajectory_metadata_blob VALUES(?)",
            [[workspace.clone(), workspace].concat()],
        )
        .unwrap();
    append(&other, 2, FIRST, "inherited");
    append(&other, 3, SECOND, "cli_only");
    drop(other);
    let before = fs::read(&file).unwrap();
    let report = refresh_home(&mut db, home, false, None).unwrap();
    assert_eq!(
        (report.scanned_files, report.inserted, report.skipped_lines),
        (3, 3, 0)
    );
    let q = UsageQuery {
        dimension: UsageDimension::Agent,
        ..query::whole_session()
    };
    let rows = groups(&db, q, None, None).unwrap();
    let [g] = rows.as_slice() else {
        panic!("expected one source")
    };
    assert_eq!(g.bucket.as_deref(), Some(SOURCE));
    for (id, requests) in [
        ("antigravity:desktop", 2),
        ("antigravity:cli", 1),
        (SOURCE, 3),
    ] {
        let q = UsageQuery {
            instance_id: Some(id.into()),
            ..query::whole_session()
        };
        let rows = groups(&db, q, None, None).unwrap();
        assert_eq!(rows.iter().map(|g| g.requests).sum::<u32>(), requests);
    }
    assert_eq!(
        (
            g.start_ms,
            g.requests,
            g.input_uncached,
            g.output_total,
            g.reasoning
        ),
        (123001, 3, Some(30), Some(21), Some(9))
    );
    assert_eq!(
        (
            g.cache_read,
            g.cache_write,
            g.cache_input,
            g.complete_tokens
        ),
        (Some(24), Some(6), Some(60), 3)
    );
    let sessions = groups(&db, query::whole_session(), None, None).unwrap();
    assert_eq!(sessions.len(), 2);
    let first = sessions.iter().find(|g| g.requests == 2).unwrap();
    let second = sessions.iter().find(|g| g.requests == 1).unwrap();
    assert!(second.project_id.is_none() && second.models.is_empty());
    assert_eq!(first.models, ["gemini-test"]);
    assert_eq!(first.project_id.as_deref(), project.to_str());
    assert_eq!(
        refresh_home(&mut db, home, false, None).unwrap().inserted,
        0
    );
    let replay = refresh_home(&mut db, home, true, None).unwrap();
    assert_eq!(replay.inserted, 0);
    assert!(!replay.existing_records_changed);
    assert_eq!(
        clear(
            &mut db,
            ClearScope {
                start_ms: 0,
                end_ms: 200000,
                source_key: Some(SOURCE.into()),
                session_id: Some(FIRST.into())
            }
        )
        .unwrap(),
        2
    );
    assert_eq!(refresh_home(&mut db, home, true, None).unwrap().inserted, 0);
    assert_eq!(fs::read(file).unwrap(), before);
    drop(db);
    let index = fs::read(home.join("index.db")).unwrap();
    for secret in ["PRIVATE_SENTINEL", "private_response", "distinct_attempt"] {
        assert!(!index.windows(secret.len()).any(|b| b == secret.as_bytes()));
    }
}

#[test]
fn live_wal_committed_only_then_checkpoint_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let index = home.join("index.db");
    let mut db = crate::storage::open(&index).unwrap();
    let [app, cli] = roots(home);
    let (path, source) = create(&app, FIRST);
    source
        .execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;")
        .unwrap();
    append(&source, 1, FIRST, "first");
    drop(create(&cli, SECOND));
    let dirty = BTreeSet::from([path.clone()]);
    let before = fs::read(&path).unwrap();
    let wal = path.with_extension("db-wal");
    let log = fs::read(&wal).unwrap();
    let report = refresh_home(&mut db, home, false, None).unwrap();
    assert_eq!(
        (
            report.scanned_files,
            report.inserted,
            report.unreadable_sessions
        ),
        (2, 1, 0)
    );
    assert_eq!(fs::read(&wal).unwrap(), log);
    source.execute_batch("BEGIN IMMEDIATE").unwrap();
    append(&source, 2, FIRST, "second");
    assert_eq!(
        refresh_home(&mut db, home, false, Some(&dirty))
            .unwrap()
            .inserted,
        0
    );
    source.execute_batch("COMMIT").unwrap();
    assert_eq!(fs::read(&path).unwrap(), before);
    let update = refresh_home(&mut db, home, false, Some(&dirty)).unwrap();
    assert_eq!((update.inserted, update.scanned_files), (1, 1));
    drop(db);
    source
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .unwrap();
    drop(source);
    assert!(!wal.exists());
    let mut db = crate::storage::open(&index).unwrap();
    assert_eq!(
        refresh_home(&mut db, home, false, None).unwrap().inserted,
        0
    );
    assert_eq!(
        groups(&db, query::whole_session(), None, None).unwrap()[0].requests,
        2
    );
    assert!(!wal.exists() && !path.with_extension("db-shm").exists());
}

#[test]
fn invalid_database_is_atomic_and_does_not_block_other_sessions() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let mut db = crate::storage::open(&home.join("index.db")).unwrap();
    let [app, cli] = roots(home);
    let (file, source) = create(&app, FIRST);
    append(&source, 1, FIRST, "ok");
    source
        .execute_batch("INSERT INTO steps VALUES(2,X'4A80',NULL)")
        .unwrap();
    drop(source);
    let (_, good) = create(&cli, SECOND);
    append(&good, 1, SECOND, "good");
    drop(good);
    drop(Connection::open(app.join(format!("{SECOND}.db"))).unwrap());
    let report = refresh_home(&mut db, home, false, None).unwrap();
    assert_eq!(
        (
            report.unreadable_sessions,
            report.unsupported_files,
            report.inserted
        ),
        (1, 1, 1)
    );
    let source = Connection::open(&file).unwrap();
    source.execute("DELETE FROM steps WHERE idx=2", []).unwrap();
    drop(source);
    assert_eq!(
        refresh_home(&mut db, home, false, None).unwrap().inserted,
        1
    );
    fs::hard_link(&file, home.join("alias")).unwrap();
    assert_eq!(
        refresh_home(&mut db, home, true, None)
            .unwrap()
            .unreadable_sessions,
        1
    );
}
