use super::*;
use serde_json::{Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

// Neither serializable nor Debug. Values and file digests never cross the
// comparison boundary, including through versions or error details.
pub(in crate::resources) enum Private {
    Package(BTreeMap<String, [u8; 32]>),
    Server(Map<String, Value>),
}

fn package(root: &Path) -> Result<Private, IndexError> {
    let mut files = BTreeMap::new();
    let mut pending = vec![root.to_owned()];
    while let Some(path) = pending.pop() {
        let meta = fs::symlink_metadata(&path)?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err(IndexError::InvalidRoot);
            }
        }
        if meta.is_symlink() || !path.canonicalize()?.starts_with(root) {
            return Err(IndexError::InvalidRoot);
        }
        if meta.is_dir() {
            for child in fs::read_dir(&path)? {
                pending.push(child?.path());
            }
        } else if meta.is_file() {
            let relative = path_text(
                path.strip_prefix(root)
                    .map_err(|_| IndexError::InvalidRoot)?,
            )?;
            let mut hash = Sha256::new();
            use std::io::Read;
            let mut file = fs::File::open(&path)?;
            let mut buffer = [0u8; 16384];
            loop {
                let n = file.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
                hash.update(&buffer[..n]);
            }
            files.insert(relative, hash.finalize().into());
        } else {
            return Err(IndexError::InvalidConfig);
        }
    }
    Ok(Private::Package(files))
}

pub(super) fn read(entry: &Entry, agent: &Agent) -> Result<Private, IndexError> {
    if let Some(manifest) = entry.plugin_manifest() {
        return package(agents::package_root(agent, manifest)?);
    }
    let Definition::Mcp { key, .. } = &entry.definition else {
        return Err(IndexError::InvalidConfig);
    };
    let file = read_skill_file(Path::new(&entry.target))?;
    let locator = serde_json::to_vec(&(ResourceKind::Mcp, file.id, &key.0))?;
    if format!("definition:{}", digest(&locator)) != entry.resource_id {
        return Err(IndexError::NotFound);
    }
    let invalid = |_| IndexError::InvalidConfig;
    let config = if entry.owner_binding.is_none() && agent.client == Client::Codex {
        let text = std::str::from_utf8(&file.bytes).map_err(|_| IndexError::InvalidConfig)?;
        let doc: toml::Table = toml::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|_| IndexError::InvalidConfig)?;
        let server = doc
            .get("mcp_servers")
            .and_then(|map| map.get(&key.0))
            .ok_or(IndexError::NotFound)?;
        serde_json::to_value(server).map_err(invalid)?
    } else if agent.client == Client::DeepSeekHarness {
        let rows: Vec<Value> =
            yaml_serde::from_slice(&file.bytes).map_err(|_| IndexError::InvalidConfig)?;
        let (row, name) = key.0.rsplit_once('/').ok_or(IndexError::InvalidConfig)?;
        rows.into_iter()
            .find(|r| {
                r["name"] == "@deepseek-ai/dsh-mcp-client"
                    && r["id"] == row
                    && r["config"]["serverName"] == name
            })
            .ok_or(IndexError::NotFound)?["config"]
            .take()
    } else {
        let mut doc: Value = serde_json::from_slice(&file.bytes).map_err(invalid)?;
        doc.get_mut("mcpServers")
            .and_then(|map| map.get_mut(&key.0))
            .ok_or(IndexError::NotFound)?
            .take()
    };
    match config {
        Value::Object(map) => Ok(Private::Server(map)),
        _ => Err(IndexError::InvalidConfig),
    }
}

impl Private {
    pub(in crate::resources) fn mark_changes(
        &self,
        other: &Self,
        left: &mut String,
        right: &mut String,
    ) -> Result<(), IndexError> {
        let mut mark = |label: &str, l: bool, r: bool| {
            left.push_str(&format!(
                "\n{label}: {}",
                if l { "[REDACTED:left]" } else { "[absent]" }
            ));
            right.push_str(&format!(
                "\n{label}: {}",
                if r { "[REDACTED:right]" } else { "[absent]" }
            ));
        };
        match (self, other) {
            (Self::Package(a), Self::Package(b)) => {
                for path in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
                    if a.get(path) != b.get(path) {
                        mark(
                            &serde_json::to_string(path)?,
                            a.contains_key(path),
                            b.contains_key(path),
                        );
                    }
                }
            }
            (Self::Server(a), Self::Server(b)) => {
                let mut fields = BTreeSet::new();
                for key in a.keys().chain(b.keys()) {
                    if a.get(key) == b.get(key) {
                        continue;
                    }
                    let field = match key.as_str() {
                        "command" => "command",
                        "url" => "url",
                        "args" => "args",
                        "env" => "env",
                        "env_vars" => "env_vars",
                        "headers" => "headers",
                        "http_headers" => "http_headers",
                        "env_http_headers" => "env_http_headers",
                        "authorization" => "authorization",
                        "token" => "token",
                        "bearer_token_env_var" => "bearer_token_env_var",
                        "type" => "type",
                        "transport" => "transport",
                        "cwd" => "cwd",
                        "enabled" => "enabled",
                        _ => "other",
                    };
                    fields.insert((field, a.contains_key(key), b.contains_key(key)));
                }
                for (label, l, r) in fields {
                    mark(label, l, r);
                }
            }
            _ => return Err(IndexError::InvalidConfig),
        }
        Ok(())
    }
}
