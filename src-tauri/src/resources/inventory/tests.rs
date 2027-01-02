use super::*;

#[cfg(windows)]
#[test]
fn claude_project_skill_junction_requires_same_project_and_bundle() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().to_path_buf();
    let repo = home.join("repo");
    let shared = repo.join(".agents/skills/review");
    let alias = repo.join(".claude/skills/review");
    let file = shared.join("SKILL.md");
    let external = home.join("other/.agents/skills/review");
    let other = repo.join(".agents/skills/other");
    for dir in [
        home.join(".claude/skills"),
        home.join(".codex/skills"),
        alias.parent().unwrap().to_path_buf(),
        shared.clone(),
        external.clone(),
        other.clone(),
    ] {
        fs::create_dir_all(dir).unwrap();
    }
    for dir in [&shared, &external, &other] {
        fs::write(
            dir.join("SKILL.md"),
            "---\nname: review\ndescription: fixture\n---\n",
        )
        .unwrap();
    }
    let mut db = crate::storage::open(&home.join("index.db")).unwrap();
    let agents = super::super::initialize(&mut db, home.clone(), None).unwrap();
    for target in [&external, &other] {
        junction::create(target, &alias).unwrap();
        assert!(matches!(
            super::super::register_project(&mut db, &repo),
            Err(Failure {
                kind: IndexError::InvalidRoot,
                ..
            })
        ));
        assert!(projects(&db).unwrap().is_empty());
        fs::remove_dir(&alias).unwrap();
    }
    junction::create(&shared, &alias).unwrap();
    let file = file.canonicalize().unwrap();
    assert_eq!(alias.join("SKILL.md").canonicalize().unwrap(), file);
    let target = alias
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .join("review/SKILL.md");
    let registered = super::super::register_project(&mut db, &repo).unwrap();
    let query = || Query {
        scope: Some(ScopeFilter::Project(registered.id.clone())),
        ..Query::default()
    };
    let before = list(&db, query()).unwrap().items;
    let linked = before
        .iter()
        .find(|entry| Path::new(&entry.target) == target)
        .unwrap();
    let original = before
        .iter()
        .find(|entry| Path::new(&entry.target) == file)
        .unwrap();
    assert_eq!(linked.resource_id, original.resource_id);
    assert_ne!(linked.binding_id, original.binding_id);
    assert!(linked.storage == Storage::Native);
    assert_eq!(Path::new(&linked.path), file);

    // Removing a project skill without retiring its Claude junction must not
    // publish a partial inventory. Removing just the stale link restores scans.
    let retired = repo.join(".claude/skills/retired");
    let bundle = repo.join(".agents/skills/retired");
    fs::create_dir(&bundle).unwrap();
    junction::create(&bundle, &retired).unwrap();
    fs::remove_dir(&bundle).unwrap();
    assert!(matches!(
        super::super::refresh(&mut db, &agents),
        Err(Failure {
            kind: IndexError::InvalidRoot,
            ..
        })
    ));
    assert_eq!(list(&db, query()).unwrap().items.len(), before.len());
    fs::remove_dir(&retired).unwrap();
    super::super::refresh(&mut db, &agents).unwrap();
    assert_eq!(list(&db, query()).unwrap().items.len(), before.len());

    fs::remove_dir(&alias).unwrap();
    junction::create(&external, &alias).unwrap();
    assert!(matches!(
        super::super::refresh(&mut db, &agents),
        Err(Failure {
            kind: IndexError::InvalidRoot,
            ..
        })
    ));
    assert_eq!(list(&db, query()).unwrap().items.len(), before.len());
}

