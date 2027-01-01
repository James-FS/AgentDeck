use super::*;
use std::fs;

const SKILL: &str =
    "\u{feff}---\r\nname: sample\r\ndescription: >-\r\n  first\r\n  line\r\n---\r\n# Example";
fn fixture(root: &Path, name: &str, body: &str) -> PathBuf {
    let dir = root.join("skills").join(name);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("SKILL.md");
    fs::write(&file, body).unwrap();
    file
}

#[test]
fn snapshot_identity_and_preferences() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("codex");
    let file = fixture(&root, "probe", SKILL);
    let copy = fixture(&root, "copy", SKILL);
    let builtin = fixture(&root, ".system/internal", SKILL);
    let bad = fixture(&root, "broken", "---\nname: [\n---");
    fs::create_dir(root.join("skills/missing")).unwrap();
    let cfg = root.join("config.toml");
    let config = format!(
        "[[skills.config]]\npath = '{}'\nenabled = false\n[env]\ntoken='AGENTDECK_SECRET_SENTINEL'",
        if cfg!(windows) {
            file.display().to_string().to_uppercase()
        } else {
            file.display().to_string()
        }
    );
    fs::write(&cfg, &config).unwrap();
    let db_path = tmp.path().join("index.db");
    let mut db = crate::storage::open(&db_path).unwrap();
    let agent = codex::discover(root.clone(), Discovery::Environment)
        .unwrap()
        .unwrap();
    rebuild(&mut db, vec![agent.clone()]).unwrap();
    let page = list(&db, Filter::default()).unwrap();
    assert_eq!(page.items.len(), 3);
    let group = page.items.iter().find(|x| x.name == "sample").unwrap();
    assert_eq!(group.ids.len(), 2);
    for id in &group.ids {
        assert_eq!(group.copy_clients[id], [Client::Codex]);
    }
    let details: Vec<_> = group
        .ids
        .iter()
        .map(|id| detail(&db, id).unwrap())
        .collect();
    let disabled = details
        .iter()
        .find(|x| x.bindings[0].state == ConfigState::Disabled)
        .unwrap();
    assert_eq!(disabled.summary.description, "first line");
    assert_eq!(
        disabled.summary.path,
        file.canonicalize().unwrap().to_str().unwrap()
    );
    assert!(page.items.iter().any(|x| x.status == FileStatus::Invalid));
    assert!(page.items.iter().any(|x| x.status == FileStatus::Missing));
    let id = &disabled.summary.id;
    preference(&db, id, true, true).unwrap();
    drop(db);
    let mut db = crate::storage::open(&db_path).unwrap();
    rebuild(&mut db, vec![agent.clone()]).unwrap();
    assert_eq!(
        list(
            &db,
            Filter {
                favorite: true,
                authored: true,
                ..Default::default()
            }
        )
        .unwrap()
        .items[0]
            .ids,
        std::slice::from_ref(id)
    );
    assert_eq!(
        list(
            &db,
            Filter {
                source: Some(Source::Builtin),
                ..Default::default()
            }
        )
        .unwrap()
        .items
        .len(),
        1
    );
    assert_eq!(
        list(
            &db,
            Filter {
                keyword: "FIRST".into(),
                ..Default::default()
            }
        )
        .unwrap()
        .items
        .len(),
        1
    );
    assert!(
        !fs::read(&db_path)
            .unwrap()
            .windows(b"AGENTDECK_SECRET_SENTINEL".len())
            .any(|s| s == b"AGENTDECK_SECRET_SENTINEL")
    );
    for (path, expected) in [
        (file, SKILL),
        (copy, SKILL),
        (builtin, SKILL),
        (bad, "---\nname: [\n---"),
        (cfg.clone(), config.as_str()),
    ] {
        assert_eq!(fs::read(path).unwrap(), expected.as_bytes());
    }
    fs::write(cfg, "[broken").unwrap();
    assert!(matches!(
        rebuild(&mut db, vec![agent]),
        Err(Failure {
            kind: IndexError::InvalidConfig,
            ..
        })
    ));
    assert!(detail(&db, id).unwrap().summary.favorite);
}

#[cfg(windows)]
#[test]
fn shared_directory_preserves_both_bindings() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("a");
    let b = tmp.path().join("b");
    let file = fixture(&a, "probe", SKILL);
    fs::create_dir_all(b.join("skills")).unwrap();
    junction::create(file.parent().unwrap(), b.join("skills/linked")).unwrap();
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    let agents = [a, b]
        .into_iter()
        .map(|root| codex::discover(root, Discovery::Manual).unwrap().unwrap())
        .collect();
    rebuild(&mut db, agents).unwrap();
    let page = list(&db, Filter::default()).unwrap();
    assert_eq!(page.items[0].ids.len(), 1);
    let data = detail(&db, &page.items[0].ids[0]).unwrap();
    assert_eq!(data.bindings.len(), 2);
    assert_ne!(data.bindings[0].instance_id, data.bindings[1].instance_id);
    assert_eq!(fs::read(file).unwrap(), SKILL.as_bytes());
}

