use super::*;
fn fixture() -> (
    tempfile::TempDir,
    Connection,
    PathBuf,
    PathBuf,
    String,
    String,
) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("codex");
    let folder = root.join("skills/probe");
    fs::create_dir_all(&folder).unwrap();
    let skill = folder.join("SKILL.md");
    fs::write(&skill, "\u{feff}old\r\n").unwrap();
    let cfg = root.join("config.toml");
    fs::write(&cfg,"\u{feff}# keep\r\n[foo.\"a.b\"]\r\ns = \"\"\"abc\r\nenabled = true\"\"\"\r\nsecret='PRIVATE_SAMPLE_X'\r\n").unwrap();
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    crate::resources::initialize(&mut db, tmp.path().into(), Some(root)).unwrap();
    let (b, r) = db
        .query_row("SELECT id,skill FROM bindings", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    (tmp, db, skill, cfg, b, r)
}
fn version(p: &Path) -> String {
    digest(&fs::read(p).unwrap())
}
#[test]
fn config_history() {
    let (_tmp, mut db, skill, cfg, b, r) = fixture();
    let old = fs::read_to_string(&cfg).unwrap();
    crate::resources::preference(&db, &r, true, true).unwrap();
    let saved = apply(&mut db, &r, &version(&skill), Change::Save("a\nb")).unwrap();
    assert_eq!(fs::read_to_string(&skill).unwrap(), "\u{feff}a\r\nb\r\n");
    let current: String = db
        .query_row("SELECT skill FROM bindings", [], |r| r.get(0))
        .unwrap();
    let summary = crate::resources::detail(&db, &current).unwrap().summary;
    assert!(summary.favorite && summary.authored);
    assert_eq!(list(&db, Some(&current), 0).unwrap().len(), 1);
    let mut ids = vec![];
    for i in 0..12 {
        let enabled = i % 2 == 1;
        let v = binding_version(&db, &b).unwrap();
        ids.push(apply(&mut db, &b, &v, Change::Toggle(enabled)).unwrap());
        let text = fs::read_to_string(&cfg).unwrap();
        assert!(text.starts_with(&old) && text.ends_with(&format!("enabled = {enabled}\r\n")));
        let state: String = db
            .query_row("SELECT data->>'state' FROM bindings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(state, if enabled { "Enabled" } else { "Disabled" });
    }
    let history = list(&db, Some(&b), 0).unwrap();
    assert_eq!(
        history
            .iter()
            .filter(|x| x.availability == Availability::Available)
            .count(),
        10
    );
    assert!(
        !serde_json::to_string(&history)
            .unwrap()
            .contains("PRIVATE_SAMPLE_X")
    );
    assert!(preview(&db, &saved).is_ok());
    let leaked:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM operations WHERE instr(id||created||target||locator||file_key||action||before_version||after_version,?1)>0)",["PRIVATE_SAMPLE_X"],|r|r.get(0)).unwrap();
    assert!(!leaked);
    let dir = backup::root(&db).unwrap();
    assert_eq!(dir.read_dir().unwrap().count(), 12);
    fs::remove_file(dir.join(&ids[2])).unwrap();
    fs::write(dir.join(&ids[3]), "bad").unwrap();
    let history = list(&db, Some(&b), 0).unwrap();
    assert_eq!(history[9].availability, Availability::Missing);
    assert_eq!(history[8].availability, Availability::Corrupted);
    assert!(matches!(
        apply(&mut db, &ids[2], &version(&cfg), Change::Restore(true)),
        Err(Missing)
    ));
    assert!(matches!(
        apply(&mut db, &ids[3], &version(&cfg), Change::Restore(true)),
        Err(Corrupted)
    ));
}
#[test]
fn restore() {
    let (_tmp, mut db, p, _, _, r) = fixture();
    let v = version(&p);
    let id = apply(&mut db, &r, &v, Change::Save("new")).unwrap();
    let undo = apply(&mut db, &id, &version(&p), Change::Restore(false)).unwrap();
    assert_eq!(version(&p), v);
    fs::write(&p, "external").unwrap();
    assert!(preview(&db, &undo).unwrap().external_change);
    assert!(matches!(
        apply(&mut db, &undo, &version(&p), Change::Restore(false)),
        Err(ExternalConflict(_))
    ));
    assert!(matches!(
        apply(&mut db, &undo, &v, Change::Restore(true)),
        Err(Conflict(_))
    ));
    let redo = apply(&mut db, &undo, &version(&p), Change::Restore(true)).unwrap();
    assert_eq!(source(&db, &redo).unwrap().2, "external");
    assert_eq!(list(&db, None, 0).unwrap().len(), 3);
}
#[test]
fn invalid_and_blocked() {
    let (tmp, mut db, p, cfg, b, r) = fixture();
    let v = version(&p);
    fs::write(&p, "external").unwrap();
    assert!(matches!(
        apply(&mut db, &r, &v, Change::Save("new")),
        Err(Conflict(_))
    ));
    let m = p.metadata().unwrap().modified().unwrap();
    fs::rename(tmp.path().join("backups"), tmp.path().join("saved")).unwrap();
    fs::write(tmp.path().join("backups"), "blocked").unwrap();
    assert!(matches!(
        apply(&mut db, &r, &version(&p), Change::Save("new")),
        Err(BackupFailed)
    ));
    assert_eq!(m, p.metadata().unwrap().modified().unwrap());
    assert_eq!(fs::read(&p).unwrap(), b"external");
    fs::remove_file(tmp.path().join("backups")).unwrap();
    fs::rename(tmp.path().join("saved"), tmp.path().join("backups")).unwrap();
    for s in ["[bad", "[[skills.config]]\npath='relative'\nenabled=true"] {
        fs::write(&cfg, s).unwrap();
        let token_for_invalid = token(&db, s).unwrap();
        assert!(matches!(
            apply(&mut db, &b, &token_for_invalid, Change::Toggle(false)),
            Err(InvalidConfig)
        ));
        assert_eq!(fs::read(&cfg).unwrap(), s.as_bytes());
    }
}
#[test]
fn formats() {
    for (path, text) in [
        ("a.toml", "foo=42"),
        ("a.json", "{}"),
        ("a.yaml", "foo: bar"),
    ] {
        let t = Target {
            path: path.into(),
            entry: None,
            locator: String::new(),
        };
        t.validate(text).unwrap();
        assert!(matches!(t.validate("[bad"), Err(InvalidConfig)));
    }
}