#[test]
fn claude_harness_project_skills_keep_scope_identity_and_parser_results() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let project = tmp.path().join("registered");
    let outside = tmp.path().join("unregistered");
    let valid = "---\nname: shared-skill\ndescription: fixture\n---\n";
    let write = |path: &Path, content: &str| {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    };
    let claude_user = home.join(".claude/skills/shared/SKILL.md");
    let harness_user = home.join(".dsh/skills/shared.md");
    write(&claude_user, valid);
    write(&harness_user, valid);
    write(&home.join(".codex/config.toml"), "");
    let claude_project = project.join(".claude/skills/shared/SKILL.md");
    let harness_flat = project.join(".dsh/skills/shared.md");
    for (source, dest) in [
        (&claude_user, &claude_project),
        (&harness_user, &harness_flat),
    ] {
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::hard_link(source, dest).unwrap();
    }
    let mixed = project.join(".agents/skills/mixed/SKILL.md");
    write(&mixed, "---\nname: Mixed_Name\ndescription: fixture\n---\n");
    write(&outside.join(".claude/skills/excluded/SKILL.md"), valid);
    write(&outside.join(".dsh/skills/excluded.md"), valid);
    write(&project.join("nested/.dsh/skills/excluded.md"), valid);
    write(&project.join(".claude/skills/excluded-flat.md"), valid);

    let db_path = tmp.path().join("skills.db");
    let mut db = crate::storage::open(&db_path).unwrap();
    let agents = crate::resources::initialize(&mut db, home, None).unwrap();
    let rows = |db: &Connection, scope| {
        list(
            db,
            Query {
                kind: Some(ResourceKind::Skill),
                scope,
                ..Query::default()
            },
        )
        .unwrap()
        .items
    };
    assert_eq!(rows(&db, None).len(), 2);
    let registered = register_project(&db, &project).unwrap();
    let project_scope = || Some(ScopeFilter::Project(registered.id.clone()));
    crate::resources::refresh(&mut db, &agents).unwrap();
    let project_rows = rows(&db, project_scope());
    assert_eq!(project_rows.len(), 4);
    let user_rows = rows(&db, Some(ScopeFilter::User));
    for user in &user_rows {
        let row = project_rows
            .iter()
            .find(|row| row.instance_id == user.instance_id && row.resource_id == user.resource_id)
            .unwrap();
        assert_ne!(row.binding_id, user.binding_id);
        assert!(row.scope == LocalScope::Project(registered.clone()));
        assert_eq!(row.origin, Origin::Project);
        assert_eq!(row.state, ConfigState::Unknown);
    }
    let mixed_rows: Vec<_> = project_rows
        .iter()
        .filter(|row| row.target.contains("mixed"))
        .collect();
    assert_eq!(mixed_rows.len(), 2);
    assert_eq!(mixed_rows[0].resource_id, mixed_rows[1].resource_id);
    assert_ne!(mixed_rows[0].binding_id, mixed_rows[1].binding_id);
    let codex = mixed_rows
        .iter()
        .find(|row| row.instance_id.starts_with("codex:"))
        .unwrap();
    let harness = mixed_rows
        .iter()
        .find(|row| row.instance_id.starts_with("deepseek-harness:"))
        .unwrap();
    assert_eq!(codex.status, FileStatus::Normal);
    assert_eq!(harness.status, FileStatus::Invalid);
    let snapshot = |db: &Connection| serde_json::to_value(rows(db, project_scope())).unwrap();
    let before = snapshot(&db);
    drop(db);
    let mut db = crate::storage::open(&db_path).unwrap();
    assert_eq!(snapshot(&db), before);
    crate::resources::refresh(&mut db, &agents).unwrap();
    assert_eq!(snapshot(&db), before);

    // A recognized component path containing a directory is an invalid file.
    let bad = project.join(".dsh/skills/bad/SKILL.md");
    fs::create_dir_all(bad).unwrap();
    let new_skill = project.join(".claude/skills/new/SKILL.md");
    write(&new_skill, "Claude body-only fixture");
    assert!(crate::resources::refresh(&mut db, &agents).is_err());
    assert_eq!(snapshot(&db), before);
    fs::remove_dir(project.join(".dsh/skills/bad/SKILL.md")).unwrap();
    crate::resources::refresh(&mut db, &agents).unwrap();
    assert_eq!(rows(&db, project_scope()).len(), 5);
}
use std::fs;
#[test]
fn local_contract() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let root = home.join(".codex");
    let db_path = home.join("index.db");
    fs::create_dir_all(root.join("skills/one")).unwrap();
    fs::write(
        root.join("skills/one/SKILL.md"),
        "---\nname: one\ndescription: fixture\n---",
    )
    .unwrap();
    let mut db = crate::storage::open(&db_path).unwrap();
    let agent = super::super::initialize(&mut db, home.into(), None)
        .unwrap()
        .remove(0);
    let cfg = root.join("mcp.json");
    let manifest = root.join("plugin.json");
    let alias = root.join("plugin-alias.json");
    let sentinel = r#"{"command":"never-execute","headers":{"token":"SECRET_SENTINEL"},"url":"https://example.invalid/mcp","env":{"x":"$NEVER_EXPAND"}}"#;
    fs::write(&cfg, sentinel).unwrap();
    fs::write(&manifest, "{}").unwrap();
    fs::hard_link(&manifest, &alias).unwrap();
    let project = LocalScope::Project(register_project(&db, home).unwrap());
    let nested = LocalScope::Project(register_project(&db, &root).unwrap());
    let plugin = |path: &Path, scope| {
        Entry::new(
            &agent.id,
            path,
            Evidence {
                scope,
                origin: Origin::User,
                proof: Proof::InstallRecord,
                storage: Storage::Cache,
                state: Effective::Complete(ConfigState::Disabled),
            },
            Definition::Plugin {
                name: "fixture".into(),
            },
        )
        .unwrap()
    };
    let replay: LocalScope =
        serde_json::from_value(serde_json::to_value(&project).unwrap()).unwrap();
    assert!(matches!(
        Entry::new(
            &agent.id,
            &manifest,
            Evidence {
                scope: replay,
                origin: Origin::Project,
                proof: Proof::InstallRecord,
                storage: Storage::Native,
                state: Effective::Incomplete
            },
            Definition::Plugin { name: "x".into() }
        ),
        Err(IndexError::InvalidRoot)
    ));
    let installed = plugin(&manifest, project.clone());
    let second = plugin(&alias, nested.clone());
    assert_eq!(installed.resource_id, second.resource_id);
    assert_ne!(installed.binding_id, second.binding_id);
    let mcp = |key: &str, scope| {
        Entry::new(
            &agent.id,
            &cfg,
            Evidence {
                scope,
                origin: Origin::Plugin,
                proof: Proof::Manifest,
                storage: Storage::Cache,
                state: Effective::Incomplete,
            },
            Definition::Mcp {
                key: McpKey::entries(serde_json::json!({(key): {}}).as_object().unwrap())
                    .next()
                    .unwrap()?
                    .0,
                transport: Transport::Http,
            },
        )
    };

    assert!(
        mcp("a", nested.clone())
            .unwrap()
            .owned_by(&installed)
            .is_err()
    );
    let a = mcp("servers.a", project.clone())
        .unwrap()
        .owned_by(&installed)
        .unwrap();
    let b = mcp("servers.b", project.clone())
        .unwrap()
        .owned_by(&installed)
        .unwrap();
    assert_ne!(a.resource_id, b.resource_id);
    assert_eq!(
        a.resource_id,
        mcp("servers.a", nested.clone()).unwrap().resource_id
    );
    assert!(a.version.is_none());
    let other = mcp("servers.a", nested.clone()).unwrap();
    let same = mcp("servers.a", project.clone()).unwrap();
    assert_ne!(same.binding_id, other.binding_id);
    for name in [
        "工具 服务",
        "team/dev@v2",
        "a.b",
        "a b",
        "a+b",
        "A_B-1",
        "x=y",
    ] {
        let entry = mcp(name, project.clone()).unwrap();
        assert_eq!(
            serde_json::to_value(entry).unwrap()["definition"]["Mcp"]["key"],
            name
        );
    }
    let make = |instance: &str, proof| {
        Entry::new(
            instance,
            &cfg,
            Evidence {
                scope: LocalScope::User,
                origin: Origin::User,
                proof,
                storage: Storage::Native,
                state: Effective::Incomplete,
            },
            Definition::Mcp {
                key: McpKey::entries(serde_json::json!({"servers.a":{}}).as_object().unwrap())
                    .next()
                    .unwrap()?
                    .0,
                transport: Transport::Http,
            },
        )
    };
    assert!(make("other", Proof::Marketplace).is_err());
    assert!(make("other", Proof::Manifest).is_err());
    let original = make("other", Proof::Configuration).unwrap();
    let replay: Entry = serde_json::from_value(serde_json::to_value(&original).unwrap()).unwrap();
    assert!(matches!(
        Entry::new(
            &agent.id,
            &cfg,
            Evidence {
                scope: LocalScope::User,
                origin: Origin::User,
                proof: Proof::Configuration,
                storage: Storage::Native,
                state: Effective::Incomplete
            },
            replay.definition
        ),
        Err(IndexError::InvalidConfig)
    ));
    let another = make("another", Proof::Configuration).unwrap();
    assert_eq!(original.resource_id, another.resource_id);
    assert_ne!(original.binding_id, another.binding_id);
    fs::write(&cfg, sentinel.replace("SECRET_SENTINEL", "SECOND_SECRET")).unwrap();
    assert_eq!(
        serde_json::to_string(&original).unwrap(),
        serde_json::to_string(&make("other", Proof::Configuration).unwrap()).unwrap()
    );
    fs::write(&cfg, sentinel).unwrap();
    let catalog = Entry::new(
        &agent.id,
        &manifest,
        Evidence {
            scope: LocalScope::User,
            origin: Origin::User,
            proof: Proof::Marketplace,
            storage: Storage::Native,
            state: Effective::Incomplete,
        },
        Definition::Catalog {
            key: "listing".into(),
            name: "fixture".into(),
        },
    )
    .unwrap();
    let cached = Entry::new(
        &agent.id,
        &manifest,
        Evidence {
            scope: LocalScope::Unknown,
            origin: Origin::CacheOnly,
            proof: Proof::CacheRecord,
            storage: Storage::Cache,
            state: Effective::Incomplete,
        },
        Definition::Skill {
            name: "cache".into(),
        },
    )
    .unwrap();
    let rows = [installed, second, a, b, catalog, cached];
    let tx = db.transaction().unwrap();
    replace(&tx, &agent.id, &rows).unwrap();
    tx.commit().unwrap();
    let changes = db.total_changes();
    let tx = db.transaction().unwrap();
    replace(&tx, &agent.id, &rows).unwrap();
    tx.commit().unwrap();
    assert_eq!(db.total_changes(), changes);
    let tx = db.transaction().unwrap();
    replace(&tx, &agent.id, &[]).unwrap();
    tx.rollback().unwrap();
    let tx = db.transaction().unwrap();
    assert!(replace(&tx, &agent.id, &rows[2..]).is_err());
    tx.rollback().unwrap();
    super::super::preference(&db, &rows[2].resource_id, true, true).unwrap();
    drop(db);
    let db = crate::storage::open(&db_path).unwrap();
    let page = list(&db, Query::default()).unwrap();
    assert_eq!(page.items.len(), 5);
    assert_eq!(
        list(
            &db,
            Query {
                kind: Some(ResourceKind::Catalog),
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
            Query {
                origin: Some(Origin::CacheOnly),
                ..Default::default()
            }
        )
        .unwrap()
        .items
        .len(),
        1
    );
    let filtered = list(
        &db,
        Query {
            scope: Some(ScopeFilter::Project(project.project_id().unwrap().into())),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(filtered.items.len(), 3);
    assert!(filtered.items.iter().all(|e| e.scope == project));
    let parent = detail(&db, &rows[0].binding_id).unwrap();
    assert_eq!(parent.components.len(), 2);
    assert_eq!(parent.entry.state, ConfigState::Disabled);
    let child = detail(&db, &rows[2].binding_id).unwrap();
    assert_eq!(child.entry.state, ConfigState::Unknown);
    assert_eq!(child.owner.unwrap().binding_id, rows[0].binding_id);
    assert!(child.entry.favorite && child.entry.authored);
    assert_eq!(
        list(
            &db,
            Query {
                authored: true,
                ..Default::default()
            }
        )
        .unwrap()
        .items
        .len(),
        1
    );
    drop(db);
    let json = serde_json::to_string(&page).unwrap();
    let bytes = fs::read(&db_path).unwrap();
    for secret in [
        "SECRET_SENTINEL",
        "NEVER_EXPAND",
        "example.invalid",
        "never-execute",
    ] {
        assert!(!json.contains(secret));
        assert!(!bytes.windows(secret.len()).any(|b| b == secret.as_bytes()));
    }
    assert_eq!(fs::read_to_string(cfg).unwrap(), sentinel);
    assert_eq!(fs::read_to_string(manifest).unwrap(), "{}");
}

#[test]
fn v2_upgrade_preserves_skill_binding_and_preferences() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let path = home.join("index.db");
    let dir = home.join(".codex/skills/example");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        "---\nname: example\ndescription: fixture\n---",
    )
    .unwrap();
    let mut db = crate::storage::open(&path).unwrap();
    super::super::initialize(&mut db, home.into(), None).unwrap();
    let old = list(&db, Query::default()).unwrap().items.remove(0);
    super::super::preference(&db, &old.resource_id, true, true).unwrap();
    db.execute_batch(
        "DROP TABLE usage_turns; DROP TABLE document_templates; DROP TABLE instruction_templates; DROP TABLE project_documents; DROP TABLE mcp_distributions; DROP TABLE registered_folders; DROP VIEW usage_sessions; DROP TABLE usage_records; DROP TABLE usage_baselines; DROP TABLE usage_cursors; DROP TABLE usage_sources; DROP TABLE usage_exclusions; DROP TABLE quota_authorizations; DROP TABLE quota_snapshots; DROP TABLE distributions; DROP TABLE library_items; DROP TABLE library_root; DROP TABLE backups; DROP TABLE operations; DROP TABLE registered_projects; DROP TABLE local_entries; PRAGMA user_version=2;",
    )
    .unwrap();
    drop(db);
    let db = crate::storage::open(&path).unwrap();
    assert_eq!(
        db.pragma_query_value(None, "user_version", |r| r.get::<_, i32>(0))
            .unwrap(),
        13
    );
    let current = detail(&db, &old.binding_id).unwrap().entry;
    assert_eq!(current.resource_id, old.resource_id);
    assert!(current.favorite && current.authored);
}

