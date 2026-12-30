const SCHEMA_VERSION: i32 = 13;

pub fn open(path: &std::path::Path) -> rusqlite::Result<rusqlite::Connection> {
    let mut db = rusqlite::Connection::open(path)?;
    db.pragma_update(None, "foreign_keys", true)?;
    // Opening an already migrated database for a query does not need the
    // writer reservation. Recheck under the write lock only for migrations.
    let version: i32 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version == SCHEMA_VERSION {
        return Ok(db);
    }
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let version: i32 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
    match version {
        0 => tx.execute_batch(
            "CREATE TABLE agents(id TEXT PRIMARY KEY, data TEXT NOT NULL);
             CREATE TABLE skills(id TEXT PRIMARY KEY, data TEXT NOT NULL);
             CREATE TABLE bindings(
                 id TEXT PRIMARY KEY, skill TEXT NOT NULL REFERENCES skills,
                 agent TEXT NOT NULL REFERENCES agents, data TEXT NOT NULL
             );
             CREATE INDEX bindings_skill ON bindings(skill);
             CREATE TABLE preferences(
                 id TEXT PRIMARY KEY, favorite INTEGER NOT NULL, authored INTEGER NOT NULL
             );
             PRAGMA user_version=1;",
        )?,
        1..=SCHEMA_VERSION => (),
        _ => return Err(rusqlite::Error::InvalidQuery),
    }
    if version < 2 {
        tx.execute_batch(
            "CREATE TABLE skill_snapshot (singleton INTEGER PRIMARY KEY CHECK(singleton=1));
            INSERT INTO skill_snapshot SELECT 1 WHERE EXISTS (SELECT 1 FROM agents);
            PRAGMA user_version=2;",
        )?;
    }
    if version < 3 {
        tx.execute_batch(
            "CREATE TABLE local_entries(
            id TEXT PRIMARY KEY, resource TEXT NOT NULL, agent TEXT NOT NULL,
            owner TEXT REFERENCES local_entries(id) DEFERRABLE INITIALLY DEFERRED,
            data TEXT NOT NULL
        );
        CREATE INDEX local_resource ON local_entries(resource);
        CREATE INDEX local_owner ON local_entries(owner);
        CREATE INDEX local_agent ON local_entries(agent);
        PRAGMA user_version=3;",
        )?;
    }
    if version < 4 {
        tx.execute_batch(
            "CREATE TABLE registered_projects(root TEXT PRIMARY KEY NOT NULL);
                          PRAGMA user_version=4;",
        )?;
    }
    if version < 5 {
        tx.execute_batch("CREATE TABLE operations(
        id TEXT PRIMARY KEY, created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
        target TEXT NOT NULL, locator TEXT NOT NULL, file_key TEXT NOT NULL,
        config INTEGER NOT NULL, action TEXT NOT NULL, before_version TEXT NOT NULL, after_version TEXT NOT NULL);
        CREATE INDEX operation_target ON operations(target,id);
        CREATE INDEX operation_file ON operations(file_key,id);
        CREATE TABLE backups(operation TEXT PRIMARY KEY REFERENCES operations);
        PRAGMA user_version=5;")?;
    }
    if version < 6 {
        tx.execute_batch("CREATE TABLE library_root(singleton INTEGER PRIMARY KEY CHECK(singleton=1),path TEXT NOT NULL);
 CREATE TABLE library_items(id TEXT PRIMARY KEY,kind TEXT NOT NULL,name TEXT NOT NULL COLLATE NOCASE UNIQUE,relative_path TEXT NOT NULL UNIQUE,origin TEXT NOT NULL,version TEXT NOT NULL,identity TEXT NOT NULL,created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
 CREATE TABLE distributions(id TEXT PRIMARY KEY,library_item_id TEXT NOT NULL REFERENCES library_items(id),instance_id TEXT NOT NULL,scope TEXT NOT NULL,entry_path TEXT NOT NULL COLLATE NOCASE UNIQUE,expected_source_path TEXT NOT NULL,status TEXT NOT NULL,created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
 CREATE INDEX distribution_item ON distributions(library_item_id);
 CREATE INDEX distribution_instance ON distributions(instance_id);
 PRAGMA user_version=6;")?;
    }
    if version < 7 {
        tx.execute_batch(include_str!("../usage/schema.sql"))?;
    }
    if version < 8 {
        tx.execute_batch("CREATE TABLE registered_folders(id TEXT PRIMARY KEY,path TEXT NOT NULL UNIQUE,kind TEXT NOT NULL,identity TEXT NOT NULL UNIQUE);
        PRAGMA user_version=8;")?;
    }
    if version < 9 {
        tx.execute_batch(
            "CREATE TABLE mcp_distributions(
            id TEXT PRIMARY KEY,
            library_item_id TEXT NOT NULL REFERENCES library_items(id),
            instance_id TEXT NOT NULL,
            entry_path TEXT NOT NULL COLLATE NOCASE,
            version TEXT NOT NULL,
            created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(library_item_id, entry_path),
            UNIQUE(library_item_id, instance_id));
        CREATE INDEX mcp_distribution_instance ON mcp_distributions(instance_id);
        PRAGMA user_version=9;",
        )?;
    }
    if version < 10 {
        tx.execute_batch(
            "CREATE TABLE project_documents(
                id TEXT PRIMARY KEY NOT NULL,
                project_root TEXT NOT NULL REFERENCES registered_projects(root) ON DELETE CASCADE,
                path TEXT NOT NULL,
                external INTEGER NOT NULL CHECK(external IN (0,1)),
                target TEXT NOT NULL,
                identity TEXT NOT NULL,
                properties TEXT NOT NULL,
                UNIQUE(project_root, external, path));
             PRAGMA user_version=10;",
        )?;
    }
    if version < 11 {
        tx.execute_batch(
            "CREATE TABLE instruction_templates(
                id TEXT PRIMARY KEY NOT NULL, title TEXT NOT NULL, category TEXT NOT NULL,
                body TEXT NOT NULL, version TEXT NOT NULL);
             CREATE TABLE document_templates(
                document_id TEXT PRIMARY KEY NOT NULL REFERENCES project_documents(id) ON DELETE CASCADE,
                fragments TEXT NOT NULL, target_version TEXT NOT NULL);
             PRAGMA user_version=11;",
        )?;
    }
    if version < 12 {
        tx.execute_batch(
            "ALTER TABLE usage_cursors ADD COLUMN turns_indexed INTEGER NOT NULL DEFAULT 0;
             ALTER TABLE usage_records ADD COLUMN turn_id TEXT;
             ALTER TABLE usage_records ADD COLUMN turn_output INTEGER;
             CREATE TABLE usage_turns(
                source_key TEXT NOT NULL, session_id TEXT NOT NULL, turn_id TEXT NOT NULL,
                duration_ms INTEGER NOT NULL, first_ms INTEGER, records INTEGER NOT NULL,
                PRIMARY KEY(source_key,session_id,turn_id));
             PRAGMA user_version=12;",
        )?;
    }
    if version < 13 {
        tx.execute_batch(
            "CREATE INDEX usage_record_turn ON usage_records(source_key,session_id,turn_id)
             WHERE turn_id IS NOT NULL;
             PRAGMA user_version=13;",
        )?;
    }
    tx.commit()?;
    Ok(db)
}