#[test]
fn discovery_paging_and_independent_versions() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().to_path_buf();
    let mut db = crate::storage::open(&home.join("index.db")).unwrap();
    assert!(discover(&db, home.clone(), None, None).unwrap().is_empty());
    let default = home.join(".codex");
    let custom = home.join("manual");
    let env = home.join("environment");
    fixture(&default, "a", SKILL);
    fixture(&custom, "b", &format!("{SKILL}\nchange"));
    for i in 0..51 {
        fixture(
            &env,
            &format!("sample{i}"),
            &SKILL.replace("sample", &format!("skill{i}")),
        );
    }
    let agents = discover(
        &db,
        home.clone(),
        None,
        Some(Registration {
            client: Client::Codex,
            root: custom,
        }),
    )
    .unwrap();
    assert_eq!(agents[0].discovery, Discovery::DefaultHome);
    assert_eq!(agents[1].discovery, Discovery::Manual);
    rebuild(&mut db, agents).unwrap();
    assert_eq!(list(&db, Filter::default()).unwrap().items.len(), 2);
    let agents = discover(&db, home.clone(), Some(env), None).unwrap();
    assert_eq!(agents.len(), 2);
    assert_eq!(agents[0].discovery, Discovery::Environment);
    let instance = Some(agents[0].id.clone());
    rebuild(&mut db, agents).unwrap();
    let page = list(
        &db,
        Filter {
            instance: instance.clone(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(page.items.len(), 50);
    let last = list(
        &db,
        Filter {
            instance,
            offset: page.next.unwrap(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(last.items.len(), 1);
    assert_eq!(last.next, None);
    assert!(matches!(detail(&db, "fake"), Err(IndexError::NotFound)));
    assert!(matches!(
        preference(&db, "fake", true, false),
        Err(IndexError::NotFound)
    ));
    assert!(matches!(
        discover(
            &db,
            home,
            None,
            Some(Registration {
                client: Client::Codex,
                root: "relative".into()
            })
        ),
        Err(Failure {
            kind: IndexError::InvalidRoot,
            ..
        })
    ));
}
#[cfg(windows)]
#[test]
fn read_denied_is_not_an_empty_scan() {
    let tmp = tempfile::tempdir().unwrap();
    let file = fixture(tmp.path(), "test", SKILL);
    let agent = codex::discover(tmp.path().to_path_buf(), Discovery::Manual)
        .unwrap()
        .unwrap();
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    let acl = |file: &Path, operation: &str, principal: &str| {
        assert!(
            std::process::Command::new("icacls")
                .arg(file)
                .args([operation, principal])
                .status()
                .unwrap()
                .success()
        )
    };
    acl(&file, "/deny", "*S-1-1-0:(RD)");
    let result = rebuild(&mut db, vec![agent.clone()]);
    acl(&file, "/remove:d", "*S-1-1-0");
    let failure = result.unwrap_err();
    assert!(matches!(failure.kind, IndexError::PermissionDenied));
    assert!(failure.context.contains("SKILL.md"));
    assert_eq!(fs::read(&file).unwrap(), SKILL.as_bytes());
    assert!(agents(&db).unwrap().is_empty());
    let config = tmp.path().join("config.toml");
    fs::write(&config, "[skills]\nconfig=[]\n").unwrap();
    let known = vec![agent];
    refresh(&mut db, &known).unwrap();
    let id = list(&db, Filter::default()).unwrap().items[0].ids[0].clone();
    for (input, label) in [(&file, "SKILL.md"), (&config, "config.toml")] {
        acl(input, "/deny", "*S-1-1-0:(RD)");
        let result = refresh(&mut db, &known);
        acl(input, "/remove:d", "*S-1-1-0");
        let error = result.unwrap_err();
        assert!(matches!(error.kind, IndexError::PermissionDenied));
        assert!(error.context.contains(label));
        assert_eq!(
            detail(&db, &id).unwrap().summary.version,
            Some(digest(SKILL.as_bytes()))
        );
    }
}

#[test]
fn rejects_unknown_database_version() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("index.db");
    let db = crate::storage::open(&path).unwrap();
    db.pragma_update(None, "user_version", 99).unwrap();
    drop(db);
    assert!(matches!(
        crate::storage::open(&path).map_err(IndexError::from),
        Err(IndexError::Database)
    ));
}

#[test]
fn snapshot_is_initialized_once_even_when_empty() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().to_path_buf();
    let path = home.join("index.db");
    let mut db = crate::storage::open(&path).unwrap();
    assert!(initialize(&mut db, home.clone(), None).unwrap().is_empty());
    let root = home.join(".codex");
    fixture(&root, "new", SKILL);
    drop(db);
    let mut db = crate::storage::open(&path).unwrap();
    assert!(initialize(&mut db, home.clone(), None).unwrap().is_empty());
    let agents = discover(&db, home.clone(), None, None).unwrap();
    rebuild(&mut db, agents.clone()).unwrap();
    let id = list(&db, Filter::default()).unwrap().items[0].ids[0].clone();
    fs::write(
        root.join("config.toml"),
        "invalid = [AGENTDECK_SECRET_SENTINEL",
    )
    .unwrap();
    assert_eq!(initialize(&mut db, home, None).unwrap().len(), 1);
    let failure = rebuild(&mut db, agents).unwrap_err();
    assert!(failure.context.contains("config.toml"));
    assert!(
        !serde_json::to_string(&failure)
            .unwrap()
            .contains("SENTINEL")
    );
    assert_eq!(detail(&db, &id).unwrap().summary.id, id);
}

#[test]
fn hard_links_share_identity_but_copies_do_not() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().to_path_buf();
    let root = home.join(".codex");
    let file = fixture(&root, "first", SKILL);
    let copy = fixture(&root, "copy", SKILL);
    let linked = root.join("skills/linked/SKILL.md");
    fs::create_dir(linked.parent().unwrap()).unwrap();
    fs::hard_link(&file, &linked).unwrap();
    let mut db = crate::storage::open(&home.join("index.db")).unwrap();
    let agents = initialize(&mut db, home, None).unwrap();
    let page = list(&db, Filter::default()).unwrap();
    assert_eq!(page.items.len(), 1);
    let ids = &page.items[0].ids;
    assert_eq!(ids.len(), 2);
    let rows: Vec<_> = ids.iter().map(|id| detail(&db, id).unwrap()).collect();
    let shared = rows.iter().find(|r| r.bindings.len() == 2).unwrap();
    let independent = rows.iter().find(|r| r.bindings.len() == 1).unwrap();
    assert_ne!(shared.summary.id, independent.summary.id);
    for path in [&file, &linked] {
        assert!(
            shared
                .bindings
                .iter()
                .any(|b| Path::new(&b.target) == path.canonicalize().unwrap())
        );
    }
    assert_eq!(
        Path::new(&independent.summary.path),
        copy.canonicalize().unwrap()
    );
    rebuild(&mut db, agents).unwrap();
    assert_eq!(&list(&db, Filter::default()).unwrap().items[0].ids, ids);
}

#[test]
fn v1_snapshot_is_read_before_explicit_reindex_and_preferences_follow_the_file() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().to_path_buf();
    let path = home.join("index.db");
    let file = fixture(&home.join(".codex"), "fixture", SKILL);
    let legacy_id = format!("skill:{}", file.canonicalize().unwrap().display());
    let mut db = crate::storage::open(&path).unwrap();
    initialize(&mut db, home.clone(), None).unwrap();
    // Recreate v1 path keys on the disposable fixture only.
    db.execute_batch(
        "DROP TABLE skill_snapshot; PRAGMA user_version=1; PRAGMA defer_foreign_keys=ON; BEGIN;",
    )
    .unwrap();
    db.execute(
        "UPDATE skills SET id=?1,data=json_set(data,'$.id',?1)",
        [&legacy_id],
    )
    .unwrap();
    db.execute("UPDATE bindings SET skill=?1", [&legacy_id])
        .unwrap();
    db.execute_batch("COMMIT").unwrap();
    preference(&db, &legacy_id, true, true).unwrap();
    db.execute_batch("DROP TABLE usage_turns; DROP TABLE document_templates; DROP TABLE instruction_templates; DROP TABLE project_documents; DROP TABLE mcp_distributions; DROP TABLE registered_folders; DROP VIEW usage_sessions; DROP TABLE usage_records; DROP TABLE usage_baselines; DROP TABLE usage_cursors; DROP TABLE usage_sources; DROP TABLE usage_exclusions; DROP TABLE quota_authorizations; DROP TABLE quota_snapshots; DROP TABLE distributions; DROP TABLE library_items; DROP TABLE library_root; DROP TABLE backups; DROP TABLE operations; DROP TABLE registered_projects; DROP TABLE local_entries")
        .unwrap();
    drop(db);
    let mut db = crate::storage::open(&path).unwrap();
    let agents = initialize(&mut db, home, None).unwrap();
    assert!(detail(&db, &legacy_id).unwrap().summary.favorite);
    rebuild(&mut db, agents).unwrap();
    let page = list(
        &db,
        Filter {
            favorite: true,
            authored: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(page.items.len(), 1);
    assert_ne!(page.items[0].ids[0], legacy_id);
}

#[cfg(windows)]
#[test]
fn long_paths_preserve_disabled_config_across_prefix_case_and_slashes() {
    let tmp = tempfile::tempdir().unwrap();
    // A short runner temp path must not turn the long path into a component
    // that exceeds the filesystem's per-name limit.
    let root = tmp.path().join("parent".repeat(16)).join(".codex");
    let name = "a".repeat(
        353 - root
            .join("skills/a/SKILL.md")
            .to_str()
            .unwrap()
            .trim_start_matches(r"\\?\")
            .len()
            + 1,
    );
    let path = fixture(&root, &name, SKILL);
    let canonical = path.canonicalize().unwrap();
    let extended = canonical.to_str().unwrap();
    let plain = extended.strip_prefix(r"\\?\").unwrap();
    assert_eq!(plain.len(), 353);
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    let agent = codex::discover(root.clone(), Discovery::DefaultHome)
        .unwrap()
        .unwrap();
    for configured in [
        plain.to_string(),
        extended.to_string(),
        plain.to_uppercase().replace('\\', "/"),
        extended.to_uppercase().replace('\\', "/"),
    ] {
        let config = format!("[[skills.config]]\npath = '{configured}'\nenabled = false\n");
        fs::write(root.join("config.toml"), &config).unwrap();
        refresh(&mut db, std::slice::from_ref(&agent)).unwrap();
        let page = list(&db, Filter::default()).unwrap();
        let item = detail(&db, &page.items[0].ids[0]).unwrap();
        assert_eq!(
            item.bindings[0].state,
            ConfigState::Disabled,
            "{configured}"
        );
        assert_eq!(fs::read(&path).unwrap(), SKILL.as_bytes());
        assert_eq!(
            fs::read_to_string(root.join("config.toml")).unwrap(),
            config
        );
    }
}

#[test]
fn refresh_reuses_unchanged_metadata_and_reconciles_only_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().to_path_buf();
    let root = home.join(".codex");
    let file = fixture(&root, "keep", SKILL);
    let removed = fixture(&root, "remove", &SKILL.replace("sample", "remove"));
    let mut db = crate::storage::open(&home.join("index.db")).unwrap();
    let agents = initialize(&mut db, home, None).unwrap();
    let id = list(
        &db,
        Filter {
            keyword: "sample".into(),
            ..Default::default()
        },
    )
    .unwrap()
    .items[0]
        .ids[0]
        .clone();
    preference(&db, &id, true, true).unwrap();
    // A deliberately distinct cached field proves that refresh doesn't reparse unchanged bytes.
    db.execute(
        "UPDATE skills SET data=json_set(data,'$.description','cached') WHERE id=?1",
        [&id],
    )
    .unwrap();
    let before = db.total_changes();
    refresh(&mut db, &agents).unwrap();
    assert_eq!(db.total_changes(), before);
    assert_eq!(detail(&db, &id).unwrap().summary.description, "cached");
    rebuild(&mut db, agents.clone()).unwrap();
    assert_eq!(detail(&db, &id).unwrap().summary.description, "first line");
    fs::write(&file, SKILL.replace("first", "changed")).unwrap();
    fs::remove_file(&removed).unwrap();
    fs::remove_dir(removed.parent().unwrap()).unwrap();
    fixture(&root, "new", &SKILL.replace("sample", "added"));
    refresh(&mut db, &agents).unwrap();
    let row = detail(&db, &id).unwrap();
    assert!(row.summary.favorite && row.summary.authored);
    assert_eq!(row.summary.description, "changed line");
    assert_eq!(row.bindings.len(), 1);
    let page = list(&db, Filter::default()).unwrap();
    assert_eq!(
        page.items
            .iter()
            .map(|g| g.name.as_str())
            .collect::<Vec<_>>(),
        ["added", "sample"]
    );
    let count = db.total_changes();
    refresh(&mut db, &agents).unwrap();
    assert_eq!(db.total_changes(), count);
    fs::write(root.join("config.toml"), "[broken").unwrap();
    assert!(matches!(
        refresh(&mut db, &agents),
        Err(Failure {
            kind: IndexError::InvalidConfig,
            ..
        })
    ));
    assert_eq!(
        detail(&db, &id).unwrap().summary.description,
        "changed line"
    );
}

#[test]
fn equal_size_restored_mtime_detects_skill_and_config_edits() {
    fn overwrite(path: &Path, text: &str) {
        let before = fs::metadata(path).unwrap();
        let time = before.modified().unwrap();
        assert_eq!(before.len(), text.len() as u64);
        assert_ne!(fs::read(path).unwrap(), text.as_bytes());
        fs::write(path, text).unwrap();
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(time)
            .unwrap();
        let after = fs::metadata(path).unwrap();
        assert_eq!(
            (after.len(), after.modified().unwrap()),
            (before.len(), time)
        );
    }
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().to_path_buf();
    let root = home.join(".codex");
    let file = fixture(&root, "probe", SKILL);
    let config = root.join("config.toml");
    let disabled = format!(
        "[[skills.config]]\npath = '{}'\nenabled = false\n",
        file.display()
    );
    let enabled = disabled.replace("false", "true ");
    fs::write(&config, &disabled).unwrap();
    let path = home.join("index.db");
    let mut db = crate::storage::open(&path).unwrap();
    let agents = initialize(&mut db, home.clone(), None).unwrap();
    let id = list(&db, Filter::default()).unwrap().items[0].ids[0].clone();
    preference(&db, &id, true, true).unwrap();
    let entry = detail(&db, &id).unwrap();
    assert_eq!(entry.bindings[0].state, ConfigState::Disabled);
    let binding = &entry.bindings[0].id;
    for (word, control, state) in [
        ("other", &enabled, ConfigState::Enabled),
        ("final", &disabled, ConfigState::Disabled),
    ] {
        let next = SKILL.replace("first", word);
        overwrite(&file, &next);
        overwrite(&config, control);
        drop(db);
        db = crate::storage::open(&path).unwrap();
        refresh(&mut db, &agents).unwrap();
        let item = detail(&db, &id).unwrap();
        assert_eq!(item.summary.description, format!("{word} line"));
        assert_eq!(item.summary.version, Some(digest(next.as_bytes())));
        assert!(item.summary.authored && item.summary.favorite);
        assert_eq!(item.bindings.len(), 1);
        assert_eq!(&item.bindings[0].id, binding);
        assert_eq!(item.bindings[0].state, state);
        assert_eq!(fs::read(&file).unwrap(), next.as_bytes());
        assert_eq!(fs::read(&config).unwrap(), control.as_bytes());
        let writes = db.total_changes();
        refresh(&mut db, &agents).unwrap();
        assert_eq!(db.total_changes(), writes);
    }
}

#[test]
fn unchanged_digests_reuse_skill_and_config_parses_until_rebuild() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().to_path_buf();
    let root = home.join(".codex");
    let file = fixture(&root, "probe", SKILL);
    let config = root.join("config.toml");
    fs::write(
        &config,
        format!(
            "[[skills.config]]\npath = '{}'\nenabled = false\n",
            file.display()
        ),
    )
    .unwrap();
    let mut db = crate::storage::open(&home.join("index.db")).unwrap();
    let agents = initialize(&mut db, home, None).unwrap();
    let id = list(&db, Filter::default()).unwrap().items[0].ids[0].clone();
    // Distinguish reuse from reparsing with identical output on this disposable database.
    db.execute(
        "UPDATE skills SET data=json_set(data,'$.description','cached')",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE agents SET data=json_set(data,'$.controls.entries[0].enabled',json('true'))",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE bindings SET data=json_set(data,'$.state','Enabled')",
        [],
    )
    .unwrap();
    for path in [&file, &config] {
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH)
            .unwrap();
    }
    let before = db.total_changes();
    refresh(&mut db, &agents).unwrap();
    assert_eq!(db.total_changes(), before);
    println!(
        "unchanged Skill and config digests: total_changes before={before}, after={}",
        db.total_changes()
    );
    let cached = detail(&db, &id).unwrap();
    assert_eq!(cached.summary.description, "cached");
    assert_eq!(cached.bindings[0].state, ConfigState::Enabled);
    rebuild(&mut db, agents).unwrap();
    let fresh = detail(&db, &id).unwrap();
    assert_eq!(fresh.summary.description, "first line");
    assert_eq!(fresh.bindings[0].state, ConfigState::Disabled);
}

#[test]
fn failed_binding_write_rolls_back_both_digests() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join(".codex");
    let file = fixture(&root, "probe", SKILL);
    let config = root.join("config.toml");
    let disabled = format!(
        "[[skills.config]]\npath = '{}'\nenabled = false\n",
        file.display()
    );
    fs::write(&config, &disabled).unwrap();
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    let agents = initialize(&mut db, tmp.path().to_owned(), None).unwrap();
    let id = list(&db, Filter::default()).unwrap().items[0].ids[0].clone();
    preference(&db, &id, true, true).unwrap();
    db.execute_batch("CREATE TEMP TRIGGER reject_binding BEFORE UPDATE ON bindings BEGIN SELECT RAISE(ABORT,'fixture'); END;").unwrap();
    fs::write(&file, SKILL.replace("first", "other")).unwrap();
    fs::write(&config, disabled.replace("false", "true ")).unwrap();
    let error = refresh(&mut db, &agents).unwrap_err();
    assert!(matches!(error.kind, IndexError::Database));
    let cached: String = db
        .query_row("SELECT data->>'$.controls.version' FROM agents", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(
        cached,
        crate::backup::version_token(
            &crate::backup::read_key(&tmp.path().join("backups")).unwrap(),
            disabled.as_bytes()
        )
    );
    let item = detail(&db, &id).unwrap();
    assert_eq!(item.summary.version, Some(digest(SKILL.as_bytes())));
    assert_eq!(item.summary.description, "first line");
    assert_eq!(item.bindings[0].state, ConfigState::Disabled);
    assert!(item.summary.favorite && item.summary.authored);
}

#[test]
fn registration_preserves_client_identity_on_ambiguous_roots() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().to_owned();
    let root = home.join("manual");
    let file = fixture(&root, "probe", SKILL);
    let path = home.join("index.db");
    let mut db = crate::storage::open(&path).unwrap();
    let version: i32 = db
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, 13);
    let canonical = root.canonicalize().unwrap();
    let root_text = canonical.to_str().unwrap();
    let mut ids = HashSet::new();
    for (client, wire) in [
        (Client::Codex, "Codex"),
        (Client::ClaudeCode, "ClaudeCode"),
        (Client::DeepSeekHarness, "DeepSeekHarness"),
    ] {
        assert_eq!(serde_json::to_value(client).unwrap(), wire);
        assert_eq!(
            serde_json::from_value::<Client>(wire.into()).unwrap(),
            client
        );
        assert!(ids.insert(client.instance_id(root_text)));
    }
    assert!(serde_json::from_str::<Client>(r#""unknown""#).is_err());
    let registration = |client| {
        Some(Registration {
            client,
            root: root.clone(),
        })
    };
    for client in [Client::ClaudeCode, Client::DeepSeekHarness] {
        let selected = discover(&db, home.clone(), None, registration(client)).unwrap();
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].client, client);
        assert_eq!(selected[0].id, client.instance_id(root_text));
    }
    let registered = discover(&db, home.clone(), None, registration(Client::Codex)).unwrap();
    assert_eq!(registered.len(), 1);
    let agent = &registered[0];
    assert_eq!(agent.id, format!("codex:{root_text}"));
    assert_eq!(
        agent.capabilities,
        [Capability::ReadUserSkills, Capability::ReadSkillControls]
    );
    refresh(&mut db, &registered).unwrap();
    let id = list(&db, Filter::default()).unwrap().items[0].ids[0].clone();
    let item = detail(&db, &id).unwrap();
    let target = canonical.join("skills/probe/SKILL.md");
    assert_eq!(item.summary.version, Some(digest(SKILL.as_bytes())));
    assert_eq!(
        item.bindings[0].id,
        digest(format!("{}\0{}", agent.id, target.display()).as_bytes())
    );
    assert_eq!(item.bindings[0].state, ConfigState::Unconfigured);
    drop(db);
    let mut db = crate::storage::open(&path).unwrap();
    let reopened = discover(&db, home.clone(), None, registration(Client::Codex)).unwrap();
    assert_eq!(reopened.len(), 1);
    assert_eq!(reopened[0].client, Client::Codex);
    assert_eq!(reopened[0].id, agent.id);
    refresh(&mut db, &reopened).unwrap();
    assert_eq!(detail(&db, &id).unwrap().bindings.len(), 1);
    for client in [Client::ClaudeCode, Client::DeepSeekHarness] {
        let all = discover(&db, home.clone(), None, registration(client)).unwrap();
        refresh(&mut db, &all).unwrap();
    }
    drop(db);
    let db = crate::storage::open(&path).unwrap();
    let restored = discover(&db, home, None, None).unwrap();
    assert_eq!(restored.len(), 3);
    assert_eq!(
        restored.into_iter().map(|a| a.id).collect::<HashSet<_>>(),
        ids
    );
    assert_eq!(detail(&db, &id).unwrap().bindings.len(), 3);
    assert_eq!(fs::read(file).unwrap(), SKILL.as_bytes());
}

