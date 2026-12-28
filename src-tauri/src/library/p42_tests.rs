#![cfg(windows)]
use super::*;
use batch::{BatchStatus::*, DistributionRequest};
use github::{FileDelta, GithubCandidate, GithubSource};
use mcp_template::{McpTemplate, TemplateError, TemplateTransport};
use resources::Client;

fn fixture() -> (tempfile::TempDir, Connection, Vec<resources::Agent>) {
    let tmp = tempfile::tempdir().unwrap();
    for name in [".codex", ".claude", ".dsh"] {
        fs::create_dir_all(tmp.path().join(name).join("skills")).unwrap()
    }
    fs::write(
        tmp.path().join(".codex/config.toml"),
        "# keep\r\n[mcp_servers.existing]\r\ncommand='NEVER_EXECUTE'\r\n",
    )
    .unwrap();
    fs::write(
        tmp.path().join(".claude.json"),
        r#"{"mcpServers":{"existing":{"command":"NEVER_EXECUTE"}}}"#,
    )
    .unwrap();
    fs::write(tmp.path().join(".dsh/cordis.patch.yml"),"- id: old\n  name: '@deepseek-ai/dsh-mcp-client'\n  config:\n    serverName: existing\n    transport: stdio\n    command: NEVER_EXECUTE\n").unwrap();
    let mut db = crate::storage::open(&tmp.path().join("skills.db")).unwrap();
    let agents = resources::initialize(&mut db, tmp.path().into(), None).unwrap();
    assert_eq!(agents.len(), 3);
    (tmp, db, agents)
}
#[test]
fn partial_success() {
    let (_tmp, mut db, a) = fixture();
    let i = mutate(&mut db, |tx| create(tx, "probe")).unwrap();
    let request = |id: &str| DistributionRequest {
        library_item_id: i.id.clone(),
        instance_id: id.into(),
        scope: Scope::User,
        conflict_mode: ConflictMode::Reject,
    };
    let r = batch::distribute_many(
        &mut db,
        vec![request(&a[0].id), request(&a[0].id), request("missing")],
    );
    assert_eq!(
        r.iter().map(|r| &r.status).collect::<Vec<_>>(),
        [&Succeeded, &Skipped, &Failed]
    );
    assert!(
        Path::new(&a[0].root)
            .join("skills/probe/SKILL.md")
            .is_file()
    );
    assert_eq!(list(&db).unwrap().distributions.len(), 1);
    let id: String = db
        .query_row("SELECT id FROM skills", [], |r| r.get(0))
        .unwrap();
    resources::preference(&db, &id, true, false).unwrap();
    assert_eq!(
        batch::authored(&db, vec![id.clone()], true)[0].status,
        Succeeded
    );
    assert_eq!(
        batch::authored(&db, vec![id.clone()], true)[0].status,
        Skipped
    );
    assert!(
        db.query_row(
            "SELECT favorite AND authored FROM preferences WHERE id=?",
            [id],
            |r| r.get::<_, bool>(0)
        )
        .unwrap()
    );
}
fn candidate(root: &Path, letter: &str) -> GithubCandidate {
    GithubCandidate {
        source: GithubSource {
            repo: "https://github.com/team/repo".into(),
            subpath: "sample".into(),
            commit: letter.repeat(40),
        },
        snapshot: Some(root.into()),
    }
}
#[test]
fn snapshot_validation_and_rollback() {
    let (tmp, mut db, agents) = fixture();
    let a = tmp.path().join("a");
    let b = tmp.path().join("b");
    for (p, v) in [(&a, "before"), (&b, "after")] {
        fs::create_dir_all(p.join("sample")).unwrap();
        fs::write(p.join("sample/SKILL.md"), v).unwrap();
        fs::write(p.join("sample/run.cmd"), "echo NEVER_RUN").unwrap();
    }
    let old = candidate(&a, "a");
    let next = candidate(&b, "b");
    let mut bad = old.clone();
    bad.snapshot = None;
    assert!(matches!(
        github::prepare(&bad, false, true).and_then(|p| github::preview(&p)),
        Err(UnsupportedNetworkTransport)
    ));
    for repo in [
        "http://github.com/team/repo",
        "https://evil.com/team/repo",
        "https://github.com/team/-rf",
        "https://github.com/../repo",
        "https://github.com/team/a?ref=x",
    ] {
        let mut bad = old.clone();
        bad.source.repo = repo.into();
        assert!(
            github::prepare(&bad, false, true)
                .and_then(|p| github::preview(&p))
                .is_err()
        );
    }
    for path in ["../sample", "C:/sample", "sample/../../a", "sample\\bad"] {
        let mut bad = old.clone();
        bad.source.subpath = path.into();
        assert!(
            github::prepare(&bad, false, true)
                .and_then(|p| github::preview(&p))
                .is_err()
        );
    }
    let old = github::prepare(&old, false, true).unwrap();
    let next_commit = next.source.commit.clone();
    let next = github::prepare(&next, false, true).unwrap();
    junction::create(&b, a.join("sample/escape")).unwrap();
    assert!(matches!(github::preview(&old), Err(UnsafePath)));
    fs::remove_dir(a.join("sample/escape")).unwrap();
    let plan = github::preview(&old).unwrap();
    let i = github::import(&mut db, &old, &plan.version).unwrap();
    for agent in &agents[..2] {
        mutate(&mut db, |tx| {
            distribute(tx, &i.id, &agent.id, Scope::User, ConflictMode::Reject)
        })
        .unwrap();
    }
    let p = github::update_preview(&db, &i.id, &next).unwrap();
    assert_eq!(p.distributions.len(), 2);
    assert_eq!(p.changes, vec![FileDelta::Modified("SKILL.md".into())]);
    assert_eq!(
        github::apply_checked(&mut db, &next, &p, true, |_, _| Ok(false)),
        Err(TargetDrift)
    );
    assert_eq!(
        fs::read(source(&db, &i).unwrap().join("SKILL.md")).unwrap(),
        b"before"
    );
    let op = github::apply(&mut db, &next, &p, true).unwrap();
    assert!(item(&db, &i.id).unwrap().origin.contains(&next_commit));
    assert_eq!(
        fs::read(
            backup::location(&db)
                .unwrap()
                .join(op)
                .join("snapshot/SKILL.md")
        )
        .unwrap(),
        b"before"
    );
    for a in &agents[..2] {
        assert_eq!(
            fs::read(Path::new(&a.root).join("skills/sample/SKILL.md")).unwrap(),
            b"after"
        )
    }
    assert!(health(&db).unwrap().is_empty());
}
fn template() -> McpTemplate {
    McpTemplate {
        transport: TemplateTransport::Stdio,
        command: Some("node".into()),
        args: vec!["${ENV_VAR}".into()],
        cwd: None,
        url: None,
        required_env: vec!["API_TOKEN".into()],
        required_headers: vec![],
    }
}
#[test]
fn template_distribution_and_redaction() {
    let (tmp, mut db, agents) = fixture();
    let mut secret = template();
    secret.args.push("TEMPLATE_SECRET_X".into());
    assert!(matches!(
        mcp_template::save(&mut db, None, None, secret),
        Err(InvalidPackage)
    ));
    let i = mcp_template::save(&mut db, None, None, template()).unwrap();
    let mut originals = vec![];
    for agent in &agents {
        let p = tmp.path().join(match agent.client {
            Client::Codex => ".codex/config.toml",
            Client::ClaudeCode => ".claude.json",
            Client::DeepSeekHarness => ".dsh/cordis.patch.yml",
        });
        let plan = mcp_template::preview(&db, &i.id, &agent.id, Scope::User).unwrap();
        assert!(plan.unsupported_fields.is_empty());
        let op = mcp_template::distribute(
            &mut db,
            &i.id,
            &agent.id,
            Scope::User,
            &i.version,
            &plan.target_token,
            true,
        )
        .unwrap();
        assert!(backup::location(&db).unwrap().join(op).is_file());
        let text = fs::read_to_string(&p).unwrap();
        assert!(
            text.contains("NEVER_EXECUTE")
                && text.contains("${ENV_VAR}")
                && text.contains("${API_TOKEN}")
        );
        originals.push((p, text));
    }
    let mut changed = template();
    changed.command = Some("python".into());
    let updated = mcp_template::save(&mut db, Some(&i.id), Some(&i.version), changed).unwrap();
    for ((p, text), a) in originals.iter().zip(&agents) {
        assert!(fs::read_to_string(p).unwrap() == *text);
        let plan = mcp_template::preview(&db, &i.id, &a.id, Scope::User).unwrap();
        mcp_template::distribute(
            &mut db,
            &i.id,
            &a.id,
            Scope::User,
            &updated.version,
            &plan.target_token,
            true,
        )
        .unwrap();
        assert!(fs::read_to_string(p).unwrap().contains("python"));
    }
    let sse = McpTemplate {
        transport: TemplateTransport::Sse,
        command: None,
        args: vec![],
        cwd: None,
        url: Some("https://example.invalid/sse".into()),
        required_env: vec![],
        required_headers: vec!["Authorization".into()],
    };
    let s = mcp_template::save(&mut db, None, None, sse).unwrap();
    for ((p, _), agent) in originals
        .iter()
        .zip(&agents)
        .filter(|(_, a)| a.client != Client::ClaudeCode)
    {
        let stamp = p.metadata().unwrap().modified().unwrap();
        let bytes = fs::read(p).unwrap();
        let plan = mcp_template::preview(&db, &s.id, &agent.id, Scope::User).unwrap();
        assert!(!plan.unsupported_fields.is_empty());
        assert!(matches!(
            mcp_template::distribute(
                &mut db,
                &s.id,
                &agent.id,
                Scope::User,
                &s.version,
                &plan.target_token,
                true
            ),
            Err(TemplateError::LossyConversionBlocked(_))
        ));
        assert!(
            bytes == fs::read(p).unwrap() && stamp == p.metadata().unwrap().modified().unwrap()
        );
    }
    let db_file = fs::read(tmp.path().join("skills.db")).unwrap();
    for secret in ["TEMPLATE_SECRET_X", "NEVER_EXECUTE"] {
        assert!(
            !db_file
                .windows(secret.len())
                .any(|w| w == secret.as_bytes())
        )
    }
}
#[test]
fn catalog_is_not_an_install() {
    let (_tmp, db, agents) = fixture();
    for a in agents {
        for (kind, proof, origin) in [
            ("Catalog", "Marketplace", "User"),
            ("Plugin", "InstallRecord", "User"),
            ("Plugin", "Manifest", "CacheOnly"),
        ] {
            let data = serde_json::json!({"kind":kind,"proof":proof,"origin":origin});
            db.execute(
                "INSERT INTO local_entries VALUES(?,?,?,NULL,?)",
                params![random(&db).unwrap(), kind, a.id, data.to_string()],
            )
            .unwrap();
        }
        let caps = plugins_native::capabilities(&db, a.client).unwrap();
        assert_eq!((caps.catalog_entries, caps.installed_entries), (1, 1));
        assert_eq!(
            serde_json::to_string(&caps)
                .unwrap()
                .matches("UnsupportedOperation")
                .count(),
            3
        );
    }
}