/// Production uses a sibling of the legacy AgentDeck directory. Refuse a
/// redirected or legacy root before creating application state.
pub fn prepare_directory(dir: &std::path::Path) -> std::io::Result<()> {
    if !dir.try_exists()? {
        std::fs::create_dir(dir)?;
    }
    crate::backup::check(dir)?;
    if dir.join("state.sqlite").try_exists()? {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "legacy AgentDeck data in application directory",
        ));
    }
    Ok(())
}

#[test]
fn isolated_data_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let old = tmp.path().join("AgentDeck");
    let new = tmp.path().join("AgentDeck-v2");
    std::fs::create_dir(&old).unwrap();
    let sentinel = old.join("state.sqlite");
    std::fs::write(&sentinel, b"legacy").unwrap();
    assert_eq!(
        prepare_directory(&old).unwrap_err().kind(),
        std::io::ErrorKind::AlreadyExists
    );
    for _ in 0..2 {
        prepare_directory(&new).unwrap();
        open(&new.join("skills.db")).unwrap();
    }
    assert_eq!(std::fs::read(&sentinel).unwrap(), b"legacy");
    assert_eq!(old.read_dir().unwrap().count(), 1);
}

#[cfg(all(test, windows))]
#[test]
fn reject_redirected_data_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let old = tmp.path().join("AgentDeck");
    let new = tmp.path().join("AgentDeck-v2");
    std::fs::create_dir(&old).unwrap();
    junction::create(&old, &new).unwrap();
    assert_eq!(
        prepare_directory(&new).unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    assert_eq!(old.read_dir().unwrap().count(), 0);
}