#[test]
fn shared_summary_is_independent_of_order_and_previous_parser() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let file = fixture(root, "body-only", "A Claude-only Skill body");
    let all = [Client::Codex, Client::ClaudeCode, Client::DeepSeekHarness].map(|client| {
        agents::discover(client, root.into(), Discovery::Manual)
            .unwrap()
            .unwrap()
    });
    let path = root.join("shared.db");
    let mut db = crate::storage::open(&path).unwrap();
    for prior in [0, 1, 2, 3] {
        let previous = &all[prior.min(2)];
        rebuild(&mut db, vec![previous.clone()]).unwrap();
        let id = list(&db, Filter::default()).unwrap().items[0].ids[0].clone();
        assert_eq!(
            detail(&db, &id).unwrap().summary.status,
            if prior == 1 {
                FileStatus::Normal
            } else {
                FileStatus::Invalid
            }
        );
        if prior == 3 {
            db.execute("UPDATE skills SET data=json_remove(json_set(data,'$.status','Normal','$.description','untrusted'),'$.parser')",[]).unwrap();
        }
        for order in [[2, 1, 0], [1, 0, 2], [0, 2, 1]] {
            drop(db);
            db = crate::storage::open(&path).unwrap();
            let batch = order.map(|i| all[i].clone());
            refresh(&mut db, &batch).unwrap();
            let row = detail(&db, &id).unwrap();
            assert_eq!(row.summary.status, FileStatus::Invalid);
            assert_eq!(row.summary.description, "");
            assert_eq!(row.bindings.len(), 3);
            assert_eq!(
                row.bindings
                    .iter()
                    .map(|b| &b.instance_id)
                    .collect::<HashSet<_>>(),
                all.iter().map(|a| &a.id).collect()
            );
            assert_eq!(
                db.query_row("SELECT data->>'parser' FROM skills", [], |r| r
                    .get::<_, String>(0))
                    .unwrap(),
                "Codex"
            );
            let writes = db.total_changes();
            refresh(&mut db, &all).unwrap();
            assert_eq!(db.total_changes(), writes);
        }
        for order in [[2, 1], [1, 2]] {
            refresh(&mut db, &order.map(|i| all[i].clone())).unwrap();
            let row = detail(&db, &id).unwrap();
            assert_eq!(row.summary.status, FileStatus::Normal);
            assert_eq!(row.bindings.len(), 2);
        }
    }
    assert_eq!(fs::read(file).unwrap(), b"A Claude-only Skill body");
}

