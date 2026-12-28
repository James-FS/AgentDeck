//! Closed V1 JSON. The library module controls permitted documents and destinations.
use crate::library::portable::{self, Content, ContentAction, ContentEntry};
use crate::resources::digest;
use rusqlite::{Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    path::Path,
};

const LIMIT: usize = 16 * 1024 * 1024;

#[derive(Debug, Serialize, Type, PartialEq)]
pub enum PackageError {
    EmptyPackage,
    TooLarge,
    CorruptPackage,
    UnsupportedVersion,
    UnsafeEntry,
    PreviewChanged,
    Database,
    LibraryIo,
    BackupFailed,
    VerificationFailed,
    RecoveryRequired {
        backup_file: String,
        staging_folder: String,
    },
}
use PackageError::*;
impl From<rusqlite::Error> for PackageError {
    fn from(_: rusqlite::Error) -> Self {
        Database
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum PackageTheme {
    System,
    Light,
    Dark,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum PackageLanguage {
    System,
    Zh,
    En,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PackageSettings {
    pub theme: PackageTheme,
    pub language: PackageLanguage,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub struct PackageSummary {
    pub library_items: u32,
    pub sessions: u32,
}
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
struct Preference {
    resource: String,
    favorite: bool,
    authored: bool,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Package {
    content: Vec<Content>,
    version: u32,
    settings: PackageSettings,
    preferences: Vec<Preference>,
    summary: PackageSummary,
}
#[derive(Debug, Serialize, Type)]
pub struct PackageExport {
    pub content: Vec<ContentEntry>,
    pub json: String,
    pub settings: PackageSettings,
    pub preference_count: u32,
    pub summary: PackageSummary,
}
#[derive(Debug, Serialize, Type)]
pub struct PackagePreview {
    pub content: Vec<ContentEntry>,
    pub revision: String,
    pub settings: PackageSettings,
    pub settings_changed: bool,
    pub summary: PackageSummary,
    pub added: u32,
    pub overwritten: u32,
    pub unchanged: u32,
    pub unmatched: u32,
    pub credentials_require_rebinding: bool,
}
#[derive(Debug, Serialize, Type)]
pub struct PackageApplied {
    pub restored: u32,
    pub settings: PackageSettings,
    pub written: u32,
    pub backup_file: String,
    pub credentials_require_rebinding: bool,
}

fn parse(json: &str) -> Result<Package, PackageError> {
    if json.len() > LIMIT {
        return Err(TooLarge);
    }
    if json.trim().is_empty() {
        return Err(EmptyPackage);
    }
    let package: Package = serde_json::from_str(json).map_err(|_| CorruptPackage)?;
    if package.version != 1 {
        return Err(UnsupportedVersion);
    }
    let mut seen = BTreeSet::new();
    for p in &package.preferences {
        if p.resource.len() != 64
            || !p
                .resource
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
            || !seen.insert(&p.resource)
        {
            return Err(UnsafeEntry);
        }
    }
    portable::validate(&package.content)?;
    Ok(package)
}

fn metadata(db: &Connection, settings: PackageSettings) -> Result<Package, PackageError> {
    let mut query = db.prepare("SELECT id,favorite,authored FROM preferences ORDER BY id")?;
    let preferences = query
        .query_map([], |r| {
            Ok(Preference {
                resource: digest(r.get::<_, String>(0)?.as_bytes()),
                favorite: r.get(1)?,
                authored: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let summary = db.query_row(
        "SELECT (SELECT count(*) FROM library_items),(SELECT count(*) FROM usage_sessions)",
        [],
        |r| {
            Ok(PackageSummary {
                library_items: r.get(0)?,
                sessions: r.get(1)?,
            })
        },
    )?;
    Ok(Package {
        version: 1,
        content: vec![],
        settings,
        preferences,
        summary,
    })
}

pub fn export(
    db: &mut Connection,
    settings: PackageSettings,
) -> Result<PackageExport, PackageError> {
    export_selection(db, settings, true)
}

pub fn export_selection(
    db: &mut Connection,
    settings: PackageSettings,
    include_library: bool,
) -> Result<PackageExport, PackageError> {
    let tx = db.transaction()?;
    let mut package = metadata(&tx, settings)?;
    if include_library {
        package.content = portable::snapshot(&tx)?;
    }
    let json = serde_json::to_string(&package).unwrap();
    if json.len() > LIMIT {
        return Err(TooLarge);
    }
    Ok(PackageExport {
        content: package
            .content
            .iter()
            .map(|i| i.entry(ContentAction::Included))
            .collect(),
        json,
        settings,
        preference_count: package.preferences.len() as u32,
        summary: package.summary,
    })
}

struct Import {
    content: Vec<Content>,
    preview: PackagePreview,
    changes: Vec<(String, Preference)>,
    backup: Package,
    destination: Option<portable::Destination>,
}

fn plan(db: &Connection, json: &str, current: PackageSettings) -> Result<Import, PackageError> {
    let package = parse(json)?;
    // The package only adds folders. Existing documents are outside the import's write set.
    let backup = metadata(db, current)?;
    let existing: BTreeMap<_, _> = backup
        .preferences
        .iter()
        .map(|p| (&p.resource, p))
        .collect();
    let mut query=db.prepare("SELECT id FROM skills UNION SELECT resource FROM local_entries WHERE data->>'kind'<>'Catalog'")?;
    let targets = query
        .query_map([], |r| {
            let id: String = r.get(0)?;
            Ok((digest(id.as_bytes()), id))
        })?
        .collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
    let mut changes = Vec::new();
    let destination = if package.content.is_empty() {
        None
    } else {
        Some(portable::destination_version(db)?)
    };
    let content = match &destination {
        Some(path) => portable::preview(db, &package.content, path)?,
        None => vec![],
    };
    let mut preview = PackagePreview {
        content,
        revision: String::new(),
        settings: package.settings,
        settings_changed: current != package.settings,
        summary: package.summary,
        added: 0,
        overwritten: 0,
        unchanged: 0,
        unmatched: 0,
        credentials_require_rebinding: true,
    };
    for p in package.preferences {
        let Some(id) = targets.get(&p.resource) else {
            preview.unmatched += 1;
            continue;
        };
        match existing.get(&p.resource) {
            Some(old) if **old == p => {
                preview.unchanged += 1;
                continue;
            }
            Some(_) => preview.overwritten += 1,
            None => preview.added += 1,
        }
        changes.push((id.clone(), p));
    }
    preview.revision = digest(
        &serde_json::to_vec(&(
            json,
            current,
            &backup.preferences,
            &changes,
            &preview,
            &destination,
        ))
        .unwrap(),
    );
    Ok(Import {
        content: package.content,
        preview,
        changes,
        backup,
        destination,
    })
}

pub fn preview(
    db: &mut Connection,
    json: &str,
    current: PackageSettings,
) -> Result<PackagePreview, PackageError> {
    let tx = db.transaction()?;
    Ok(plan(&tx, json, current)?.preview)
}

pub fn apply(
    db: &mut Connection,
    root: &Path,
    json: &str,
    current: PackageSettings,
    revision: &str,
) -> Result<PackageApplied, PackageError> {
    apply_checked(db, root, json, current, revision, || Ok(()))
}

fn apply_checked(
    db: &mut Connection,
    root: &Path,
    json: &str,
    current: PackageSettings,
    revision: &str,
    before_commit: impl FnOnce() -> Result<(), PackageError>,
) -> Result<PackageApplied, PackageError> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let Import {
        content,
        preview,
        changes,
        backup,
        destination,
    } = plan(&tx, json, current)?;
    if revision != preview.revision {
        return Err(PreviewChanged);
    }
    let bytes = serde_json::to_vec(&backup).unwrap();
    if bytes.len() > LIMIT {
        return Err(TooLarge);
    }
    crate::backup::check(root).map_err(|_| BackupFailed)?;
    let mut tmp = tempfile::Builder::new()
        .prefix("before-import-")
        .suffix(".json")
        .tempfile_in(root)
        .map_err(|_| BackupFailed)?;
    crate::backup::protect(tmp.path()).map_err(|_| BackupFailed)?;
    tmp.write_all(&bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| BackupFailed)?;
    if std::fs::read(tmp.path()).map_err(|_| BackupFailed)? != bytes {
        return Err(BackupFailed);
    }
    let backup_file = tmp.path().file_name().unwrap().to_str().unwrap().to_owned();
    let mut restoration = if preview
        .content
        .iter()
        .any(|entry| entry.action == ContentAction::Add)
    {
        Some(portable::Restoration::prepare(
            &tx,
            destination.as_ref().unwrap(),
            &content,
            &preview.content,
        )?)
    } else {
        None
    };
    let result = (|| {
        for (id, p) in &changes {
            tx.execute(
                "INSERT OR REPLACE INTO preferences(id,favorite,authored) VALUES(?,?,?)",
                rusqlite::params![id, p.favorite, p.authored],
            )?;
            let flags = tx.query_row(
                "SELECT favorite,authored FROM preferences WHERE id=?",
                [id],
                |r| Ok((r.get::<_, bool>(0)?, r.get::<_, bool>(1)?)),
            )?;
            if flags != (p.favorite, p.authored) {
                return Err(VerificationFailed);
            }
        }
        if let Some(staged) = &mut restoration {
            staged.publish(&content)?;
        }
        before_commit()?;
        if let Some(staged) = &restoration {
            staged.verify_published(&content)?;
        }
        tx.commit()?;
        Ok(())
    })();
    if let Err(error) = result {
        if let Some(staged) = restoration
            && let Err(staging_folder) = staged.abort(&content)
        {
            tmp.disable_cleanup(true);
            return Err(RecoveryRequired {
                backup_file,
                staging_folder,
            });
        }
        return Err(error);
    }
    tmp.disable_cleanup(true);
    let restored = if let Some(staged) = restoration {
        staged.finish().map_err(|staging_folder| RecoveryRequired {
            backup_file: backup_file.clone(),
            staging_folder,
        })?
    } else {
        0
    };
    Ok(PackageApplied {
        restored,
        settings: preview.settings,
        written: changes.len() as u32,
        backup_file,
        credentials_require_rebinding: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const SETTINGS: PackageSettings = PackageSettings {
        theme: PackageTheme::Dark,
        language: PackageLanguage::Zh,
    };
    fn fixture() -> Connection {
        let db = crate::storage::open(Path::new(":memory:")).unwrap();
        db.execute_batch("INSERT INTO skills VALUES('private-path','raw-config');
        INSERT INTO preferences VALUES('private-path',1,0);
        INSERT INTO quota_snapshots VALUES('agent','secret-token','auth-config','password',1,2);
        INSERT INTO library_items(id,kind,name,relative_path,origin,version,identity) VALUES('lib','skill','sensitive-content','private-root','external-link','1','file');
        INSERT INTO usage_sources VALUES('source','client');
        INSERT INTO usage_records(source_key,record_key,session_id,occurred_at_ms,model,semantics,speed_quality) VALUES('source','record','session-body',1,'prompt-text','test','test');
        INSERT INTO operations(id,target,locator,file_key,config,action,before_version,after_version) VALUES('sensitive-backup','agent','secret-location','key',1,'edit','v1','v2');
        INSERT INTO backups VALUES('sensitive-backup');").unwrap();
        db
    }
    #[test]
    fn allowlist_and_summary() {
        let export = export(&mut fixture(), SETTINGS).unwrap();
        assert_eq!(export.preference_count, 1);
        let package = parse(&export.json).unwrap();
        assert_eq!(package.settings, SETTINGS);
        assert!(package.preferences[0].favorite);
        assert_eq!(
            (package.summary.sessions, package.summary.library_items),
            (1, 1)
        );
        for secret in [
            "private-path",
            "raw-config",
            "secret-token",
            "auth-config",
            "password",
            "sensitive-content",
            "external-link",
            "session-body",
            "prompt-text",
            "sensitive-backup",
            "secret-location",
        ] {
            assert!(!export.json.contains(secret));
        }
    }
    #[test]
    fn reject_invalid_entries() {
        let json = export(&mut fixture(), SETTINGS).unwrap().json;
        for path in [
            "../config",
            "C:/secret",
            "//host/share",
            "a:b",
            "..\\outside",
        ] {
            assert_eq!(
                parse(&json.replace(&digest(b"private-path"), &path.replace('\\', "\\\\")))
                    .unwrap_err(),
                UnsafeEntry
            );
        }
        assert_eq!(
            parse(&json.replace("\"version\":1", "\"version\":2")).unwrap_err(),
            UnsupportedVersion
        );
        assert_eq!(parse("  ").unwrap_err(), EmptyPackage);
        assert_eq!(parse(&"x".repeat(LIMIT + 1)).unwrap_err(), TooLarge);
        for corrupt in [
            "{",
            "{}",
            "null",
            &json.replacen('{', "{\"link\":\"../x\",", 1),
        ] {
            assert_eq!(parse(corrupt).unwrap_err(), CorruptPackage)
        }
    }
    #[test]
    fn failed_write_rolls_back_preferences() {
        let root = tempfile::tempdir().unwrap();
        let mut db = fixture();
        db.execute_batch("INSERT INTO skills VALUES('second','{}'); INSERT INTO preferences VALUES('second',1,1)").unwrap();
        let json = export(&mut db, SETTINGS).unwrap().json;
        db.execute_batch(
            "UPDATE preferences SET favorite=0;
            CREATE TRIGGER bad_write AFTER INSERT ON preferences WHEN NEW.id='second'
            BEGIN UPDATE preferences SET favorite=0 WHERE id='second'; END;",
        )
        .unwrap();
        let p = preview(&mut db, &json, SETTINGS).unwrap();
        assert_eq!(p.overwritten, 2);
        assert_eq!(
            apply(&mut db, root.path(), &json, SETTINGS, &p.revision).unwrap_err(),
            VerificationFailed
        );
        assert_eq!(preview(&mut db, &json, SETTINGS).unwrap().overwritten, 2);
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
    }

    #[test]
    fn mixed_preferences_and_invalid_schema() {
        let mut db = fixture();
        db.execute_batch(
            "INSERT INTO skills VALUES('added','{}'),('unchanged','{}');
            INSERT INTO preferences VALUES('added',1,1),('unchanged',1,0),('missing',1,0)",
        )
        .unwrap();
        let json = export(&mut db, SETTINGS).unwrap().json;
        db.execute_batch("DELETE FROM preferences WHERE id='added'; UPDATE preferences SET favorite=0 WHERE id='private-path'").unwrap();
        let p = preview(&mut db, &json, SETTINGS).unwrap();
        assert_eq!(
            (p.added, p.overwritten, p.unchanged, p.unmatched),
            (1, 1, 1, 1)
        );
        let mut package = parse(&json).unwrap();
        package.preferences.push(package.preferences[0].clone());
        assert_eq!(
            parse(&serde_json::to_string(&package).unwrap()).unwrap_err(),
            UnsafeEntry
        );
        assert_eq!(
            parse(&json.replace("dark", "ultraviolet")).unwrap_err(),
            CorruptPackage
        );
    }

    #[cfg(windows)]
    fn library_fixture() -> (tempfile::TempDir, Connection, PackageExport) {
        use std::fs;
        let root = tempfile::tempdir().unwrap();
        let mut db = crate::storage::open(&root.path().join("skills.db")).unwrap();
        crate::library::create(&db, "example").unwrap();
        let id: String = db
            .query_row("SELECT id FROM library_items", [], |r| r.get(0))
            .unwrap();
        let item = root.path().join("library").join(id);
        fs::write(item.join("README.md"), "portable documentation").unwrap();
        fs::write(item.join("LICENSE"), "api_key=sensitive-sentinel").unwrap();
        fs::write(item.join("auth.json"), "auth-sentinel").unwrap();
        fs::write(item.join("SKILL.md.bak"), "backup-sentinel").unwrap();
        fs::write(item.join("run.ps1"), "script-sentinel").unwrap();
        let export = export(&mut db, SETTINGS).unwrap();
        (root, db, export)
    }

    #[cfg(windows)]
    #[test]
    fn library_roundtrip_and_conflicts() {
        use std::fs;
        let (_source, _db, package) = library_fixture();
        assert_eq!(package.content.len(), 1);
        assert_eq!(package.content[0].files.len(), 2);
        assert!(!package.json.contains("sentinel"));
        let id = &package.content[0].id;
        let root = tempfile::tempdir().unwrap();
        let mut db = crate::storage::open(&root.path().join("skills.db")).unwrap();
        let json = &package.json;
        let p = preview(&mut db, json, SETTINGS).unwrap();
        assert_eq!(p.content[0].action, ContentAction::Add);
        let dir = root.path().join("library").join(id);
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(
            preview(&mut db, json, SETTINGS).unwrap().content[0].action,
            ContentAction::DirectoryConflict
        );
        assert_eq!(
            apply(&mut db, root.path(), json, SETTINGS, &p.revision).unwrap_err(),
            PreviewChanged
        );
        fs::remove_dir(&dir).unwrap();
        let p = preview(&mut db, json, SETTINGS).unwrap();
        let result = apply(&mut db, root.path(), json, SETTINGS, &p.revision).unwrap();
        assert_eq!(result.restored, 1);
        assert_eq!(
            fs::read_to_string(dir.join("README.md")).unwrap(),
            "portable documentation"
        );
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        assert_eq!(export(&mut db, SETTINGS).unwrap().json, *json);
        assert_eq!(
            preview(&mut db, json, SETTINGS).unwrap().content[0].action,
            ContentAction::IdConflict
        );
        let renamed = json.replace(id, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        assert_eq!(
            preview(&mut db, &renamed, SETTINGS).unwrap().content[0].action,
            ContentAction::NameConflict
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM distributions", [], |r| r
                .get::<_, u32>(0))
                .unwrap(),
            0
        );
    }

    #[cfg(windows)]
    #[test]
    fn library_rejects_links_traversal_and_tampering() {
        use std::fs;
        let (root, mut db, package) = library_fixture();
        let json = &package.json;
        for bad in ["../outside", "C:/client", "auth.json", "README.md:ads"] {
            assert_eq!(
                parse(&json.replace("README.md", bad)).unwrap_err(),
                UnsafeEntry
            );
        }
        assert_eq!(
            parse(&json.replace("portable documentation", "tampered documentation")).unwrap_err(),
            VerificationFailed
        );
        let id = &package.content[0].id;
        assert_eq!(
            parse(&json.replace(id, "../escape")).unwrap_err(),
            UnsafeEntry
        );
        let path = root.path().join("library").join(id).join("README.md");
        fs::hard_link(&path, root.path().join("outside")).unwrap();
        assert_eq!(export(&mut db, SETTINGS).unwrap_err(), UnsafeEntry);
        fs::remove_file(&path).unwrap();
        let external = tempfile::tempdir().unwrap();
        junction::create(external.path(), &path).unwrap();
        assert_eq!(export(&mut db, SETTINGS).unwrap_err(), UnsafeEntry);
        fs::remove_dir(&path).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn registered_root_and_plugin_manifest() {
        use std::fs;
        let root = tempfile::tempdir().unwrap();
        let custom = tempfile::tempdir().unwrap();
        let mut db = crate::storage::open(&root.path().join("skills.db")).unwrap();
        crate::library::register(&db, custom.path()).unwrap();
        let plugin = root.path().join("plugin");
        fs::create_dir(&plugin).unwrap();
        fs::write(plugin.join("plugin.json"), r#"{"name":"safe"}"#).unwrap();
        crate::library::import(&db, &plugin).unwrap();
        let package = export(&mut db, SETTINGS).unwrap();
        assert_eq!(package.content.len(), 1);
        let marker = custom
            .path()
            .join(&package.content[0].id)
            .join("plugin.json");
        fs::write(&marker, r#"{"name":"unsafe","command":"run"}"#).unwrap();
        assert!(export(&mut db, SETTINGS).unwrap().content.is_empty());
        fs::write(&marker, vec![b'x'; 512 * 1024 + 1]).unwrap();
        assert_eq!(export(&mut db, SETTINGS).unwrap_err(), TooLarge);
        let settings_only = export_selection(&mut db, SETTINGS, false).unwrap();
        let selected = parse(&settings_only.json).unwrap();
        assert!(selected.content.is_empty());
        assert_eq!(selected.settings, SETTINGS);
        assert_eq!(selected.summary.library_items, 1);
        assert!(!settings_only.json.contains("README.md"));
    }

    #[cfg(windows)]
    #[test]
    fn changed_root_and_client_root_block_restore() {
        let (_source, _db, package) = library_fixture();
        let root = tempfile::tempdir().unwrap();
        let mut db = crate::storage::open(&root.path().join("skills.db")).unwrap();
        let json = &package.json;
        let p = preview(&mut db, json, SETTINGS).unwrap();
        let custom = tempfile::tempdir().unwrap();
        crate::library::register(&db, custom.path()).unwrap();
        assert_eq!(
            apply(&mut db, root.path(), json, SETTINGS, &p.revision).unwrap_err(),
            PreviewChanged
        );
        let client = root.path().join(".codex");
        std::fs::create_dir(&client).unwrap();
        crate::library::register(&db, &client).unwrap();
        assert_eq!(preview(&mut db, json, SETTINGS).unwrap_err(), UnsafeEntry);
        assert_eq!(std::fs::read_dir(client).unwrap().count(), 0);
    }

    #[cfg(windows)]
    #[test]
    fn library_rollback_and_backup_failure() {
        use std::fs;
        let (_source, _db, package) = library_fixture();
        let root = tempfile::tempdir().unwrap();
        let mut db = crate::storage::open(&root.path().join("skills.db")).unwrap();
        let json = &package.json;
        let p = preview(&mut db, json, SETTINGS).unwrap();
        assert_eq!(
            apply(
                &mut db,
                &root.path().join("missing"),
                json,
                SETTINGS,
                &p.revision
            )
            .unwrap_err(),
            BackupFailed
        );
        db.execute_batch("CREATE TRIGGER fail BEFORE INSERT ON library_items BEGIN SELECT RAISE(ABORT,'reject'); END;").unwrap();
        assert_eq!(
            apply(&mut db, root.path(), json, SETTINGS, &p.revision).unwrap_err(),
            Database
        );
        assert_eq!(
            fs::read_dir(root.path().join("library")).unwrap().count(),
            0
        );
        assert!(!fs::read_dir(root.path()).unwrap().any(|f| {
            f.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("before-import-")
        }));
        assert!(export(&mut db, SETTINGS).unwrap().content.is_empty());
    }

    #[test]
    fn preview_apply_and_backup() {
        let root = tempfile::tempdir().unwrap();
        let mut db = fixture();
        let json = export(&mut db, SETTINGS).unwrap().json;
        db.execute_batch("UPDATE preferences SET favorite=0")
            .unwrap();
        let old = PackageSettings {
            theme: PackageTheme::Light,
            ..SETTINGS
        };
        let p = preview(&mut db, &json, old).unwrap();
        assert_eq!(p.overwritten, 1);
        assert!(p.settings_changed);
        assert_eq!(
            apply(&mut db, root.path(), &json, SETTINGS, &p.revision).unwrap_err(),
            PreviewChanged
        );
        db.execute_batch("DELETE FROM preferences").unwrap();
        assert_eq!(
            apply(&mut db, root.path(), &json, old, &p.revision).unwrap_err(),
            PreviewChanged
        );
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
        let p = preview(&mut db, &json, old).unwrap();
        assert_eq!(p.added, 1);
        let result = apply(&mut db, root.path(), &json, old, &p.revision).unwrap();
        assert_eq!(result.written, 1);
        assert_eq!(result.settings, SETTINGS);
        assert!(result.credentials_require_rebinding);
        let before =
            parse(&std::fs::read_to_string(root.path().join(result.backup_file)).unwrap()).unwrap();
        assert_eq!(before.settings, old);
        assert!(before.preferences.is_empty());
        assert_eq!(preview(&mut db, &json, SETTINGS).unwrap().unchanged, 1);
        db.execute_batch("DELETE FROM skills").unwrap();
        assert_eq!(preview(&mut db, &json, SETTINGS).unwrap().unmatched, 1);
    }
    #[cfg(windows)]
    #[test]
    fn import_backups_capture_preferences_without_reading_unrelated_library_documents() {
        use std::fs;
        let (_source, _source_db, package) = library_fixture();
        let root = tempfile::tempdir().unwrap();
        let mut db = crate::storage::open(&root.path().join("skills.db")).unwrap();
        crate::library::create(&db, "existing").unwrap();
        let old_id: String = db
            .query_row("SELECT id FROM library_items", [], |r| r.get(0))
            .unwrap();
        let old = root.path().join("library").join(old_id).join("README.md");
        let sentinel = vec![b'x'; 512 * 1024 + 1];
        fs::write(&old, &sentinel).unwrap();
        assert_eq!(export(&mut db, SETTINGS).unwrap_err(), TooLarge);
        let settings_only = export_selection(&mut db, SETTINGS, false).unwrap();
        let selected = parse(&settings_only.json).unwrap();
        assert!(selected.content.is_empty());
        assert_eq!(selected.settings, SETTINGS);
        assert_eq!(selected.summary.library_items, 1);
        assert!(!settings_only.json.contains("README.md"));
        let p = preview(&mut db, &package.json, SETTINGS).unwrap();
        let applied = apply(&mut db, root.path(), &package.json, SETTINGS, &p.revision).unwrap();
        assert_eq!(applied.restored, 1);
        assert_eq!(fs::read(old).unwrap(), sentinel);
        let before =
            parse(&fs::read_to_string(root.path().join(applied.backup_file)).unwrap()).unwrap();
        assert!(before.content.is_empty());
        assert_eq!(before.summary.library_items, 1);
    }

    #[cfg(windows)]
    #[test]
    fn published_directories_roll_back_and_external_edits_are_retained() {
        use std::fs;
        let (_source, _source_db, package) = library_fixture();
        let root = tempfile::tempdir().unwrap();
        let mut db = crate::storage::open(&root.path().join("skills.db")).unwrap();
        let id = &package.content[0].id;
        let target = root.path().join("library").join(id);
        let p = preview(&mut db, &package.json, SETTINGS).unwrap();
        let failure = apply_checked(
            &mut db,
            root.path(),
            &package.json,
            SETTINGS,
            &p.revision,
            || {
                assert!(target.join("SKILL.md").is_file());
                Err(VerificationFailed)
            },
        )
        .unwrap_err();
        assert_eq!(failure, VerificationFailed);
        assert!(!target.exists());
        assert_eq!(
            fs::read_dir(root.path().join("library")).unwrap().count(),
            0
        );
        let p = preview(&mut db, &package.json, SETTINGS).unwrap();
        let failure = apply_checked(
            &mut db,
            root.path(),
            &package.json,
            SETTINGS,
            &p.revision,
            || {
                fs::write(target.join("external.txt"), "external content").unwrap();
                Ok(())
            },
        )
        .unwrap_err();
        let RecoveryRequired {
            backup_file,
            staging_folder,
        } = failure
        else {
            panic!("unexpected result: {failure:?}");
        };
        assert_eq!(
            fs::read_to_string(target.join("external.txt")).unwrap(),
            "external content"
        );
        assert!(parse(&fs::read_to_string(root.path().join(backup_file)).unwrap()).is_ok());
        assert!(root.path().join("library").join(staging_folder).is_dir());
        assert_eq!(
            db.query_row("SELECT count(*) FROM library_items", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            preview(&mut db, &package.json, SETTINGS).unwrap().content[0].action,
            ContentAction::DirectoryConflict
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_directory_created_after_staging_is_not_replaced() {
        use std::fs;
        let (_source, _source_db, package) = library_fixture();
        let root = tempfile::tempdir().unwrap();
        let mut db = crate::storage::open(&root.path().join("skills.db")).unwrap();
        let tx = db.transaction().unwrap();
        let plan = plan(&tx, &package.json, SETTINGS).unwrap();
        let mut stage = portable::Restoration::prepare(
            &tx,
            plan.destination.as_ref().unwrap(),
            &plan.content,
            &plan.preview.content,
        )
        .unwrap();
        let target = root.path().join("library").join(&package.content[0].id);
        fs::create_dir(&target).unwrap();
        fs::write(target.join("sentinel.txt"), "created after preview").unwrap();
        assert_eq!(stage.publish(&plan.content).unwrap_err(), PreviewChanged);
        stage.abort(&plan.content).unwrap();
        drop(tx);
        assert_eq!(
            fs::read_to_string(target.join("sentinel.txt")).unwrap(),
            "created after preview"
        );
        assert_eq!(
            fs::read_dir(root.path().join("library")).unwrap().count(),
            1
        );
    }

    #[cfg(windows)]
    #[test]
    fn interrupted_child() {
        let Some(root) = std::env::var_os("AGENTDECK_P7_20_INTERRUPTION_FIXTURE") else {
            return;
        };
        let root = std::path::PathBuf::from(root).canonicalize().unwrap();
        assert_eq!(
            root.parent().unwrap(),
            std::env::temp_dir().canonicalize().unwrap()
        );
        assert!(
            root.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("p7-20-interruption-")
        );
        let json = std::fs::read_to_string(root.join("fixture-package.json")).unwrap();
        let mut db = crate::storage::open(&root.join("skills.db")).unwrap();
        let p = preview(&mut db, &json, SETTINGS).unwrap();
        apply_checked(&mut db, &root, &json, SETTINGS, &p.revision, || {
            std::process::exit(73)
        })
        .unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn interruption_before_commit_keeps_a_backup_and_refuses_to_overwrite_the_orphan() {
        use std::fs;
        let (_source, _source_db, package) = library_fixture();
        let root = tempfile::Builder::new()
            .prefix("p7-20-interruption-")
            .tempdir()
            .unwrap();
        fs::write(root.path().join("fixture-package.json"), &package.json).unwrap();
        let db = crate::storage::open(&root.path().join("skills.db")).unwrap();
        crate::library::create(&db, "existing").unwrap();
        drop(db);
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "datapackage::tests::interrupted_child"])
            .env("AGENTDECK_P7_20_INTERRUPTION_FIXTURE", root.path())
            .output()
            .unwrap();
        assert_eq!(
            result.status.code(),
            Some(73),
            "{}",
            String::from_utf8_lossy(&result.stdout)
        );

        let mut db = crate::storage::open(&root.path().join("skills.db")).unwrap();
        let count: u32 = db
            .query_row("SELECT count(*) FROM library_items", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
        let existing_id: String = db
            .query_row(
                "SELECT id FROM library_items WHERE name='existing'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(
            root.path()
                .join("library")
                .join(existing_id)
                .join("SKILL.md")
                .exists()
        );
        let backup = fs::read_dir(root.path())
            .unwrap()
            .map(|f| f.unwrap().path())
            .find(|path| {
                path.file_name()
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .starts_with("before-import-")
            })
            .unwrap();
        assert!(parse(&fs::read_to_string(backup).unwrap()).is_ok());
        let p = preview(&mut db, &package.json, SETTINGS).unwrap();
        assert_eq!(p.content[0].action, ContentAction::DirectoryConflict);
        let candidate = root
            .path()
            .join("library")
            .join(&package.content[0].id)
            .join("SKILL.md");
        let previous = fs::read(&candidate).unwrap();
        assert_eq!(
            apply(&mut db, root.path(), &package.json, SETTINGS, &p.revision)
                .unwrap()
                .restored,
            0
        );
        assert_eq!(fs::read(candidate).unwrap(), previous);
    }
}