#[test]
fn managed_mcp_removes_only_the_selected_service_in_all_formats() {
    let (tmp, mut db, agents) = fixture();
    let a = mcp_template::save(&mut db, None, None, template()).unwrap();
    let mut second = template();
    second.command = Some("python".into());
    let b = mcp_template::save(&mut db, None, None, second).unwrap();

    for agent in &agents {
        let (file, base) = match agent.client {
            Client::Codex => (
                ".codex/config.toml",
                "\u{feff}# keep\r\nmodel = 'unchanged'\r\n[mcp_servers.existing]\r\ncommand='NEVER_EXECUTE'",
            ),
            Client::ClaudeCode => (
                ".claude.json",
                "\u{feff}{ \r\n \"keep\": [ 1, 2 ], \"mcpServers\": { \"existing\":{\"command\":\"NEVER_EXECUTE\"} }\r\n}\r\n",
            ),
            Client::DeepSeekHarness => (
                ".dsh/cordis.patch.yml",
                "# keep\n- id: old\n  name: '@deepseek-ai/dsh-mcp-client'\n  config:\n    serverName: existing\n    transport: stdio\n    command: NEVER_EXECUTE # keep this too\n",
            ),
        };
        let path = tmp.path().join(file);
        fs::write(&path, base).unwrap();
        resources::refresh_registered(&mut db).unwrap();

        // Capture B alone to compare all bytes after removing A from the shared file.
        let b_id = deploy_mcp(&mut db, &b, agent);
        let b_only = fs::read(&path).unwrap();
        let plan = mcp_template::preview_remove(&db, &b_id).unwrap();
        mcp_template::remove(&mut db, &b_id, &plan.target_token).unwrap();
        assert_eq!(fs::read(&path).unwrap(), base.as_bytes());
        let a_id = deploy_mcp(&mut db, &a, agent);
        let b_id = deploy_mcp(&mut db, &b, agent);
        assert!(matches!(delete(&db, &a.id), Err(StillDistributed(ids)) if ids.contains(&a_id)));

        let plan = mcp_template::preview_remove(&db, &a_id).unwrap();
        assert_eq!(plan.server_name, a.name);
        let op = mcp_template::remove(&mut db, &a_id, &plan.target_token).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b_only);
        let history = serde_json::to_string(&resources::write::preview(&db, &op).unwrap()).unwrap();
        assert!(history.contains("REDACTED"));
        assert!(!history.contains("NEVER_EXECUTE"));
        assert!(matches!(
            resources::write::apply(&mut db, &op, "", resources::write::Change::Restore(true)),
            Err(resources::write::Error::UnsupportedOperation)
        ));
        let plan = mcp_template::preview_remove(&db, &b_id).unwrap();
        mcp_template::remove(&mut db, &b_id, &plan.target_token).unwrap();
        assert_eq!(fs::read(&path).unwrap(), base.as_bytes());
    }
    assert!(list(&db).unwrap().distributions.is_empty());
}