#[test]
fn owned_skill_shadows_only_matching_snapshot_binding() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join(".codex");
    let dir = root.join("skills/one");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        "---\nname: one\ndescription: fixture\n---",
    )
    .unwrap();
    let manifest = root.join("plugin.json");
    fs::write(&manifest, "{}").unwrap();
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    let agents = super::super::initialize(&mut db, tmp.path().into(), None).unwrap();
    let id = &agents[0].id;
    let old = list(&db, Query::default()).unwrap().items.remove(0);
    let evidence = |origin| Evidence {
        scope: LocalScope::User,
        origin,
        proof: Proof::Manifest,
        storage: Storage::Native,
        state: Effective::Incomplete,
    };
    let plugin = Entry::new(
        id,
        &manifest,
        evidence(Origin::User),
        Definition::Plugin {
            name: "plugin".into(),
        },
    )
    .unwrap();
    let skill = Entry::new(
        id,
        Path::new(&old.target),
        evidence(Origin::Plugin),
        Definition::Skill { name: "one".into() },
    )
    .unwrap()
    .owned_by(&plugin)
    .unwrap();
    let rows = [plugin, skill];
    let tx = db.transaction().unwrap();
    replace(&tx, id, &rows).unwrap();
    tx.commit().unwrap();
    let changes = db.total_changes();
    let tx = db.transaction().unwrap();
    replace(&tx, id, &rows).unwrap();
    tx.commit().unwrap();
    assert_eq!(changes, db.total_changes());
    let skills = list(
        &db,
        Query {
            kind: Some(ResourceKind::Skill),
            ..Default::default()
        },
    )
    .unwrap()
    .items;
    assert_eq!(skills.len(), 1);
    assert_eq!(skills[0].resource_id, old.resource_id);
    assert_eq!(
        detail(&db, &skills[0].binding_id)
            .unwrap()
            .owner
            .unwrap()
            .binding_id,
        rows[0].binding_id
    );
    assert_eq!(
        detail(&db, &rows[0].binding_id).unwrap().components.len(),
        1
    );
    super::super::refresh(&mut db, &agents).unwrap();
    assert!(matches!(
        detail(&db, &rows[0].binding_id),
        Err(IndexError::NotFound)
    ));
    assert!(matches!(
        detail(&db, &rows[1].binding_id),
        Err(IndexError::NotFound)
    ));
    assert_eq!(
        list(&db, Query::default()).unwrap().items[0].binding_id,
        old.binding_id
    );
}