#[test]
fn defaults_and_environment_roots_are_client_specific() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    for name in [".codex", ".claude", ".dsh", "a", "b", "c"] {
        fixture(&home.join(name), "sample", SKILL);
    }
    let db = crate::storage::open(&home.join("index.db")).unwrap();
    for (names, method) in [
        ([".codex", ".claude", ".dsh"], Discovery::DefaultHome),
        (["a", "b", "c"], Discovery::Environment),
    ] {
        let roots = names.map(|name| (method == Discovery::Environment).then(|| home.join(name)));
        let found = discover_roots(&db, home, roots, None).unwrap();
        assert_eq!(found.len(), 3);
        for ((agent, client), name) in found
            .iter()
            .zip([Client::Codex, Client::ClaudeCode, Client::DeepSeekHarness])
            .zip(names)
        {
            assert_eq!(agent.client, client);
            assert_eq!(agent.discovery, method);
            assert_eq!(
                Path::new(&agent.root),
                home.join(name).canonicalize().unwrap()
            );
        }
    }
}

#[test]
fn manifestless_claude_install_does_not_block_inventory_or_usage() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let claude = home.join(".claude");
    let optional = claude.join("plugins/cache/local/optional/1");
    let regular = claude.join("plugins/cache/local/regular/1");
    let manifest = regular.join(".claude-plugin/plugin.json");
    fs::create_dir_all(&optional).unwrap();
    fs::create_dir_all(manifest.parent().unwrap()).unwrap();
    fs::write(&manifest, r#"{"name":"regular"}"#).unwrap();
    let receipts = claude.join("plugins/installed_plugins.json");
    let receipt_contents = serde_json::json!({
        "version":2, "plugins":{
            "optional@local":[{"scope":"user","installPath":optional}],
            "regular@local":[{"scope":"user","installPath":regular}]
        }
    })
    .to_string();
    fs::write(&receipts, &receipt_contents).unwrap();
    let session = claude.join("projects/fixture/session.jsonl");
    fs::create_dir_all(session.parent().unwrap()).unwrap();
    let usage = r#"{"type":"assistant","sessionId":"s","requestId":"r","timestamp":1000,"message":{"model":"fixture","usage":{"input_tokens":2,"output_tokens":7,"cache_read_input_tokens":0,"cache_creation_input_tokens":0}}}"#;
    fs::write(&session, format!("{usage}\n")).unwrap();

    let mut db = crate::storage::open(&temp.path().join("index.db")).unwrap();
    let clients = rescan(&mut db, home.clone(), None, None, ScanMode::Refresh).unwrap();
    assert_eq!(clients.len(), 1);
    assert_eq!(clients[0].client, Client::ClaudeCode);
    let plugins = inventory::list(
        &db,
        inventory::Query {
            kind: Some(ResourceKind::Plugin),
            ..Default::default()
        },
    )
    .unwrap();
    let plugins = serde_json::to_value(plugins).unwrap();
    assert_eq!(plugins["items"].as_array().unwrap().len(), 1);
    assert_eq!(
        plugins["items"][0]["definition"]["Plugin"]["name"],
        "regular"
    );
    assert_eq!(
        crate::usage::collect::refresh(&mut db, false)
            .unwrap()
            .inserted,
        1
    );
    assert_eq!(
        db.query_row("SELECT output_total FROM usage_records", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        7
    );
    assert_eq!(fs::read_to_string(receipts).unwrap(), receipt_contents);
    assert_eq!(fs::read_to_string(session).unwrap(), format!("{usage}\n"));

    let invalid = optional.join(".claude-plugin/plugin.json");
    fs::create_dir_all(invalid.parent().unwrap()).unwrap();
    fs::write(invalid, "malformed").unwrap();
    assert!(matches!(
        rescan(&mut db, home, None, None, ScanMode::Refresh),
        Err(Failure {
            kind: IndexError::InvalidConfig,
            ..
        })
    ));
}

#[test]
fn inventory_refresh_is_atomic_across_clients() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let path = tmp.path().join("index.db");
    let package = home.join(".claude/plugins/cache/local/example/1");
    let records=serde_json::json!({"version":2,"plugins":{"example@local":[{"scope":"user","installPath":package}]}}).to_string();
    let patch = "- id: one\n  name: '@deepseek-ai/dsh-mcp-client'\n  config:\n    serverName: fixture\n    transport: stdio\n    command: NEVER_EXECUTE\n";
    let inputs = [
        (
            ".codex/config.toml",
            "[mcp_servers.'local one']\ncommand='NEVER_EXECUTE'",
        ),
        (".codex/skills/sample/SKILL.md", SKILL),
        (
            ".codex/plugins/cache/local/sample/1/.codex-plugin/plugin.json",
            r#"{"name":"sample","version":"1"}"#,
        ),
        (
            ".agents/plugins/marketplace.json",
            r#"{"plugins":[{"name":"entry","source":{"path":"./entry"}}]}"#,
        ),
        (
            ".claude/plugins/cache/local/example/1/.claude-plugin/plugin.json",
            r#"{"name":"example"}"#,
        ),
        (".claude/plugins/installed_plugins.json", &records),
        (
            ".claude.json",
            r#"{"mcpServers":{"user":{"command":"NEVER_EXECUTE"}}}"#,
        ),
        (
            ".dsh/profiles/dev/package.json",
            r#"{"dsh":{"profile":{"bundles":["@local/example"]}}}"#,
        ),
        (
            ".dsh/profiles/dev/node_modules/@local/example/package.json",
            r#"{"name":"@local/example","dsh":{"bundle":{"patch":"./patch.yml"}}}"#,
        ),
        (".dsh/cordis.patch.yml", patch),
        (".dsh/profiles/dev/cordis.patch.yml", patch),
        (
            "repo/.codex/config.toml",
            "[mcp_servers.project]\ncommand='NEVER_EXECUTE'",
        ),
        (
            "repo/.mcp.json",
            r#"{"mcpServers":{"project":{"command":"NEVER_EXECUTE"}}}"#,
        ),
        ("repo/cordis.patch.yml", "["),
        (".dsh/index.json", "invalid"),
        (".claude/market/.claude-plugin/marketplace.json", "invalid"),
    ];
    for (name, data) in inputs {
        let file = home.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, data).unwrap();
    }
    let manifest = || {
        inputs
            .iter()
            .map(|(name, _)| {
                let file = home.join(name);
                let m = file.metadata().unwrap();
                (
                    *name,
                    m.len(),
                    m.modified().unwrap(),
                    digest(&fs::read(file).unwrap()),
                )
            })
            .collect::<Vec<_>>()
    };
    let before = manifest();
    let read = |db: &Connection, kind| {
        serde_json::to_value(
            inventory::list(
                db,
                inventory::Query {
                    kind,
                    ..Default::default()
                },
            )
            .unwrap(),
        )
        .unwrap()["items"]
            .as_array()
            .unwrap()
            .clone()
    };
    let mut db = crate::storage::open(&path).unwrap();
    let clients = initialize(&mut db, home.clone(), None).unwrap();
    assert_eq!(clients.len(), 3);
    assert_eq!(read(&db, Some(ResourceKind::Mcp)).len(), 4);
    inventory::register_project(&db, &home.join("repo")).unwrap();
    refresh(&mut db, &clients).unwrap();
    let all = read(&db, None);
    assert_eq!(all.len(), 10);
    assert_eq!(read(&db, Some(ResourceKind::Plugin)).len(), 3);
    let catalog = read(&db, Some(ResourceKind::Catalog));
    assert_eq!(catalog.len(), 1);
    assert_eq!(all.iter().filter(|r| r["origin"] == "Project").count(), 2);
    for row in all.iter().chain(&catalog) {
        assert!(!row.to_string().contains("NEVER_EXECUTE"));
        let detail = serde_json::to_value(
            inventory::detail(&db, row["binding_id"].as_str().unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(detail["entry"], *row);
        assert!(detail["owner"].is_null());
        if row["kind"] != "Skill" {
            assert_eq!(row["state"], "Unknown");
        }
    }
    let count = db.total_changes();
    refresh(&mut db, &clients).unwrap();
    assert_eq!(count, db.total_changes());
    drop(db);
    let mut db = crate::storage::open(&path).unwrap();
    assert_eq!(read(&db, None), all);
    rebuild(&mut db, clients.clone()).unwrap();
    assert_eq!(read(&db, None), all);
    let mut manual = clients.clone();
    for client in &mut manual {
        client.discovery = Discovery::Manual;
    }
    refresh(&mut db, &manual).unwrap();
    assert!(read(&db, Some(ResourceKind::Catalog)).is_empty());
    assert_eq!(read(&db, Some(ResourceKind::Mcp)).len(), 5);
    refresh(&mut db, &clients).unwrap();
    assert_eq!(read(&db, None), all);
    let after = manifest();
    println!("before={before:?}\nafter={after:?}");
    assert_eq!(before, after);
    fs::write(home.join(inputs[0].0), "").unwrap();
    fs::write(
        home.join(inputs[1].0),
        "---\nname: changed\ndescription: changed\n---",
    )
    .unwrap();
    fs::write(home.join(inputs[10].0), "[").unwrap();
    let failed = manifest();
    assert!(matches!(
        refresh(&mut db, &clients),
        Err(Failure {
            kind: IndexError::InvalidConfig,
            ..
        })
    ));
    assert_eq!(failed, manifest());
    assert_eq!(read(&db, None), all);
    fs::write(home.join(inputs[10].0), patch).unwrap();
    db.execute_batch("CREATE TEMP TRIGGER fail_delete BEFORE DELETE ON local_entries BEGIN SELECT RAISE(ABORT,'fixture'); END").unwrap();
    assert!(matches!(
        refresh(&mut db, &clients),
        Err(Failure {
            kind: IndexError::Database,
            ..
        })
    ));
    assert_eq!(read(&db, None), all);
    db.execute_batch("DROP TRIGGER fail_delete").unwrap();
    refresh(&mut db, &clients).unwrap();
    assert_eq!(read(&db, Some(ResourceKind::Mcp)).len(), 5);
    assert_eq!(
        read(&db, Some(ResourceKind::Skill))[0]["definition"]["Skill"]["name"],
        "changed"
    );
}

#[test]
fn log_only_roots_and_empty_codex_do_not_block_discovery() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let db = crate::storage::open(&home.join("skills.db")).unwrap();
    fs::create_dir(home.join(".codex")).unwrap();
    fs::create_dir(home.join(".claude")).unwrap();
    fs::write(home.join(".claude/settings.json"), "{}").unwrap();
    fs::create_dir_all(home.join(".dsh/sessions")).unwrap();
    let clients = || {
        discover(&db, home.into(), None, None)
            .unwrap()
            .into_iter()
            .map(|a| a.client)
            .collect::<Vec<_>>()
    };
    assert_eq!(clients(), [Client::ClaudeCode, Client::DeepSeekHarness]);
    fs::remove_file(home.join(".claude/settings.json")).unwrap();
    fs::create_dir(home.join(".claude/projects")).unwrap();
    fs::create_dir(home.join(".codex/sessions")).unwrap();
    assert_eq!(
        clients(),
        [Client::Codex, Client::ClaudeCode, Client::DeepSeekHarness]
    );
}