fn deploy_mcp(db: &mut Connection, template: &LibraryItem, agent: &resources::Agent) -> String {
    let plan = mcp_template::preview(db, &template.id, &agent.id, Scope::User).unwrap();
    mcp_template::distribute(
        db,
        &template.id,
        &agent.id,
        Scope::User,
        &template.version,
        &plan.target_token,
        true,
    )
    .unwrap();
    list(db)
        .unwrap()
        .distributions
        .into_iter()
        .find(|d| d.library_item_id == template.id && d.instance_id == agent.id)
        .unwrap()
        .id
}

#[test]
fn managed_mcp_refuses_drift_missing_targets_and_failed_writes() {
    use std::os::windows::fs::OpenOptionsExt;

    let (tmp, mut db, agents) = fixture();
    let agent = agents.iter().find(|a| a.client == Client::Codex).unwrap();
    let path = tmp.path().join(".codex/config.toml");
    let template = mcp_template::save(&mut db, None, None, template()).unwrap();
    let id = deploy_mcp(&mut db, &template, agent);
    let distributed = fs::read_to_string(&path).unwrap();
    let plan = mcp_template::preview_remove(&db, &id).unwrap();
    let external = format!("# newer external comment\r\n{distributed}");
    fs::write(&path, &external).unwrap();
    assert!(matches!(
        mcp_template::remove(&mut db, &id, &plan.target_token),
        Err(TemplateError::StalePreview)
    ));

    let edited_server = format!("{external}enabled = false\r\n");
    fs::write(&path, &edited_server).unwrap();
    assert!(matches!(
        mcp_template::preview_remove(&db, &id),
        Err(TemplateError::Library(TargetDrift))
    ));
    assert!(
        health(&db)
            .unwrap()
            .contains(&HealthIssue::TargetDrift(id.clone()))
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), edited_server);

    fs::remove_file(&path).unwrap();
    assert!(matches!(
        mcp_template::preview_remove(&db, &id),
        Err(TemplateError::Library(NotFound))
    ));
    assert!(
        health(&db)
            .unwrap()
            .contains(&HealthIssue::BrokenLink(id.clone()))
    );
    assert_eq!(
        delete(&db, &template.id),
        Err(StillDistributed(vec![id.clone()]))
    );

    fs::write(&path, &external).unwrap();
    let plan = mcp_template::preview_remove(&db, &id).unwrap();
    let locked = fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(&path)
        .unwrap();
    assert!(matches!(
        mcp_template::remove(&mut db, &id, &plan.target_token),
        Err(TemplateError::Write(resources::write::Error::ReplaceFailed))
    ));
    assert_eq!(fs::read_to_string(&path).unwrap(), external);
    assert_eq!(list(&db).unwrap().distributions.len(), 1);
    drop(locked);

    mcp_template::remove(&mut db, &id, &plan.target_token).unwrap();
    assert!(
        fs::read_to_string(path)
            .unwrap()
            .starts_with("# newer external comment\r\n# keep")
    );
    assert!(list(&db).unwrap().distributions.is_empty());
}