#[test]
fn registration_survives_v3_upgrade_reopen_and_requires_explicit_action() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("index.db");
    let root = tmp.path().join("project");
    fs::create_dir_all(root.join(".git")).unwrap();
    let db = crate::storage::open(&path).unwrap();
    db.execute_batch("DROP TABLE usage_turns; DROP TABLE document_templates; DROP TABLE instruction_templates; DROP TABLE project_documents; DROP TABLE mcp_distributions; DROP TABLE registered_folders; DROP VIEW usage_sessions; DROP TABLE usage_records; DROP TABLE usage_baselines; DROP TABLE usage_cursors; DROP TABLE usage_sources; DROP TABLE usage_exclusions; DROP TABLE quota_authorizations; DROP TABLE quota_snapshots; DROP TABLE distributions; DROP TABLE library_items; DROP TABLE library_root; DROP TABLE backups; DROP TABLE operations; DROP TABLE registered_projects; PRAGMA user_version=3; INSERT INTO preferences VALUES('existing',1,1)").unwrap();
    drop(db);
    let db = crate::storage::open(&path).unwrap();
    assert!(projects(&db).unwrap().is_empty());
    assert!(register_project(&db, Path::new(".")).is_err());
    assert!(register_project(&db, &path).is_err());
    assert!(register_project(&db, &tmp.path().join("missing")).is_err());
    assert!(projects(&db).unwrap().is_empty());
    let first = register_project(&db, &root).unwrap();
    assert_eq!(first.proof, ProjectProof::Registered);
    let count = db.total_changes();
    assert_eq!(register_project(&db, &root.join(".")).unwrap(), first);
    assert_eq!(db.total_changes(), count);
    drop(db);
    let db = crate::storage::open(&path).unwrap();
    let rows = projects(&db).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0], first);
    assert!(rows[0].verified);
    assert_eq!(Path::new(rows[0].root()), root.canonicalize().unwrap());
    assert!(
        db.query_row(
            "SELECT authored FROM preferences WHERE id='existing'",
            [],
            |r| r.get::<_, bool>(0)
        )
        .unwrap()
    );
}