#[test]
fn indexed_formats() {
    for (name, old, new) in [
        ("a.toml", "foo=42", "foo=23"),
        ("a.json", "{}", "[2]"),
        ("a.yaml", "foo: bar", "a: 2"),
    ] {
        let (tmp, mut db, _, _, _, _) = fixture();
        let p = tmp.path().join(name);
        fs::write(&p, format!("\u{feff}{old}\r\n")).unwrap();
        let data = serde_json::json!({"storage":"Native","origin":"User","target":p});
        db.execute(
            "INSERT INTO local_entries VALUES('b','r','agent',NULL,?)",
            [data.to_string()],
        )
        .unwrap();
        let v = token(&db, &fs::read_to_string(&p).unwrap()).unwrap();
        assert!(matches!(
            apply(&mut db, "r", &v, Change::Save("[bad")),
            Err(InvalidConfig)
        ));
        assert_eq!(v, token(&db, &fs::read_to_string(&p).unwrap()).unwrap());
        let op = apply(&mut db, "r", &v, Change::Save(new)).unwrap();
        let journal = history(&db, None, 0, Some(&op)).unwrap().pop().unwrap();
        assert_eq!(journal.before_version, v);
        assert_eq!(
            journal.after_version,
            token(&db, &fs::read_to_string(&p).unwrap()).unwrap()
        );
        assert_eq!(fs::read_to_string(p).unwrap(), format!("\u{feff}{new}\r\n"));
    }
}
#[cfg(windows)]
#[test]
fn long_path_and_duplicates() {
    let (_tmp, mut db, p, cfg, b, _) = fixture();
    let entry = p.to_str().unwrap().to_uppercase().replace('\\', "/");
    let text = format!("[[skills.config]]\npath='{entry}'\nenabled = true # note\n");
    fs::write(&cfg, &text).unwrap();
    let v = binding_version(&db, &b).unwrap();
    apply(&mut db, &b, &v, Change::Toggle(false)).unwrap();
    assert_eq!(
        fs::read_to_string(&cfg).unwrap(),
        text.replace("true", "false")
    );
    fs::write(&cfg, text.repeat(2)).unwrap();
    let v = token(&db, &fs::read_to_string(&cfg).unwrap()).unwrap();
    assert!(matches!(
        apply(&mut db, &b, &v, Change::Toggle(false)),
        Err(InvalidConfig)
    ));
    assert_eq!(token(&db, &fs::read_to_string(&cfg).unwrap()).unwrap(), v);
}
#[cfg(windows)]
#[test]
fn junction_denied() {
    let (tmp, mut db, p, _, _, r) = fixture();
    let parent = p.parent().unwrap();
    let dest = tmp.path().join("moved");
    fs::rename(parent, &dest).unwrap();
    junction::create(&dest, parent).unwrap();
    assert!(matches!(
        apply(&mut db, &r, &version(&p), Change::Save("changed")),
        Err(UnsafeTarget)
    ));
    junction::delete(parent).unwrap();
}

