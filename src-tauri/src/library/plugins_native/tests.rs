#![cfg(windows)]
use super::*;
use serde_json::json;

fn write(root: &Path, relative: &str, content: &str) -> PathBuf {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, content).unwrap();
    path
}
fn install_receipt(root: &Path, version: &str) {
    let package = write(
        root,
        &format!("plugins/cache/local/example/{version}/.claude-plugin/plugin.json"),
        &json!({"name":"manifest-alias", "version":version}).to_string(),
    );
    let directory = package.parent().unwrap().parent().unwrap();
    write(
        root,
        "plugins/installed_plugins.json",
        &json!({"version":2,"plugins":{
            "example@local":[{"scope":"user","version":version,"installPath":directory}]
        }})
        .to_string(),
    );
}

#[test]
fn native_plugin_operations_revalidate_and_report_observed_disk_state_without_running_cli() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join(".claude");
    let local = root.join("local-source");
    let source = write(
        &local,
        ".claude-plugin/marketplace.json",
        r#"{"name":"local","plugins":[{"name":"example","source":"./example","version":"1.0.0"},{"name":"unsafe-source","source":{"source":"command","command":"NEVER_RUN"}}]}"#,
    );
    write(
        &local,
        "example/.claude-plugin/plugin.json",
        r#"{"name":"manifest-alias","version":"1.0.0"}"#,
    );
    write(
        &root,
        "plugins/installed_plugins.json",
        r#"{"version":2,"plugins":{}}"#,
    );
    write(
        &root,
        "plugins/known_marketplaces.json",
        &json!({
            "local":{"source":{"source":"directory","path":local},"installLocation":local}
        })
        .to_string(),
    );
    let settings = write(
        &root,
        "settings.json",
        r#"{"sentinel":"SYNTHETIC_CONFIG_VALUE"}"#,
    );
    let exe = write(home.path(), "claude.exe", "fixture only, never executed");
    let mut db = crate::storage::open(&home.path().join("skills.db")).unwrap();
    let agents = resources::initialize(&mut db, home.path().into(), None).unwrap();
    let agent = agents
        .iter()
        .find(|a| a.client == Client::ClaudeCode)
        .unwrap();
    let caps = capabilities(&db, Client::ClaudeCode).unwrap();
    assert_eq!((caps.catalog_entries, caps.installed_entries), (1, 0));
    assert!(matches!(caps.install, NativeAvailability::RequiresCli));
    let plan = |db: &Connection, action| {
        preview(
            db,
            NativeRequest {
                instance_id: agent.id.clone(),
                id: "example@local".into(),
                profile: None,
                action,
                executable: exe.clone(),
            },
        )
        .unwrap()
    };
    let before_edit = plan(&db, NativeAction::Install);
    let original = fs::read(&exe).unwrap();
    let time = exe.metadata().unwrap().modified().unwrap();
    fs::write(&exe, vec![b'X'; original.len()]).unwrap();
    fs::File::options()
        .write(true)
        .open(&exe)
        .unwrap()
        .set_modified(time)
        .unwrap();
    assert_eq!(exe.metadata().unwrap().modified().unwrap(), time);
    assert!(matches!(
        apply_with(&mut db, &before_edit, |_, _, _| panic!(
            "changed CLI executed"
        )),
        Err(TargetDrift)
    ));
    fs::write(&exe, original).unwrap();
    let first = plan(&db, NativeAction::Install);
    assert!(matches!(
        apply(&mut db, &first, false),
        Err(ConfirmationRequired)
    ));
    write(
        &root,
        "settings.json",
        r#"{"sentinel":"SYNTHETIC_CONFIG_VALUE","external":true}"#,
    );
    assert!(matches!(
        apply_with(&mut db, &first, |_, _, _| panic!("stale command executed")),
        Err(TargetDrift)
    ));

    let actual = plan(&db, NativeAction::Install);
    let no_change = apply_with(&mut db, &actual, |_, _, _| Run::Exit(0)).unwrap();
    assert_eq!(no_change.outcome, NativeOutcome::Unverified);
    let installed = apply_with(&mut db, &actual, |_, a, args| {
        assert_eq!(
            args,
            ["plugin", "install", "example@local", "--scope", "user"]
        );
        install_receipt(Path::new(&a.root), "1.0.0");
        Run::Exit(0)
    })
    .unwrap();
    assert_eq!(installed.outcome, NativeOutcome::Applied);
    assert!(installed.index_refreshed);
    assert_eq!(
        (capabilities(&db, Client::ClaudeCode)
            .unwrap()
            .installed_entries),
        1
    );
    assert_eq!(
        fs::read(
            crate::backup::location(&db)
                .unwrap()
                .join(&installed.backup_id)
                .join("settings.json")
        )
        .unwrap(),
        fs::read(&settings).unwrap()
    );

    let update = plan(&db, NativeAction::Update);
    let unchanged = apply_with(&mut db, &update, |_, _, args| {
        assert_eq!(
            args,
            ["plugin", "update", "example@local", "--scope", "user"]
        );
        Run::Exit(0)
    })
    .unwrap();
    assert_eq!(unchanged.outcome, NativeOutcome::Unchanged);
    let failed = apply_with(&mut db, &update, |_, a, _| {
        install_receipt(Path::new(&a.root), "2.0.0");
        Run::Exit(1)
    })
    .unwrap();
    assert_eq!(failed.outcome, NativeOutcome::Failed);
    assert_eq!(failed.after, Some(PluginState::Installed));
    assert_eq!(
        list_targets(&db, &agent.id).unwrap()[0].version.as_deref(),
        Some("2.0.0")
    );

    let remove = plan(&db, NativeAction::Uninstall);
    let removed = apply_with(&mut db, &remove, |_, a, args| {
        assert_eq!(
            args,
            ["plugin", "uninstall", "example@local", "--scope", "user"]
        );
        write(
            Path::new(&a.root),
            "plugins/installed_plugins.json",
            r#"{"version":2,"plugins":{}}"#,
        );
        Run::Exit(0)
    })
    .unwrap();
    assert_eq!(removed.outcome, NativeOutcome::Applied);
    assert_eq!(
        capabilities(&db, Client::ClaudeCode)
            .unwrap()
            .installed_entries,
        0
    );
    assert!(fs::read_to_string(source).unwrap().contains("NEVER_RUN"));
    assert!(fs::read_to_string(settings).unwrap().contains("external"));
}