#[test]
fn map_names_are_opaque_and_values_are_not_locators() {
    let doc: toml::Table = toml::from_str(
        r#"[mcp_servers."研发 环境"]
command = "fixture-never-run"
[mcp_servers."研发 环境".env]
TOKEN = "REDACTED-FIXTURE-VALUE"
"#,
    )
    .unwrap();
    let codex = serde_json::to_value(&doc["mcp_servers"]).unwrap();
    let claude = serde_json::json!({"mcpServers":{"fixture-one":{"url":"https://example.invalid","headers":{"Authorization":"REDACTED-FIXTURE-VALUE"}}}});
    for (map, expected) in [
        (&codex, "研发 环境"),
        (&claude["mcpServers"], "fixture-one"),
    ] {
        let (key, _) = McpKey::entries(map.as_object().unwrap())
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(serde_json::to_value(key).unwrap(), expected);
    }
    let bad = serde_json::json!({"a":"REDACTED-FIXTURE-VALUE"});
    assert!(matches!(
        McpKey::entries(bad.as_object().unwrap()).next().unwrap(),
        Err(IndexError::InvalidConfig)
    ));
}

#[test]
fn project_migration_conflict_rolls_back_entire_upgrade() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("index.db");
    let db = crate::storage::open(&path).unwrap();
    db.execute_batch(
        "DROP TABLE local_entries; PRAGMA user_version=2;
         INSERT INTO preferences VALUES('existing',1,1);
         INSERT INTO registered_projects VALUES('conflict')",
    )
    .unwrap();
    drop(db);
    assert!(crate::storage::open(&path).is_err());
    let db = Connection::open(path).unwrap();
    assert_eq!(
        db.pragma_query_value(None, "user_version", |r| r.get::<_, i32>(0))
            .unwrap(),
        2
    );
    assert!(!db.table_exists(None, "local_entries").unwrap());
    assert!(
        db.query_row(
            "SELECT authored FROM preferences WHERE id='existing'",
            [],
            |r| r.get::<_, bool>(0)
        )
        .unwrap()
    );
    assert_eq!(
        db.query_row("SELECT root FROM registered_projects", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "conflict"
    );
}

#[test]
fn f46_declared_components_survive_refresh_and_reopen() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let db_path = tmp.path().join("inventory.db");
    let mut files = Vec::new();
    let mut put = |name: &str, data: &str| {
        let path = home.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, data).unwrap();
        files.push(path);
    };
    let codex = ".codex/plugins/cache/local/first/1";
    let second = ".codex/plugins/cache/local/second/1";
    let claude = ".claude/plugins/cache/local/third/1";
    let bundle = ".dsh/profiles/main/node_modules/example";
    let manifest =
        r#"{"name":"first","version":"1","skills":"./skills","mcpServers":"./.mcp.json"}"#;
    put(&format!("{codex}/.codex-plugin/plugin.json"), manifest);
    put(
        &format!("{second}/plugin.json"),
        r#"{"$schema":"https://agent-plugins.org/schemas/1.0.0/plugin.schema.json","name":"second","skills":"./skills"}"#,
    );
    put(
        &format!("{claude}/.claude-plugin/plugin.json"),
        r#"{"name":"third","skills":["./skills"],"mcpServers":"./.mcp.json"}"#,
    );
    put(".claude/plugins/installed_plugins.json",&serde_json::json!({"version":2,"plugins":{"third@local":[{"scope":"user","installPath":home.join(claude)}]}}).to_string());
    for base in [codex, claude] {
        put(
            &format!("{base}/skills/sample/SKILL.md"),
            "---\nname: sample\ndescription: demo\n---\n",
        );
        put(
            &format!("{base}/.mcp.json"),
            r#"{"mcpServers":{"sample":{"command":"NEVER_EXECUTE","env":{"KEY":"REDACTED_SENTINEL"}}}}"#,
        );
        put(&format!("{base}/other/sample/SKILL.md"), "unrelated");
    }
    put(&format!("{second}/.mcp.json"), "not declared");
    put(
        ".dsh/profiles/main/package.json",
        r#"{"dsh":{"profile":{"bundles":["example"]}}}"#,
    );
    put(
        &format!("{bundle}/package.json"),
        r#"{"name":"example","dsh":{"bundle":{"patch":"./rows.yml"}}}"#,
    );
    let patch = "- id: row\n  name: '@deepseek-ai/dsh-mcp-client'\n  config:\n    serverName: sample\n    transport: stdio\n    command: NEVER_EXECUTE\n";
    put(&format!("{bundle}/rows.yml"), patch);
    put(".dsh/cordis.patch.yml", patch);
    put(&format!("{bundle}/skills/sample/SKILL.md"), "not declared");
    let link = home.join(second).join("skills/sample/SKILL.md");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    fs::hard_link(home.join(codex).join("skills/sample/SKILL.md"), &link).unwrap();
    files.push(link);
    let snapshot = || {
        files
            .iter()
            .map(|file| {
                let m = file.metadata().unwrap();
                (
                    file.strip_prefix(&home).unwrap().to_path_buf(),
                    digest(&fs::read(file).unwrap()),
                    m.len(),
                    m.modified().unwrap(),
                )
            })
            .collect::<Vec<_>>()
    };
    let before = snapshot();
    let mut db = crate::storage::open(&db_path).unwrap();
    let agents = super::super::initialize(&mut db, home.clone(), None).unwrap();
    let graph = |db: &Connection| {
        let page = list(db, Query::default()).unwrap();
        assert_eq!(page.items.len(), 11);
        let mut shared = vec![];
        let mut counts = vec![];
        let mut result = vec![];
        for row in &page.items {
            let d = detail(db, &row.binding_id).unwrap();
            if row.kind == ResourceKind::Plugin {
                counts.push(d.components.len());
                for child in &d.components {
                    assert_eq!(child.origin, Origin::Plugin);
                    assert_eq!(child.state, ConfigState::Unknown);
                    assert_eq!(
                        detail(db, &child.binding_id)
                            .unwrap()
                            .owner
                            .unwrap()
                            .binding_id,
                        row.binding_id
                    );
                    if child.kind == ResourceKind::Skill {
                        shared.push(child.resource_id.clone());
                    }
                }
            } else if row.origin != Origin::Plugin {
                assert_eq!(row.kind, ResourceKind::Mcp);
                assert!(d.owner.is_none());
            }
            result.push(serde_json::to_value(d).unwrap());
        }
        counts.sort();
        assert_eq!(counts, [1, 1, 2, 2]);
        assert_eq!(shared.len(), 3);
        shared.sort();
        shared.dedup();
        assert_eq!(shared.len(), 2);
        let json = serde_json::to_string(&result).unwrap();
        assert!(!json.contains("NEVER_EXECUTE") && !json.contains("REDACTED_SENTINEL"));
        json
    };
    let first = graph(&db);
    let changes = db.total_changes();
    super::super::refresh(&mut db, &agents).unwrap();
    assert_eq!(changes, db.total_changes());
    drop(db);
    let mut db = crate::storage::open(&db_path).unwrap();
    assert_eq!(graph(&db), first);
    let after = snapshot();
    println!("before={before:?}\nafter={after:?}");
    assert_eq!(before, after);
    fs::write(
        &files[0],
        r#"{"name":"first","version":"1","skills":"./skills","skills":"./other"}"#,
    )
    .unwrap();
    assert!(super::super::refresh(&mut db, &agents).is_err());
    assert_eq!(graph(&db), first);
    fs::write(&files[0], manifest.replace("./skills", "../skills")).unwrap();
    assert!(super::super::refresh(&mut db, &agents).is_err());
    assert_eq!(graph(&db), first);
    fs::write(&files[0], r#"{"name":"first","version":"1"}"#).unwrap();
    super::super::refresh(&mut db, &agents).unwrap();
    assert_eq!(list(&db, Query::default()).unwrap().items.len(), 9);
}

