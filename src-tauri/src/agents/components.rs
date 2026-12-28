use super::{Agent, Client, IndexError, children, claude, codex, harness};
use crate::resources::inventory::{
    Definition, Effective, Entry, Evidence, LocalScope, McpKey, Origin, Proof, Storage, Transport,
};
use serde_json::Value;
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Declarations {
    skills: Option<Value>,
    mcp_servers: Option<Value>,
}

fn declared(root: &Path, relative: &str) -> Result<PathBuf, IndexError> {
    let path = Path::new(relative);
    if relative.contains(':')
        || !path.components().any(|p| matches!(p, Component::Normal(_)))
        || path
            .components()
            .any(|p| !matches!(p, Component::CurDir | Component::Normal(_)))
    {
        return Err(IndexError::InvalidConfig);
    }
    let target = root.join(path);
    if target.try_exists()? && !target.canonicalize()?.starts_with(root) {
        return Err(IndexError::InvalidRoot);
    }
    Ok(target)
}

fn paths(value: Option<&Value>) -> Result<Vec<&str>, IndexError> {
    match value {
        None => Ok(vec![]),
        Some(Value::String(path)) => Ok(vec![path]),
        Some(Value::Array(values)) => values
            .iter()
            .map(|v| v.as_str().ok_or(IndexError::InvalidConfig))
            .collect(),
        _ => Err(IndexError::InvalidConfig),
    }
}

fn evidence() -> Evidence {
    Evidence {
        scope: LocalScope::User,
        origin: Origin::Plugin,
        proof: Proof::Manifest,
        storage: Storage::Cache,
        state: Effective::Incomplete,
    }
}

// Only installed manifests enter here. An adjacent file alone is not a declaration.
pub(super) fn scan(
    agent: &Agent,
    owner: &Entry,
    manifest: &Path,
) -> Result<Vec<Entry>, IndexError> {
    let bytes = fs::read(manifest)?;
    let parent = manifest.parent().ok_or(IndexError::InvalidRoot)?;
    if agent.client == Client::DeepSeekHarness {
        if !manifest.canonicalize()?.starts_with(parent) {
            return Err(IndexError::InvalidRoot);
        }
        let doc: Value = serde_json::from_slice(&bytes).map_err(|_| IndexError::InvalidConfig)?;
        let relative = doc
            .pointer("/dsh/bundle/patch")
            .and_then(Value::as_str)
            .ok_or(IndexError::InvalidConfig)?;
        let patch = declared(parent, relative)?;
        if !patch.try_exists()? {
            return Ok(vec![]);
        }
        return harness::mcp::read_patch(agent, &patch, Some(owner));
    }
    let doc: Declarations =
        serde_json::from_slice(&bytes).map_err(|_| IndexError::InvalidConfig)?;
    let root = package_root(agent, manifest)?;
    let mut rows = Vec::new();
    for relative in paths(doc.skills.as_ref())? {
        let dir = declared(root, relative)?;
        if !dir.try_exists()? {
            continue;
        }
        let dirs = if dir.join("SKILL.md").try_exists()? {
            vec![dir]
        } else {
            children(root, &dir)?
        };
        for folder in dirs {
            let file = declared(&folder, "SKILL.md")?;
            if !file.try_exists()? {
                continue;
            }
            let bytes = fs::read(&file)?;
            let name = match agent.client {
                Client::Codex => codex::component_name(&bytes),
                Client::ClaudeCode => claude::parse(
                    &bytes,
                    folder
                        .file_name()
                        .and_then(|n| n.to_str())
                        .ok_or(IndexError::InvalidRoot)?,
                )
                .map(|v| v.0),
                Client::DeepSeekHarness => unreachable!(),
            }
            .ok_or(IndexError::InvalidConfig)?;
            rows.push(
                Entry::new(&agent.id, &file, evidence(), Definition::Skill { name })?
                    .owned_by(owner)?,
            );
        }
    }
    // Only explicit local file declarations; inline configurations are not files.
    for relative in paths(doc.mcp_servers.as_ref().filter(|v| !v.is_object()))? {
        let file = declared(root, relative)?;
        if !file.try_exists()? {
            continue;
        }
        let config: Value =
            serde_json::from_slice(&fs::read(&file)?).map_err(|_| IndexError::InvalidConfig)?;
        let servers = config
            .get("mcpServers")
            .and_then(Value::as_object)
            .ok_or(IndexError::InvalidConfig)?;
        if agent.client == Client::ClaudeCode
            && servers.keys().any(|name| {
                name.is_empty()
                    || !name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
            })
        {
            return Err(IndexError::InvalidConfig);
        }
        for item in McpKey::entries(servers) {
            let (key, server) = item?;
            let transport = match (
                server.get("type").and_then(Value::as_str),
                server.get("command"),
                server.get("url"),
            ) {
                (None | Some("stdio"), Some(Value::String(_)), None) => Transport::Stdio,
                (Some("http"), None, Some(Value::String(_))) => Transport::Http,
                (Some("sse"), None, Some(Value::String(_))) => Transport::Sse,
                _ => Transport::Unknown,
            };
            rows.push(
                Entry::new(
                    &agent.id,
                    &file,
                    evidence(),
                    Definition::Mcp { key, transport },
                )?
                .owned_by(owner)?,
            );
        }
    }
    Ok(rows)
}

pub(crate) fn package_root<'a>(agent: &Agent, manifest: &'a Path) -> Result<&'a Path, IndexError> {
    let parent = manifest.parent().ok_or(IndexError::InvalidRoot)?;
    // Use the validated package boundary, including portable versions whose
    // directory happens to be named ".codex-plugin".
    let root = if agent.client == Client::DeepSeekHarness {
        parent
    } else if agent.client == Client::ClaudeCode {
        parent.parent().ok_or(IndexError::InvalidRoot)?
    } else {
        let cache = Path::new(&agent.root)
            .join("plugins/cache")
            .canonicalize()?;
        match parent
            .strip_prefix(&cache)
            .map_err(|_| IndexError::InvalidRoot)?
            .components()
            .count()
        {
            3 => parent,
            4 if parent.ends_with(".codex-plugin") => {
                parent.parent().ok_or(IndexError::InvalidRoot)?
            }
            _ => return Err(IndexError::InvalidRoot),
        }
    };
    Ok(root)
}