/// Isolated migration probe.
#[cfg(test)]
mod tests {
    use rusqlite::Connection;
    type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
    fn migrate(db: &mut Connection) -> Result<()> {
        let tx = db.transaction()?;
        let version: i32 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        match version {
            0 => tx.execute_batch("CREATE TABLE sample(id INTEGER PRIMARY KEY);")?,
            1 => (),
            2 => return Ok(()),
            _ => return Err(format!("unsupported schema version: {version}").into()),
        }
        tx.execute_batch("ALTER TABLE sample ADD COLUMN count INTEGER NOT NULL DEFAULT 0; PRAGMA user_version=2;")?;
        tx.commit()?;
        Ok(())
    }
    #[test]
    fn migration() -> Result<()> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("probe.db");
        let mut fresh = Connection::open(dir.path().join("fresh.db"))?;
        migrate(&mut fresh)?;
        assert_eq!(
            fresh.pragma_query_value(None, "user_version", |r| r.get::<_, i32>(0))?,
            2
        );
        let mut db = Connection::open(&path)?;
        db.execute_batch("CREATE TABLE sample(id INTEGER PRIMARY KEY); INSERT INTO sample VALUES(7); PRAGMA user_version=1;")?;
        migrate(&mut db)?;
        drop(db);
        let mut db = Connection::open(path)?;
        migrate(&mut db)?;
        let tx = db.transaction()?;
        tx.execute("UPDATE sample SET count=1", [])?;
        assert!(tx.execute("INSERT INTO sample(id) VALUES(7)", []).is_err());
        tx.rollback()?;
        assert_eq!(
            db.query_row("SELECT count FROM sample WHERE id=7", [], |r| r
                .get::<_, i32>(0))?,
            0
        );
        db.pragma_update(None, "user_version", 3)?;
        assert_eq!(
            migrate(&mut db).unwrap_err().to_string(),
            "unsupported schema version: 3"
        );
        assert_eq!(
            db.pragma_query_value(None, "user_version", |r| r.get::<_, i32>(0))?,
            3
        );
        assert_eq!(
            db.query_row("SELECT count FROM sample WHERE id=7", [], |r| r
                .get::<_, i32>(0))?,
            0
        );
        Ok(())
    }

    #[test]
    fn v4_upgrade() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("index.db");
        let db = super::open(&path)?;
        db.execute_batch(
            "DROP TABLE usage_turns; DROP TABLE document_templates; DROP TABLE instruction_templates; DROP TABLE project_documents; DROP TABLE mcp_distributions; DROP TABLE registered_folders; DROP VIEW usage_sessions; DROP TABLE usage_records; DROP TABLE usage_baselines; DROP TABLE usage_cursors; DROP TABLE usage_sources; DROP TABLE usage_exclusions; DROP TABLE quota_authorizations; DROP TABLE quota_snapshots; DROP TABLE distributions; DROP TABLE library_items; DROP TABLE library_root; DROP TABLE backups;DROP TABLE operations; PRAGMA user_version=4;
 INSERT INTO registered_projects VALUES('keep'); INSERT INTO preferences VALUES('p',1,1);
 CREATE TABLE backups(bad TEXT)",
        )?;
        drop(db);
        assert!(super::open(&path).is_err());
        let db = Connection::open(&path)?;
        assert!(!db.table_exists(None, "operations")?);
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))?,
            4
        );
        db.execute_batch("DROP TABLE backups")?;
        drop(db);
        for _ in 0..2 {
            let db = super::open(&path)?;
            assert_eq!(
                db.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))?,
                super::SCHEMA_VERSION
            );
            assert_eq!(
                db.query_row(
                    "SELECT favorite FROM preferences,registered_projects WHERE root='keep'",
                    [],
                    |r| r.get::<_, i32>(0)
                )?,
                1
            );
        }
        Ok(())
    }
    #[test]
    fn v5_conflict() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let p = tmp.path().join("db");
        let db = super::open(&p)?;
        db.execute_batch("DROP TABLE usage_turns; DROP TABLE document_templates; DROP TABLE instruction_templates; DROP TABLE project_documents; DROP TABLE mcp_distributions; DROP TABLE registered_folders; DROP VIEW usage_sessions; DROP TABLE usage_records; DROP TABLE usage_baselines; DROP TABLE usage_cursors; DROP TABLE usage_sources; DROP TABLE usage_exclusions; DROP TABLE quota_authorizations; DROP TABLE quota_snapshots; DROP TABLE library_root; DROP TABLE distributions; DROP TABLE library_items; CREATE TABLE distributions(blocker TEXT);PRAGMA user_version=5;
 INSERT INTO operations(id,target,locator,file_key,config,action,before_version,after_version) VALUES('a','b','','k',0,'save','v','w');INSERT INTO backups VALUES('a')")?;
        drop(db);
        assert!(super::open(&p).is_err());
        let db = Connection::open(&p)?;
        assert!(!db.table_exists(None, "library_items")?);
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))?,
            5
        );
        db.execute_batch("DROP TABLE distributions")?;
        drop(db);
        for _ in 0..2 {
            let db = super::open(&p)?;
            assert_eq!(
                db.query_row(
                    "SELECT count(*) FROM backups JOIN operations ON operation=id",
                    [],
                    |r| r.get::<_, u32>(0)
                )?,
                1
            );
            assert_eq!(
                db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))?,
                super::SCHEMA_VERSION as u32
            );
        }
        Ok(())
    }
}

