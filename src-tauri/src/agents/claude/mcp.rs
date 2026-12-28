use crate::resources::{
    Agent, IndexError,
    inventory::{
        Definition, Effective, Entry, Evidence, LocalScope, McpKey, Origin, Project, Proof,
        Storage, Transport,
    },
};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::{fs, path::Path};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    #[serde(default)]
    mcp_servers: Map<String, Value>,
}

/// The user file is selected explicitly because it is outside the Skills discovery root.
pub(crate) fn scan(
    agent: &Agent,
    user_file: Option<&Path>,
    projects: &[Project],
) -> Result<Vec<Entry>, IndexError> {
    let mut result = Vec::new();
    if let Some(path) = user_file {
        if !path.is_absolute() || !path.ends_with(".claude.json") {
            return Err(IndexError::InvalidRoot);
        }
        result.extend(read(agent, path, LocalScope::User, Origin::User)?);
    }
    for project in projects {
        let root = Path::new(project.root());
        let path = root.join(".mcp.json");
        if path.try_exists()? && !path.canonicalize()?.starts_with(root) {
            return Err(IndexError::InvalidRoot);
        }
        result.extend(read(
            agent,
            &path,
            LocalScope::Project(project.clone()),
            Origin::Project,
        )?);
    }
    Ok(result)
}

fn read(
    agent: &Agent,
    path: &Path,
    scope: LocalScope,
    origin: Origin,
) -> Result<Vec<Entry>, IndexError> {
    if !path.try_exists()? {
        return Ok(Vec::new());
    }
    let config: Config =
        serde_json::from_str(fs::read_to_string(path)?.trim_start_matches('\u{feff}'))
            .map_err(|_| IndexError::InvalidConfig)?;
    if config.mcp_servers.keys().any(|name| {
        name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    }) {
        return Err(IndexError::InvalidConfig);
    }
    McpKey::entries(&config.mcp_servers)
        .map(|item| {
            let (key, value) = item?;
            let transport = match value.get("type").and_then(Value::as_str) {
                Some("stdio") => Transport::Stdio,
                Some("http") => Transport::Http,
                Some("sse") => Transport::Sse,
                None if value.get("type").is_none()
                    && value.get("command").is_some_and(Value::is_string) =>
                {
                    Transport::Stdio
                }
                _ => Transport::Unknown,
            };
            Entry::new(
                &agent.id,
                path,
                Evidence {
                    scope: scope.clone(),
                    origin,
                    proof: Proof::Configuration,
                    storage: Storage::Native,
                    state: Effective::Incomplete,
                },
                Definition::Mcp { key, transport },
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::{Client, Discovery, inventory};

    #[test]
    fn static_mcp_preserves_identity_and_discards_sensitive_fields() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let agent = Agent {
            client: Client::ClaudeCode,
            id: "mcp-fixture".into(),
            name: "Fixture".into(),
            root: root.to_str().unwrap().into(),
            discovery: Discovery::Manual,
            capabilities: vec![],
        };
        let file = root.join(".claude.json");
        let content = r#"{"mcpServers":{"first":{"command":"SENTINEL"},"events":{"type":"sse","url":"https://example.invalid/SENTINEL"}},"projects":{"nested":{"mcpServers":{"ignored":{"command":"SENTINEL"}}}}}"#;
        fs::write(&file, content).unwrap();
        let mtime = file.metadata().unwrap().modified().unwrap();
        let invoke = || scan(&agent, Some(&file), &[]);
        let entries = serde_json::to_value(invoke().unwrap()).unwrap();
        let rows = entries.as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| row["state"] == "Unknown"
            && row["version"].is_null()
            && row["owner_binding"].is_null()));
        assert!(
            rows.iter()
                .any(|row| row["definition"]["Mcp"]["key"] == "first"
                    && row["definition"]["Mcp"]["transport"] == "Stdio")
        );
        assert!(
            rows.iter()
                .any(|row| row["definition"]["Mcp"]["transport"] == "Sse")
        );
        assert!(!entries.to_string().contains("SENTINEL"));
        assert_eq!(fs::read_to_string(&file).unwrap(), content);
        assert_eq!(file.metadata().unwrap().modified().unwrap(), mtime);
        fs::write(&file, content.replace("SENTINEL", "CHANGED")).unwrap();
        assert_eq!(serde_json::to_value(invoke().unwrap()).unwrap(), entries);
    }

    #[test]
    fn project_configuration_requires_registered_inventory_root() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let agent = Agent {
            client: Client::ClaudeCode,
            id: "project-fixture".into(),
            name: "Fixture".into(),
            root: root.to_str().unwrap().into(),
            discovery: Discovery::Manual,
            capabilities: vec![],
        };
        let project = root.join("project");
        let path = project.join(".mcp.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::create_dir(project.join(".git")).unwrap();
        fs::write(&path, r#"{"mcpServers":{"local":{"command":"never-run"}}}"#).unwrap();
        let db = crate::storage::open(&root.join("fixture.db")).unwrap();
        let invoke = |projects: &[Project]| scan(&agent, None, projects);
        assert!(
            invoke(&inventory::projects(&db).unwrap())
                .unwrap()
                .is_empty()
        );
        inventory::register_project(&db, &project).unwrap();
        let rows =
            serde_json::to_value(invoke(&inventory::projects(&db).unwrap()).unwrap()).unwrap();
        assert_eq!(rows.as_array().unwrap().len(), 1);
        assert_eq!(
            rows[0]["scope"]["Project"]["root"],
            project.to_str().unwrap()
        );
        assert_eq!(rows[0]["origin"], "Project");
        assert_eq!(rows[0]["state"], "Unknown");
    }
}