#[test]
fn codex_project_skills_only_registered_roots_share_identity_and_refresh_atomically() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let db_path = tmp.path().join("index.db");
    let repo = home.join("workspace/repo");
    let user = home.join(".codex/skills/local/SKILL.md");
    let shared = repo.join(".agents/skills/shared/SKILL.md");
    let independent = repo.join(".agents/skills/copy/SKILL.md");
    let content = "---\nname: local\ndescription: fixture\n---";
    for file in [&user, &shared, &independent] {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
    }
    fs::write(&user, content).unwrap();
    fs::hard_link(&user, &shared).unwrap();
    fs::write(&independent, content).unwrap();
    for dir in [
        "workspace/.agents/skills/ancestor",
        "workspace/other/.agents/skills/sibling",
        "workspace/repo/.codex/skills/unsupported",
        "workspace/repo/nested/.agents/skills/child",
        "workspace/repo/.agents/skills/.hidden",
    ] {
        let dir = home.join(dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("SKILL.md"),
            "---\nname: excluded\ndescription: sentinel\n---",
        )
        .unwrap();
    }
    fs::create_dir(repo.join(".git")).unwrap();
    let mut db = crate::storage::open(&db_path).unwrap();
    let agents = super::super::initialize(&mut db, home.clone(), None).unwrap();
    let skills = |db: &Connection, scope| {
        list(
            db,
            Query {
                kind: Some(ResourceKind::Skill),
                scope,
                ..Default::default()
            },
        )
        .unwrap()
        .items
    };
    let old = skills(&db, None);
    assert_eq!(old.len(), 1);
    let project = register_project(&db, &repo).unwrap();
    let scoped = |db: &Connection| skills(db, Some(ScopeFilter::Project(project.id.clone())));
    super::super::refresh(&mut db, &agents).unwrap();
    assert_eq!(skills(&db, None).len(), 3);
    assert_eq!(
        skills(&db, Some(ScopeFilter::User))[0].binding_id,
        old[0].binding_id
    );
    let rows = scoped(&db);
    assert_eq!(rows.len(), 2);
    assert_ne!(rows[0].resource_id, rows[1].resource_id);
    let linked = rows
        .iter()
        .find(|r| r.resource_id == old[0].resource_id)
        .unwrap();
    assert_ne!(linked.binding_id, old[0].binding_id);
    assert!(rows.iter().all(|r| r.origin == Origin::Project
        && r.state == ConfigState::Unknown
        && r.status == FileStatus::Normal));
    super::super::preference(&db, &linked.resource_id, true, true).unwrap();
    let count = db.total_changes();
    super::super::refresh(&mut db, &agents).unwrap();
    assert_eq!(count, db.total_changes());
    drop(db);
    let mut db = crate::storage::open(&db_path).unwrap();
    let after = detail(&db, &linked.binding_id).unwrap().entry;
    assert!(after.authored && after.favorite);
    assert_eq!(after.version, linked.version);
    assert_eq!(fs::read_to_string(&shared).unwrap(), content);
    let added = repo.join(".agents/skills/new/SKILL.md");
    fs::create_dir_all(added.parent().unwrap()).unwrap();
    fs::write(&added, "broken").unwrap();
    fs::remove_file(&independent).unwrap();
    fs::write(&shared, content.replace("local", "fresh")).unwrap();
    let bad = repo.join(".agents/skills/failure/SKILL.md");
    fs::create_dir_all(&bad).unwrap();
    assert!(super::super::refresh(&mut db, &agents).is_err());
    assert_eq!(scoped(&db).len(), 2);
    assert_eq!(
        detail(&db, &linked.binding_id).unwrap().entry.version,
        linked.version
    );
    assert_eq!(
        detail(&db, &old[0].binding_id).unwrap().entry.version,
        old[0].version
    );
    fs::remove_dir(&bad).unwrap();
    super::super::refresh(&mut db, &agents).unwrap();
    let updated = detail(&db, &linked.binding_id).unwrap().entry;
    assert_ne!(updated.version, linked.version);
    assert!(matches!(updated.definition,Definition::Skill{name} if name=="fresh"));
    assert!(updated.favorite && updated.authored);
    assert_eq!(scoped(&db).len(), 2);
    assert!(scoped(&db).iter().any(|r| r.status == FileStatus::Invalid));
    assert_eq!(
        updated.version,
        detail(&db, &old[0].binding_id).unwrap().entry.version
    );
}

