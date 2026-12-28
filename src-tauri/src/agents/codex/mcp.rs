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
struct Config {
    #[serde(default)]
    mcp_servers: Map<String, Value>,
}

/// Project inputs come from inventory::projects(); only their exact registered roots are read.
pub(crate) fn scan(agent: &Agent, projects: &[Project]) -> Result<Vec<Entry>, IndexError> {
    let mut result = read(
        agent,
        Path::new(&agent.root),
        "config.toml",
        LocalScope::User,
        Origin::User,
    )?;
    for project in projects {
        result.extend(read(
            agent,
            Path::new(project.root()),
            ".codex/config.toml",
            LocalScope::Project(project.clone()),
            Origin::Project,
        )?);
    }
    Ok(result)
}

fn read(
    agent: &Agent,
    root: &Path,
    relative: &str,
    scope: LocalScope,
    origin: Origin,
) -> Result<Vec<Entry>, IndexError> {
    let path = root.join(relative);
    if !path.try_exists()? {
        return Ok(Vec::new());
    }
    if !path.canonicalize()?.starts_with(root) {
        return Err(IndexError::InvalidRoot);
    }
    let text = fs::read_to_string(&path)?;
    let config: Config = toml::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|_| IndexError::InvalidConfig)?;
    McpKey::entries(&config.mcp_servers)
        .map(|item| {
            let (key, value) = item?;
            let transport = match (value.get("command"), value.get("url")) {
                (Some(Value::String(_)), None) => Transport::Stdio,
                (None, Some(Value::String(_))) => Transport::Http,
                _ => Transport::Unknown,
            };
            Entry::new(
                &agent.id,
                &path,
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
            client: Client::Codex,
            id: "mcp-fixture".into(),
            name: "Fixture".into(),
            root: root.to_str().unwrap().into(),
            discovery: Discovery::Manual,
            capabilities: vec![],
        };
        let file = root.join("config.toml");
        let content = "[mcp_servers.'地图 server']\ncommand='SENTINEL'\nenabled=false\n[mcp_servers.http]\nurl='https://example.invalid/SENTINEL'\n";
        fs::write(&file, content).unwrap();
        let mtime = file.metadata().unwrap().modified().unwrap();
        let invoke = || scan(&agent, &[]);
        let entries = serde_json::to_value(invoke().unwrap()).unwrap();
        let rows = entries.as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| row["state"] == "Unknown"
            && row["version"].is_null()
            && row["owner_binding"].is_null()));
        assert!(
            rows.iter()
                .any(|row| row["definition"]["Mcp"]["key"] == "地图 server"
                    && row["definition"]["Mcp"]["transport"] == "Stdio")
        );
        assert!(
            rows.iter()
                .any(|row| row["definition"]["Mcp"]["transport"] == "Http")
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
            client: Client::Codex,
            id: "project-fixture".into(),
            name: "Fixture".into(),
            root: root.to_str().unwrap().into(),
            discovery: Discovery::Manual,
            capabilities: vec![],
        };
        let project = root.join("project");
        let path = project.join(".codex/config.toml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::create_dir(project.join(".git")).unwrap();
        fs::write(&path, "[mcp_servers.local]\ncommand='never-run'\n").unwrap();
        let db = crate::storage::open(&root.join("fixture.db")).unwrap();
        let invoke = |projects: &[Project]| scan(&agent, projects);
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