#[test]
fn upgrade_v7_keeps_registrations() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v7.db");
    let db = open(&path).unwrap();
    db.execute_batch("DROP INDEX usage_record_turn; DROP TABLE usage_turns; ALTER TABLE usage_records DROP COLUMN turn_output; ALTER TABLE usage_records DROP COLUMN turn_id; ALTER TABLE usage_cursors DROP COLUMN turns_indexed; DROP TABLE document_templates; DROP TABLE instruction_templates; DROP TABLE project_documents; DROP TABLE mcp_distributions; DROP TABLE registered_folders; INSERT INTO registered_projects VALUES('kept'); PRAGMA user_version=7;").unwrap();
    drop(db);
    let db = open(&path).unwrap();
    assert!(db.table_exists(None, "registered_folders").unwrap());
    assert_eq!(
        db.query_row("SELECT root FROM registered_projects", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "kept"
    );
}

#[test]
fn project_documents_upgrade_from_v9_rolls_back_on_schema_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v9.db");
    let db = open(&path).unwrap();
    db.execute_batch(
        "DROP INDEX usage_record_turn; DROP TABLE usage_turns; ALTER TABLE usage_records DROP COLUMN turn_output; ALTER TABLE usage_records DROP COLUMN turn_id; ALTER TABLE usage_cursors DROP COLUMN turns_indexed; DROP TABLE document_templates; DROP TABLE instruction_templates; DROP TABLE project_documents;
         PRAGMA user_version=9;
         INSERT INTO registered_projects VALUES('kept');
         CREATE TABLE project_documents(blocker TEXT);
         INSERT INTO project_documents VALUES('sentinel');",
    )
    .unwrap();
    drop(db);
    assert!(open(&path).is_err());
    let db = rusqlite::Connection::open(&path).unwrap();
    assert_eq!(
        db.pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
            .unwrap(),
        9
    );
    let sentinel: String = db
        .query_row("SELECT blocker FROM project_documents", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(sentinel, "sentinel");
    db.execute_batch("DROP TABLE project_documents").unwrap();
    drop(db);
    let db = open(&path).unwrap();
    assert_eq!(
        db.pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
            .unwrap(),
        SCHEMA_VERSION
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM registered_projects", [], |row| row
            .get::<_, u32>(0))
            .unwrap(),
        1
    );
    assert!(db.table_exists(None, "project_documents").unwrap());
}

#[test]
fn v12_turn_index_upgrade_preserves_usage_and_reopens_during_writer() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v12.db");
    let db = open(&path).unwrap();
    db.execute_batch("DROP INDEX usage_record_turn; PRAGMA user_version=12;
        INSERT INTO usage_sources VALUES('source','instance');
        INSERT INTO usage_records(source_key,record_key,session_id,occurred_at_ms,semantics,speed_quality,output_total,turn_id,turn_output)
            VALUES('source','r','session',1,'CodexThread','Unavailable',9,'turn',9);
        INSERT INTO usage_turns VALUES('source','session','turn',100,20,1)").unwrap();
    drop(db);
    let mut writer = open(&path).unwrap();
    let version: i32 = writer
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, SCHEMA_VERSION);
    let plan: String = writer.query_row(
        "EXPLAIN QUERY PLAN SELECT count(*) FROM usage_records WHERE source_key='source' AND session_id='session' AND turn_id='turn'",
        [], |r| r.get(3)).unwrap();
    assert!(plan.contains("usage_record_turn"), "{plan}");
    let tx = writer
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .unwrap();
    tx.execute("UPDATE usage_records SET output_total=10", [])
        .unwrap();
    // This would block/fail if the current-version open attempted BEGIN IMMEDIATE.
    let reader = open(&path).unwrap();
    assert_eq!(
        reader
            .query_row("SELECT output_total FROM usage_records", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        9
    );
    assert_eq!(
        reader
            .query_row("SELECT records FROM usage_turns", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        1
    );
    tx.rollback().unwrap();
}