#[test]
fn codex_personal_market_and_harness_profile_keep_actions_scoped_to_positive_evidence() {
    let home = tempfile::tempdir().unwrap();
    let path = home.path();
    write(
        path,
        ".codex/config.toml",
        "[plugins.'example@local']\nenabled=false\n",
    );
    write(
        path,
        ".agents/plugins/marketplace.json",
        r#"{"name":"local","plugins":[{"name":"example","source":{"source":"local","path":"./bundles/example"}},{"name":"new","source":{"source":"local","path":"./bundles/new"}},{"name":"git-only","source":{"source":"git-subdir","path":"./bundles/example","url":"https://example.invalid"}}]}"#,
    );
    for name in ["example", "new"] {
        write(
            path,
            &format!("bundles/{name}/plugin.json"),
            &format!(r#"{{"name":"{name}"}}"#),
        );
    }
    write(
        path,
        ".codex/plugins/cache/local/example/1/.codex-plugin/plugin.json",
        r#"{"name":"example","version":"1"}"#,
    );
    write(
        path,
        ".dsh/profiles/web/package.json",
        r#"{"dependencies":{"fixture-plugin":"^1.0.0"},"dsh":{"profile":{"bundles":["fixture-plugin"]}}}"#,
    );
    write(
        path,
        ".dsh/profiles/web/node_modules/fixture-plugin/package.json",
        r#"{"name":"fixture-plugin","version":"1.2.3","dsh":{"bundle":{"patch":"empty.yml"}}}"#,
    );
    write(
        path,
        ".dsh/profiles/web/node_modules/fixture-plugin/empty.yml",
        "[]",
    );
    let mut db = crate::storage::open(&path.join("skills.db")).unwrap();
    let agents = resources::initialize(&mut db, path.into(), None).unwrap();
    let codex = agents
        .iter()
        .find(|agent| agent.client == Client::Codex)
        .unwrap();
    let codex_targets = list_targets(&db, &codex.id).unwrap();
    assert_eq!(codex_targets.len(), 2);
    assert_eq!(codex_targets[0].actions, [NativeAction::Uninstall]);
    assert_eq!(codex_targets[1].actions, [NativeAction::Install]);
    assert_eq!(
        command_args(Client::Codex, &codex_targets[1], NativeAction::Install),
        ["plugin", "add", "new@local"]
    );
    assert_eq!(
        command_args(Client::Codex, &codex_targets[0], NativeAction::Uninstall),
        ["plugin", "remove", "example@local"]
    );
    let dsh = agents
        .iter()
        .find(|agent| agent.client == Client::DeepSeekHarness)
        .unwrap();
    let bundles = list_targets(&db, &dsh.id).unwrap();
    assert_eq!(bundles[0].actions, [NativeAction::Uninstall]);
    assert_eq!(
        command_args(
            Client::DeepSeekHarness,
            &bundles[0],
            NativeAction::Uninstall
        ),
        ["plugin", "--profile", "web", "remove", "fixture-plugin"]
    );
    let dsh_exe = write(path, "dsh.exe", "fixture only");
    let harness_plan = |db: &Connection| {
        preview(
            db,
            NativeRequest {
                instance_id: dsh.id.clone(),
                id: "fixture-plugin".into(),
                profile: Some("web".into()),
                action: NativeAction::Uninstall,
                executable: dsh_exe.clone(),
            },
        )
        .unwrap()
    };
    let remove = harness_plan(&db);
    let partial = apply_with(&mut db, &remove, |_, agent, args| {
        assert_eq!(
            args,
            ["plugin", "--profile", "web", "remove", "fixture-plugin"]
        );
        write(
            Path::new(&agent.root),
            "profiles/web/package.json",
            r#"{"dependencies":{"fixture-plugin":"^1.0.0"},"dsh":{"profile":{"bundles":[]}}}"#,
        );
        Run::Exit(0)
    })
    .unwrap();
    assert_eq!(partial.outcome, NativeOutcome::Unverified);
    write(
        path,
        ".dsh/profiles/web/package.json",
        r#"{"dependencies":{"fixture-plugin":"^1.0.0"},"dsh":{"profile":{"bundles":["fixture-plugin"]}}}"#,
    );
    let remove = harness_plan(&db);
    let complete = apply_with(&mut db, &remove, |_, agent, _| {
        write(
            Path::new(&agent.root),
            "profiles/web/package.json",
            r#"{"dsh":{"profile":{"bundles":[]}}}"#,
        );
        Run::Exit(0)
    })
    .unwrap();
    assert_eq!(complete.outcome, NativeOutcome::Applied);

    let codex_exe = write(path, "codex.exe", "fixture only");
    let add = preview(
        &db,
        NativeRequest {
            instance_id: codex.id.clone(),
            id: "new@local".into(),
            profile: None,
            action: NativeAction::Install,
            executable: codex_exe.clone(),
        },
    )
    .unwrap();
    let added = apply_with(&mut db, &add, |_, agent, args| {
        assert_eq!(args, ["plugin", "add", "new@local"]);
        write(
            Path::new(&agent.root),
            "config.toml",
            "[plugins.'example@local']\nenabled=false\n[plugins.'new@local']\nenabled=true\n",
        );
        write(
            Path::new(&agent.root),
            "plugins/cache/local/new/local/.codex-plugin/plugin.json",
            r#"{"name":"new","version":"1"}"#,
        );
        Run::Exit(0)
    })
    .unwrap();
    assert_eq!(added.outcome, NativeOutcome::Applied);
    let remove = preview(
        &db,
        NativeRequest {
            instance_id: codex.id.clone(),
            id: "new@local".into(),
            profile: None,
            action: NativeAction::Uninstall,
            executable: codex_exe,
        },
    )
    .unwrap();
    let partial = apply_with(&mut db, &remove, |_, agent, _| {
        write(
            Path::new(&agent.root),
            "config.toml",
            "[plugins.'example@local']\nenabled=false\n",
        );
        Run::Exit(0)
    })
    .unwrap();
    assert_eq!(partial.after, Some(PluginState::Uncertain));
    assert_eq!(partial.outcome, NativeOutcome::Unverified);
}