#[test]
fn default_shared_skill_preserves_client_bindings_without_manual_or_claude() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let mut db = crate::storage::open(&home.join("skills.db")).unwrap();
    for name in [".codex", ".claude", ".dsh", "manual"] {
        fs::create_dir_all(home.join(name).join("skills")).unwrap();
    }
    let file = fixture(&home.join(".agents"), "sample", SKILL);
    fs::write(
        home.join(".agents/skills/flat.md"),
        SKILL.replace("sample", "flat"),
    )
    .unwrap();
    let agents = discover(
        &db,
        home.into(),
        None,
        Some(Registration {
            client: Client::Codex,
            root: home.join("manual"),
        }),
    )
    .unwrap();
    refresh(&mut db, &agents).unwrap();
    let ids = |agent: &Agent| {
        db.query_row(
            "SELECT count(*) FROM bindings WHERE agent=?",
            [&agent.id],
            |row| row.get::<_, i64>(0),
        )
        .unwrap()
    };
    assert_eq!(agents.iter().map(ids).collect::<Vec<_>>(), [1, 0, 2, 0]);
    let id = crate::agents::read_skill_file(&file).unwrap().id;
    assert_eq!(detail(&db, &id).unwrap().bindings.len(), 2);
    assert_eq!(fs::read(&file).unwrap(), SKILL.as_bytes());
    fs::remove_file(&file).unwrap();
    refresh(&mut db, &agents).unwrap();
    assert!(matches!(detail(&db, &id), Err(IndexError::NotFound)));
}