fn read_only_preview(db: &Connection, id: &str, path: &Path) -> Preview {
    let archive = backup::location(db).unwrap().join(id);
    let snapshot = || {
        [path, archive.as_path()].map(|p| (version(p), p.metadata().unwrap().modified().unwrap()))
    };
    let before = snapshot();
    let writes = db.total_changes();
    let result = preview(db, id).unwrap();
    assert_eq!(writes, db.total_changes());
    assert_eq!(snapshot(), before);
    result
}
#[test]
fn preview_markdown_direction() {
    let (_tmp, mut db, p, _, _, r) = fixture();
    let old = "same\r\nrestore\r\n";
    fs::write(&p, old).unwrap();
    let id = apply(&mut db, &r, &version(&p), Change::Save("edited")).unwrap();
    fs::write(&p, "same\r\nexternal\n").unwrap();
    let result = read_only_preview(&db, &id, &p);
    assert!(result.external_change && !result.redacted);
    assert_eq!(
        result.current_version.as_deref(),
        Some(version(&p).as_str())
    );
    assert_eq!(result.changed_lines, 1);
    assert_eq!(
        serde_json::to_value(&result.changes).unwrap(),
        serde_json::json!([{"left_line":2,"right_line":2,"removed":"external\n","added":"restore\r\n"}])
    );
    fs::write(&p, old).unwrap();
    let same = read_only_preview(&db, &id, &p);
    assert!(same.external_change && same.changes.is_empty());
    fs::write(&p, [0xff]).unwrap();
    assert!(matches!(preview(&db, &id), Err(InvalidConfig)));
    fs::write(backup::location(&db).unwrap().join(&id), [0xff]).unwrap();
    assert!(matches!(preview(&db, &id), Err(Corrupted)));
}
fn masked(result: &Preview, current: &str, backup: &str) {
    assert!(result.current_version.is_none());
    assert!(result.external_change && result.redacted && !result.changes.is_empty());
    let json = serde_json::to_string(result).unwrap();
    for secret in ["PRIVATE_SAMPLE_X", "SECOND_SECRET_Y", current, backup] {
        assert!(!json.contains(secret) && !json.contains(&digest(secret.as_bytes())));
    }
    assert!(json.contains("[REDACTED:current]") && json.contains("[REDACTED:backup]"));
}
#[test]
fn preview_config_masks_secrets() {
    let (_tmp, mut db, _, p, b, _) = fixture();
    let old = fs::read_to_string(&p).unwrap();
    let v = binding_version(&db, &b).unwrap();
    let id = apply(&mut db, &b, &v, Change::Toggle(false)).unwrap();
    let current = old.replace("PRIVATE_SAMPLE_X", "SECOND_SECRET_Y");
    fs::write(&p, &current).unwrap();
    let result = read_only_preview(&db, &id, &p);
    masked(&result, &current, &old);
    assert_eq!(result.changes[0].removed, "[REDACTED:current]\r\n");
    assert_eq!(result.changes[0].added, "[REDACTED:backup]\r\n");
    fs::write(&p, old).unwrap();
    let same = read_only_preview(&db, &id, &p);
    assert!(same.current_version.is_none());
    assert!(same.external_change && same.redacted && same.changes.is_empty());
}
#[test]
fn preview_non_markdown_masks_unknown_lines() {
    for name in ["a.json", "a.yaml", "a.yml", "a.toml", "a.conf"] {
        let path = Path::new(name);
        let current = "token=SECOND_SECRET_Y\n";
        let backup = "token=PRIVATE_SAMPLE_X\n";
        masked(
            &diff(path, current, backup, "other").unwrap(),
            current,
            backup,
        );
        assert!(
            diff(path, current, current, "other")
                .unwrap()
                .changes
                .is_empty()
        );
        let add = diff(path, "", backup, "other").unwrap();
        assert_eq!(add.changes[0].removed, "[absent]");
        assert_eq!(add.changes[0].added, "[REDACTED:backup]\n");
        let delete = diff(path, current, "", "other").unwrap();
        assert_eq!(delete.changes[0].added, "[absent]");
    }
}

