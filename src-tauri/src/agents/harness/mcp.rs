use crate::resources::{
    Agent, IndexError,
    inventory::{
        Definition, Effective, Entry, Evidence, LocalScope, McpKey, Origin, Proof, Storage,
        Transport,
    },
};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::{fs, path::Path};

#[derive(Deserialize)]
struct Row {
    id: Option<String>,
    name: Option<String>,
    config: Option<yaml_serde::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Server {
    server_name: String,
    transport: String,
}

/// A home or explicitly selected profile patch. The flat row form is read as data;
/// no Cordis composition, imports, tags, or configuration expressions are evaluated.
pub(crate) fn scan(agent: &Agent, patch: &Path) -> Result<Vec<Entry>, IndexError> {
    let root = Path::new(&agent.root);
    let relative = patch
        .strip_prefix(root)
        .map_err(|_| IndexError::InvalidRoot)?;
    let parts: Vec<_> = relative.components().collect();
    if !(relative == Path::new("cordis.patch.yml")
        || matches!(&parts[..], [std::path::Component::Normal(profiles), std::path::Component::Normal(_), std::path::Component::Normal(name)] if *profiles == "profiles" && *name == "cordis.patch.yml"))
    {
        return Err(IndexError::InvalidRoot);
    }
    if !patch.try_exists()? {
        return Ok(Vec::new());
    }
    if !patch.canonicalize()?.starts_with(root) {
        return Err(IndexError::InvalidRoot);
    }
    read_patch(agent, patch, None)
}

pub(in crate::agents) fn read_patch(
    agent: &Agent,
    patch: &Path,
    owner: Option<&Entry>,
) -> Result<Vec<Entry>, IndexError> {
    let rows: Vec<Row> =
        yaml_serde::from_slice(&fs::read(patch)?).map_err(|_| IndexError::InvalidConfig)?;
    let mut server_map = Map::new();
    for row in rows
        .into_iter()
        .filter(|row| row.name.as_deref() == Some("@deepseek-ai/dsh-mcp-client"))
    {
        let id = row
            .id
            .filter(|id| !id.trim().is_empty())
            .ok_or(IndexError::InvalidConfig)?;
        let config = row.config.ok_or(IndexError::InvalidConfig)?;
        let server: Server =
            yaml_serde::from_value(config).map_err(|_| IndexError::InvalidConfig)?;
        if !(1..=32).contains(&server.server_name.len())
            || !server
                .server_name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        {
            return Err(IndexError::InvalidConfig);
        }
        let location = format!("{id}/{}", server.server_name);
        if server_map
            .insert(location, serde_json::json!({"transport":server.transport}))
            .is_some()
        {
            return Err(IndexError::InvalidConfig);
        }
    }
    McpKey::entries(&server_map)
        .map(|item| {
            let (key, server) = item?;
            let transport = match server.get("transport").and_then(Value::as_str) {
                Some("stdio") => Transport::Stdio,
                Some("streamable-http") => Transport::Http,
                _ => Transport::Unknown,
            };
            let entry = Entry::new(
                &agent.id,
                patch,
                Evidence {
                    scope: LocalScope::User,
                    origin: if owner.is_some() {
                        Origin::Plugin
                    } else {
                        Origin::User
                    },
                    proof: if owner.is_some() {
                        Proof::Manifest
                    } else {
                        Proof::Configuration
                    },
                    storage: Storage::Native,
                    state: Effective::Incomplete,
                },
                Definition::Mcp { key, transport },
            )?;
            match owner {
                Some(plugin) => entry.owned_by(plugin),
                None => Ok(entry),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::{Client, Discovery};

    #[test]
    fn static_mcp_preserves_identity_and_discards_sensitive_fields() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let agent = Agent {
            client: Client::DeepSeekHarness,
            id: "mcp-fixture".into(),
            name: "Fixture".into(),
            root: root.to_str().unwrap().into(),
            discovery: Discovery::Manual,
            capabilities: vec![],
        };
        let file = root.join("cordis.patch.yml");
        let content = "- id: first-row\n  name: '@deepseek-ai/dsh-mcp-client'\n  config:\n    serverName: first\n    transport: stdio\n    command: SENTINEL\n    env:\n      SECRET: !!js process.env.SENTINEL\n- id: second-row\n  name: '@deepseek-ai/dsh-mcp-client'\n  config:\n    serverName: second\n    transport: streamable-http\n    url: https://example.invalid/SENTINEL\n- id: unrelated\n  name: fixture-other\n  config: !!js SENTINEL\n";
        fs::write(&file, content).unwrap();
        let mtime = file.metadata().unwrap().modified().unwrap();
        let invoke = || scan(&agent, &file);
        let entries = serde_json::to_value(invoke().unwrap()).unwrap();
        let rows = entries.as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| row["state"] == "Unknown"
            && row["version"].is_null()
            && row["owner_binding"].is_null()));
        assert!(
            rows.iter()
                .any(|row| row["definition"]["Mcp"]["key"] == "first-row/first"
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
}