#[test]
fn preview_and_registration_follow_physical_skill() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("client");
    let file = fixture(&root, "probe", SKILL);
    fs::write(file.with_file_name(".env"), "hidden").unwrap();
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    let agent = codex::discover(root, Discovery::Manual).unwrap().unwrap();
    rebuild(&mut db, vec![agent.clone()]).unwrap();
    let page = list(&db, Filter::default()).unwrap();
    assert_eq!(page.items[0].clients, vec![Client::Codex]);
    let id = &page.items[0].ids[0];
    let p = preview(&db, id, &digest(SKILL.as_bytes())).unwrap();
    assert_eq!(p.text, SKILL);
    assert_eq!(p.entries, vec!["SKILL.md"]);
    fs::write(&file, "# changed").unwrap();
    assert!(matches!(
        preview(&db, id, &digest(SKILL.as_bytes())),
        Err(IndexError::StaleSkill)
    ));
    let project = register_project(&mut db, tmp.path()).unwrap();
    let root: String = db
        .query_row("SELECT root FROM registered_projects", [], |r| r.get(0))
        .unwrap();
    assert_eq!(inventory::projects(&db).unwrap()[0].id, project.id);
    unregister(&mut db, RegistrationChange::RemoveProject(root)).unwrap();
    assert!(inventory::projects(&db).unwrap().is_empty());
    unregister(&mut db, RegistrationChange::RemoveAgent(agent.id)).unwrap();
    assert!(agents(&db).unwrap().is_empty());
    assert!(list(&db, Filter::default()).unwrap().items.is_empty());
    assert_eq!(fs::read_to_string(file).unwrap(), "# changed");
}