#[test]
fn managed_mcp_keeps_credential_values_out_of_previews_index_and_export() {
    use crate::datapackage::{self, PackageLanguage, PackageSettings, PackageTheme};
    let (tmp, mut db, agents) = fixture();
    let agent = agents
        .iter()
        .find(|a| a.client == Client::ClaudeCode)
        .unwrap();
    let config = tmp.path().join(".claude.json");
    let sentinel = "ISOLATED_NATIVE_CREDENTIAL_VALUE";
    let original = format!(
        r#"{{"mcpServers":{{"existing":{{"type":"http","url":"https://example.invalid/mcp","headers":{{"Authorization":"{sentinel}"}}}}}}}}"#
    );
    fs::write(&config, &original).unwrap();
    resources::refresh_registered(&mut db).unwrap();

    let template = McpTemplate {
        transport: TemplateTransport::Http,
        command: None,
        args: vec![],
        cwd: None,
        url: Some("https://example.invalid/mcp".into()),
        required_env: vec![],
        required_headers: vec!["Authorization".into()],
    };
    let mut rejected = template.clone();
    rejected.url = Some(format!("https://example.invalid/mcp?token={sentinel}"));
    assert_eq!(
        mcp_template::save(&mut db, None, None, rejected).unwrap_err(),
        InvalidPackage
    );
    let item = mcp_template::save(&mut db, None, None, template).unwrap();
    let preview = mcp_template::preview(&db, &item.id, &agent.id, Scope::User).unwrap();
    let public_preview = serde_json::to_string(&preview).unwrap();
    assert!(public_preview.contains("[REDACTED]") && public_preview.contains("{AUTHORIZATION}"));
    assert!(!public_preview.contains(sentinel));

    let id = deploy_mcp(&mut db, &item, agent);
    let deployed = fs::read_to_string(&config).unwrap();
    assert_eq!(deployed.matches(sentinel).count(), 1);
    assert!(deployed.contains("{AUTHORIZATION}"));
    let plan = mcp_template::preview_remove(&db, &id).unwrap();
    let op = mcp_template::remove(&mut db, &id, &plan.target_token).unwrap();
    assert_eq!(fs::read_to_string(config).unwrap(), original);
    let journal = serde_json::to_string(&resources::write::preview(&db, &op).unwrap()).unwrap();
    let exported = datapackage::export(
        &mut db,
        PackageSettings {
            theme: PackageTheme::System,
            language: PackageLanguage::System,
        },
    )
    .unwrap();
    assert!(exported.content.is_empty());
    assert!(!journal.contains(sentinel) && !exported.json.contains(sentinel));
    assert!(
        !fs::read(tmp.path().join("skills.db"))
            .unwrap()
            .windows(sentinel.len())
            .any(|window| window == sentinel.as_bytes())
    );
}
