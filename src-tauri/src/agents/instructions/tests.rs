use super::*;
use crate::resources::{Discovery, inventory::register_project};
use std::fs;

fn register_agent(db: &Connection, root: &Path, client: Client) -> String {
    let root = path_text(&root.canonicalize().unwrap()).unwrap();
    let agent = Agent {
        id: client.instance_id(&root),
        client,
        root,
        name: "Synthetic".into(),
        discovery: Discovery::Manual,
        capabilities: Vec::new(),
    };
    db.execute(
        "INSERT INTO agents VALUES(?,?)",
        rusqlite::params![agent.id, serde_json::to_string(&agent).unwrap()],
    )
    .unwrap();
    agent.id
}

#[test]
fn codex_scopes_override_fallback_and_byte_limit() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let other = temp.path().join("other");
    let project = temp.path().join("project");
    let child = project.join("src");
    for path in [&home, &other, &child] {
        fs::create_dir_all(path).unwrap();
    }
    fs::write(
        home.join("config.toml"),
        "project_doc_max_bytes=6\nproject_doc_fallback_filenames=['TEAM.md']",
    )
    .unwrap();
    fs::write(home.join("AGENTS.override.md"), "\n").unwrap();
    fs::write(home.join("AGENTS.md"), "global preferences").unwrap();
    fs::write(other.join("AGENTS.md"), "other instance").unwrap();
    fs::create_dir(project.join(".git")).unwrap();
    fs::write(project.join("AGENTS.override.md"), "root").unwrap();
    fs::write(project.join("AGENTS.md"), "shadowed").unwrap();
    fs::write(child.join("TEAM.md"), "中文").unwrap();
    let db = crate::storage::open(&temp.path().join("index.db")).unwrap();
    let project = register_project(&db, &project).unwrap();
    let instance_id = register_agent(&db, &home, Client::Codex);
    let other_id = register_agent(&db, &other, Client::Codex);
    let mut query = InstructionQuery {
        instance_id,
        project_id: Some(project.id),
        directory: "src".into(),
        target_file: None,
    };
    let found = scan(&db, &query).unwrap();
    assert_eq!(found.byte_limit, Some(6));
    assert_eq!(
        found
            .candidates
            .iter()
            .map(|file| file.state)
            .collect::<Vec<_>>(),
        [
            InstructionState::Empty,
            InstructionState::Selected,
            InstructionState::Selected,
            InstructionState::Shadowed,
            InstructionState::Missing,
            InstructionState::Missing,
            InstructionState::Missing,
            InstructionState::Limited,
        ]
    );
    assert_eq!(found.candidates.last().unwrap().included_bytes, Some(2));
    let global = found.candidates[1].id.as_deref().unwrap();
    assert_eq!(
        read(&db, &query, global).unwrap().text,
        "global preferences"
    );
    query.instance_id = other_id;
    assert!(read(&db, &query, global).is_err());
    query.directory = "../other".into();
    assert!(matches!(scan(&db, &query), Err(IndexError::InvalidRoot)));
}

#[test]
fn claude_condition_and_cycle_are_distinct_from_markdown_links() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let project = temp.path().join("project");
    let rules = project.join(".claude/rules");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&rules).unwrap();
    fs::write(
        project.join("CLAUDE.md"),
        "[reference](guide.md)\n@guide.md\n",
    )
    .unwrap();
    fs::write(project.join("guide.md"), "@CLAUDE.md\n").unwrap();
    fs::write(rules.join("a.md"), "@b.md\n").unwrap();
    fs::write(rules.join("b.md"), "synthetic shared rule").unwrap();
    fs::write(
        rules.join("conditional.md"),
        "---\npaths: [web/**]\n---\n@../../extra.md\n",
    )
    .unwrap();
    fs::write(project.join("extra.md"), "synthetic").unwrap();
    let db = crate::storage::open(&temp.path().join("index.db")).unwrap();
    let project = register_project(&db, &project).unwrap();
    let instance_id = register_agent(&db, &home, Client::ClaudeCode);
    let query = InstructionQuery {
        instance_id,
        project_id: Some(project.id),
        directory: String::new(),
        target_file: Some("api/item.rs".into()),
    };
    let found = scan(&db, &query).unwrap();
    assert_eq!(
        found
            .candidates
            .iter()
            .filter(|item| item.path.ends_with("b.md"))
            .count(),
        1
    );
    assert_eq!(
        found
            .candidates
            .iter()
            .find(|item| item.path.ends_with("conditional.md"))
            .unwrap()
            .state,
        InstructionState::ConditionMismatch
    );
    assert!(
        !found
            .candidates
            .iter()
            .any(|item| item.path.ends_with("extra.md"))
    );
    for expected in [
        ReferenceState::MarkdownLink,
        ReferenceState::NativeImport,
        ReferenceState::Cycle,
        ReferenceState::ConditionalImport,
    ] {
        assert!(
            found
                .references
                .iter()
                .any(|reference| reference.state == expected)
        );
    }
}