#[test]
fn skill_body_search_pages_filtered_files_and_respects_preview_limits() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("codex");
    let markdown = |name: &str, body: &str| {
        format!("\u{feff}--- \r\nname: {name}\r\ndescription: 查找探针\r\n--- \r\n{body}")
    };
    for ordinal in 0..50 {
        let name = format!("candidate-{ordinal:02}");
        fixture(&root, &name, &markdown(&name, "Only in metadata"));
    }
    let matching = fixture(&root, "match", &markdown("match", "从这里查找探针再继续"));
    let stale = fixture(&root, "stale", &markdown("stale", "查找探针"));
    fixture(
        &root,
        "restricted",
        &markdown("restricted", "password: 查找探针"),
    );
    fixture(
        &root,
        "large",
        &markdown(
            "z-large",
            &("查找探针".to_owned() + &" ".repeat(256 * 1024)),
        ),
    );
    fixture(&root, ".system/builtin", &markdown("builtin", "查找探针"));
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    let agent = codex::discover(root, Discovery::Environment)
        .unwrap()
        .unwrap();
    rebuild(&mut db, vec![agent.clone()]).unwrap();
    let matching = agents::read_skill_file(&matching).unwrap().id;
    preference(&db, &matching, true, true).unwrap();
    fs::write(stale, markdown("stale", "已修改：查找探针")).unwrap();

    let run = |filter: Filter| serde_json::to_value(search::bodies(&db, filter).unwrap()).unwrap();
    let filter = |offset| Filter {
        keyword: "查找探针".into(),
        instance: Some(agent.id.clone()),
        offset,
        ..Default::default()
    };
    let first = run(filter(0));
    assert_eq!(
        first,
        serde_json::json!({"items": [], "next": 50, "checked": 50, "skipped": 0})
    );
    let second = run(filter(50));
    assert_eq!(second["checked"], 4);
    assert_eq!(second["skipped"], 3);
    assert!(second["next"].is_null());
    assert_eq!(second["items"].as_array().unwrap().len(), 1);
    assert_eq!(second["items"][0]["group"]["ids"][0], matching);
    assert_eq!(
        second["items"][0]["excerpt"],
        serde_json::json!({
            "before": "从这里", "matched": "查找探针", "after": "再继续"
        })
    );
    let favorites = run(Filter {
        favorite: true,
        authored: true,
        ..filter(0)
    });
    assert_eq!(favorites["checked"], 1);
    assert_eq!(favorites["items"], second["items"]);
    assert!(matches!(
        search::bodies(
            &db,
            Filter {
                keyword: "查".into(),
                ..filter(0)
            }
        ),
        Err(IndexError::InvalidSkillSearch)
    ));
}