#[test]
fn sensitive_versions_never_reach_sqlite_or_ipc() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join(".codex");
    let skill = root.join("skills/test");
    fs::create_dir_all(&skill).unwrap();
    fs::write(
        skill.join("SKILL.md"),
        "---\nname: test\ndescription: fixture\n---\n",
    )
    .unwrap();
    let cfg = root.join("config.toml");
    let path = tmp.path().join("skills.db");
    let original = "[mcp_servers.sample]\ncommand = \"PRIVATE_SAMPLE_X\"\n";
    fs::write(&cfg, original).unwrap();
    let mut db = crate::storage::open(&path).unwrap();
    let agents = crate::resources::initialize(&mut db, tmp.path().into(), None).unwrap();
    let binding: String = db
        .query_row("SELECT id FROM bindings", [], |r| r.get(0))
        .unwrap();
    let mut forbidden = vec![
        "PRIVATE_SAMPLE_X".to_owned(),
        "SECOND_SECRET_Y".to_owned(),
        digest(b"PRIVATE_SAMPLE_X"),
        digest(b"SECOND_SECRET_Y"),
        digest(original.as_bytes()),
    ];
    let clean = |bytes: &[u8], needles: &[String]| {
        for item in needles {
            assert!(!bytes.windows(item.len()).any(|s| s == item.as_bytes()))
        }
    };
    clean(&fs::read(&path).unwrap(), &forbidden);
    let initial = binding_version(&db, &binding).unwrap();
    assert!(initial.starts_with("v1:"));
    let toggle = apply(&mut db, &binding, &initial, Change::Toggle(false)).unwrap();
    forbidden.push(version(&cfg));
    let before = db.total_changes();
    crate::resources::refresh(&mut db, &agents).unwrap();
    assert_eq!(before, db.total_changes());
    let current = binding_version(&db, &binding).unwrap();
    let stale = apply(&mut db, &binding, &initial, Change::Toggle(true)).unwrap_err();
    assert!(matches!(&stale,Conflict(v) if v==&current));
    clean(&serde_json::to_vec(&stale).unwrap(), &forbidden);
    let mcp: String = db
        .query_row(
            "SELECT id FROM local_entries WHERE data->>'kind'='Mcp'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(meta(&db, &mcp).unwrap().token, current);
    let edit = Edit::Command("SECOND_SECRET_Y".into());
    apply(&mut db, &mcp, &current, Change::Mcp(&edit)).unwrap();
    forbidden.push(version(&cfg));
    clean(&fs::read(&path).unwrap(), &forbidden);
    let latest = config_token(&db, &toggle).unwrap();
    let conflict = apply(&mut db, &toggle, &latest, Change::Restore(false)).unwrap_err();
    assert!(matches!(&conflict,ExternalConflict(v) if v==&latest));
    clean(&serde_json::to_vec(&conflict).unwrap(), &forbidden);
    apply(&mut db, &toggle, &latest, Change::Restore(true)).unwrap();
    assert!(fs::read_to_string(&cfg).unwrap() == original);
    let journal = list(&db, None, 0).unwrap();
    assert_eq!(journal.len(), 3);
    clean(&serde_json::to_vec(&journal).unwrap(), &forbidden);
    assert_eq!(db.query_row("SELECT count(*) FROM operations WHERE before_version LIKE 'v1:%' AND after_version LIKE 'v1:%'",[],|r|r.get::<_,u32>(0)).unwrap(),3);
    drop(db);
    clean(&fs::read(path).unwrap(), &forbidden);
}
#[test]
fn cache_alone_prevents_key_replacement() {
    let (tmp, mut db, _, _, _, _) = fixture();
    let agents = crate::resources::agents(&db).unwrap();
    let key = tmp.path().join("backups/version.key");
    fs::rename(&key, tmp.path().join("saved.key")).unwrap();
    assert!(crate::resources::refresh(&mut db, &agents).is_err());
    assert!(crate::resources::rebuild(&mut db, agents).is_err());
    assert!(!key.exists());
}

#[test]
fn batch_toggles_share_only_verified_versions() {
    use crate::library::batch::{self, BatchStatus, ToggleRequest};
    let (_tmp, mut db, skill, cfg, b, _) = fixture();
    let dir = skill.parent().unwrap().with_file_name("other");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("SKILL.md"), "other").unwrap();
    crate::resources::refresh_registered(&mut db).unwrap();
    let other: String = db
        .query_row("SELECT id FROM bindings WHERE id!=?", [&b], |r| r.get(0))
        .unwrap();
    let initial = binding_version(&db, &b).unwrap();
    let items = [b, other]
        .into_iter()
        .map(|id| ToggleRequest {
            binding_id: id,
            expected_version: initial.clone(),
            enabled: false,
        })
        .collect();
    let result = batch::toggle(&mut db, items);
    assert!(result.iter().all(|r| r.status == BatchStatus::Succeeded));
    let saved = fs::read_to_string(&cfg).unwrap();
    assert_eq!(saved.matches("enabled = false").count(), 2);
    let ops = db
        .prepare("SELECT id FROM operations ORDER BY rowid DESC")
        .unwrap()
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .collect::<std::result::Result<Vec<_>, _>>()
        .unwrap();
    assert!(preview(&db, &ops[1]).unwrap().external_change);
    for op in ops {
        let current = config_token(&db, &op).unwrap();
        apply(&mut db, &op, &current, Change::Restore(false)).unwrap();
    }
    assert_eq!(
        token(&db, &fs::read_to_string(cfg).unwrap()).unwrap(),
        initial
    );
}