#[cfg(windows)]
#[test]
fn codex_project_skills_rejects_redirected_root() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let repo = home.join("repo");
    let outside = home.join("unregistered/skills");
    fs::create_dir_all(&outside).unwrap();
    fs::create_dir(&repo).unwrap();
    fs::create_dir_all(home.join(".codex/skills")).unwrap();
    let mut db = crate::storage::open(&home.join("index.db")).unwrap();
    let agents = super::super::initialize(&mut db, home.into(), None).unwrap();
    register_project(&db, &repo).unwrap();
    junction::create(&outside, repo.join(".agents")).unwrap();
    // A junction at the intermediate directory must not expose its skills subtree.
    fs::create_dir_all(outside.join("skills/other")).unwrap();
    fs::write(outside.join("skills/other/SKILL.md"), "sentinel").unwrap();
    assert!(matches!(
        super::super::refresh(&mut db, &agents),
        Err(Failure {
            kind: IndexError::InvalidRoot,
            ..
        })
    ));
    assert!(list(&db, Query::default()).unwrap().items.is_empty());
}

#[test]
fn plugin_configuration_is_scoped_to_identity_and_does_not_claim_runtime() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let put = |relative: &str, text: &str| {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    };
    let codex_config = put(
        "codex-a/config.toml",
        r#"
[plugins."same@market-a"]
enabled = true
[plugins."same@market-b"]
enabled = false
[plugins."bad@market-a"]
enabled = "true"
[plugins."other@market-a"]
[plugins."unrelated@market-a".mcp_servers.server]
secret = "PLUGIN_PRIVATE_SENTINEL"
"#,
    );
    let codex_b = put(
        "codex-b/config.toml",
        r#"
[plugins."same@market-a"]
enabled = false
"#,
    );
    for (instance, market, name, version) in [
        ("codex-a", "market-a", "same", "1"),
        ("codex-a", "market-a", "same", "2"),
        ("codex-a", "market-b", "same", "1"),
        ("codex-a", "market-c", "same", "1"),
        ("codex-a", "market-a", "bad", "1"),
        ("codex-a", "market-a", "other", "1"),
        ("codex-b", "market-a", "same", "1"),
    ] {
        put(
            &format!(
                "{instance}/plugins/cache/{market}/{name}/{version}/.codex-plugin/plugin.json"
            ),
            &serde_json::json!({"name":name,"version":version}).to_string(),
        );
    }
    let claude = put(
        "claude/settings.json",
        r#"{"enabledPlugins":{"receipt@market-a":false,"receipt@market-b":true,"wrong@market-a":"true","alias@market-a":true,"alias@market-b":false},"env":{"PRIVATE":"PLUGIN_PRIVATE_SENTINEL"}}"#,
    );
    let mut receipts = serde_json::Map::new();
    for (id, folder) in [
        ("receipt@market-a", "first"),
        ("receipt@market-b", "second"),
        ("wrong@market-a", "wrong"),
        ("alias@market-a", "ambiguous"),
        ("alias@market-b", "ambiguous"),
    ] {
        let manifest = put(
            &format!("claude/plugins/cache/local/{folder}/1/.claude-plugin/plugin.json"),
            r#"{"name":"different-display-name"}"#,
        );
        receipts.insert(id.into(), serde_json::json!([{"scope":"user","installPath":manifest.parent().unwrap().parent().unwrap()}]));
    }
    put(
        "claude/plugins/installed_plugins.json",
        &serde_json::json!({"version":2,"plugins":receipts}).to_string(),
    );
    for profile in ["dev", "lab"] {
        put(
            &format!("harness/profiles/{profile}/package.json"),
            r#"{"dsh":{"profile":{"bundles":["sample"]}}}"#,
        );
        put(
            &format!("harness/profiles/{profile}/node_modules/sample/package.json"),
            r#"{"name":"sample","dsh":{"bundle":{"patch":"./patch.yml"}}}"#,
        );
        put(
            &format!("harness/profiles/{profile}/node_modules/sample/patch.yml"),
            "[]",
        );
    }
    let agents = [
        (Client::Codex, "codex-a"),
        (Client::Codex, "codex-b"),
        (Client::ClaudeCode, "claude"),
        (Client::DeepSeekHarness, "harness"),
    ]
    .into_iter()
    .map(|(client, path)| {
        crate::agents::discover(client, root.join(path), Discovery::Manual)
            .unwrap()
            .unwrap()
    })
    .collect::<Vec<_>>();
    let snapshot = || {
        [&codex_config, &codex_b, &claude].map(|path| {
            (
                fs::read(path).unwrap(),
                fs::metadata(path).unwrap().modified().unwrap(),
            )
        })
    };
    let original = snapshot();
    let db_path = root.join("agentdeck.db");
    let mut db = crate::storage::open(&db_path).unwrap();
    super::super::refresh(&mut db, &agents).unwrap();
    let list_plugins = |db: &Connection| {
        list(
            db,
            Query {
                kind: Some(ResourceKind::Plugin),
                ..Default::default()
            },
        )
        .unwrap()
        .items
    };
    let row_by_path = |rows: Vec<Entry>, relative: &str| {
        rows.into_iter()
            .find(|r| Path::new(&r.target).starts_with(root.join(relative)))
            .unwrap()
    };
    let settings = |db: &Connection, relative: &str| {
        let row = row_by_path(list_plugins(db), relative);
        assert_eq!(row.state, ConfigState::Unknown);
        let result = detail(db, &row.binding_id).unwrap();
        assert_eq!(
            serde_json::to_value(&row).unwrap(),
            serde_json::to_value(&result.entry).unwrap()
        );
        row.plugin_configuration.unwrap()
    };
    let rows = list_plugins(&db);
    assert_eq!(rows.len(), 13);
    for (path, expected, market, version) in [
        (
            "codex-a/plugins/cache/market-a/same/1",
            PluginSetting::Enabled,
            "market-a",
            "1",
        ),
        (
            "codex-a/plugins/cache/market-a/same/2",
            PluginSetting::Enabled,
            "market-a",
            "2",
        ),
        (
            "codex-a/plugins/cache/market-b/same/1",
            PluginSetting::Disabled,
            "market-b",
            "1",
        ),
        (
            "codex-a/plugins/cache/market-c/same/1",
            PluginSetting::Unspecified,
            "market-c",
            "1",
        ),
        (
            "codex-a/plugins/cache/market-a/bad/1",
            PluginSetting::Unavailable,
            "market-a",
            "1",
        ),
        (
            "codex-a/plugins/cache/market-a/other/1",
            PluginSetting::Unspecified,
            "market-a",
            "1",
        ),
        (
            "codex-b/plugins/cache/market-a/same/1",
            PluginSetting::Disabled,
            "market-a",
            "1",
        ),
    ] {
        let evidence = settings(&db, path);
        assert_eq!(evidence.setting, expected);
        assert_eq!(evidence.market.as_deref(), Some(market));
        assert_eq!(evidence.cache_version.as_deref(), Some(version));
    }
    for (folder, expected, market) in [
        ("first", PluginSetting::Disabled, Some("market-a")),
        ("second", PluginSetting::Enabled, Some("market-b")),
        ("wrong", PluginSetting::Unavailable, Some("market-a")),
        ("ambiguous", PluginSetting::Unavailable, None),
    ] {
        let evidence = settings(&db, &format!("claude/plugins/cache/local/{folder}"));
        assert_eq!(evidence.setting, expected);
        assert_eq!(evidence.market.as_deref(), market);
    }
    for profile in ["dev", "lab"] {
        let evidence = settings(&db, &format!("harness/profiles/{profile}"));
        assert_eq!(evidence.setting, PluginSetting::Declared);
        assert_eq!(evidence.profile.as_deref(), Some(profile));
        assert!(evidence.market.is_none());
    }
    assert_eq!(snapshot(), original);
    let first = row_by_path(rows, "codex-a/plugins/cache/market-a/same/1");
    let before = db.total_changes();
    super::super::refresh(&mut db, &agents).unwrap();
    assert_eq!(db.total_changes(), before);

    // Old JSON snapshots have no new field and remain readable until refresh.
    db.execute(
        "UPDATE local_entries SET data=json_remove(data, '$.plugin_configuration') WHERE id=?1",
        [&first.binding_id],
    )
    .unwrap();
    assert!(
        detail(&db, &first.binding_id)
            .unwrap()
            .entry
            .plugin_configuration
            .is_none()
    );
    super::super::refresh(&mut db, &agents).unwrap();
    assert_eq!(
        detail(&db, &first.binding_id)
            .unwrap()
            .entry
            .plugin_configuration
            .unwrap()
            .setting,
        PluginSetting::Enabled
    );

    // Refresh picks up each change without switching bindings or effective state.
    fs::write(
        &codex_config,
        "[plugins.\"same@market-a\"]\nenabled=false\n",
    )
    .unwrap();
    fs::remove_file(&claude).unwrap();
    super::super::refresh(&mut db, &agents).unwrap();
    let changed = detail(&db, &first.binding_id).unwrap().entry;
    assert_eq!(changed.resource_id, first.resource_id);
    assert_eq!(changed.version, first.version);
    assert_eq!(changed.state, ConfigState::Unknown);
    assert_eq!(
        changed.plugin_configuration.unwrap().setting,
        PluginSetting::Disabled
    );
    assert_eq!(
        settings(&db, "claude/plugins/cache/local/first").setting,
        PluginSetting::Unspecified
    );

    fs::write(&claude, "invalid JSON").unwrap();
    fs::remove_file(&codex_config).unwrap();
    super::super::refresh(&mut db, &agents).unwrap();
    assert_eq!(
        settings(&db, "codex-a/plugins/cache/market-a/same/1").setting,
        PluginSetting::Unspecified
    );
    assert_eq!(
        settings(&db, "claude/plugins/cache/local/first").setting,
        PluginSetting::Unavailable
    );
    let stable = serde_json::to_value(list_plugins(&db)).unwrap();
    // Preserve the existing all-or-nothing behavior if another Codex reader rejects a broken TOML file.
    fs::write(&codex_config, "[broken").unwrap();
    assert!(super::super::refresh(&mut db, &agents).is_err());
    assert_eq!(serde_json::to_value(list_plugins(&db)).unwrap(), stable);
    drop(db);
    let db = crate::storage::open(&db_path).unwrap();
    assert_eq!(serde_json::to_value(list_plugins(&db)).unwrap(), stable);
    let raw = fs::read(&db_path).unwrap();
    assert!(
        !raw.windows(b"PLUGIN_PRIVATE_SENTINEL".len())
            .any(|w| w == b"PLUGIN_PRIVATE_SENTINEL")
    );
}
