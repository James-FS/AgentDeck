use crate::resources::{
    Agent, IndexError,
    inventory::{Definition, Effective, Entry, Evidence, LocalScope, Origin, Proof, Storage},
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(Deserialize)]
struct InstallIndex {
    version: u32,
    plugins: BTreeMap<String, Vec<Install>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Install {
    scope: String,
    install_path: PathBuf,
    version: Option<String>,
}

#[derive(Deserialize)]
struct Manifest {
    name: String,
}

#[derive(Deserialize)]
struct Marketplace {
    plugins: Vec<CatalogPlugin>,
}

#[derive(Deserialize)]
struct CatalogPlugin {
    name: String,
    source: CatalogSource,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CatalogSource {
    Relative(String),
    Other(serde::de::IgnoredAny),
}

pub(crate) struct Receipt {
    pub id: String,
    pub manifest: PathBuf,
    pub version: Option<String>,
}

/// Returns the user installations with a manifest that can anchor inventory and native actions.
pub(crate) fn user_manifest_receipts(agent: &Agent) -> Result<Vec<Receipt>, IndexError> {
    let root = Path::new(&agent.root).canonicalize()?;
    let index = root.join("plugins/installed_plugins.json");
    if !index.try_exists()? {
        return Ok(Vec::new());
    }
    crate::backup::check(&index)?;
    let index: InstallIndex =
        serde_json::from_slice(&fs::read(index)?).map_err(|_| IndexError::InvalidConfig)?;
    if index.version != 2 {
        return Err(IndexError::InvalidConfig);
    }
    let mut receipts = Vec::new();
    for (id, installs) in index.plugins {
        for install in installs.into_iter().filter(|record| record.scope == "user") {
            if !install.install_path.is_absolute() {
                return Err(IndexError::InvalidRoot);
            }
            crate::backup::check(&install.install_path)?;
            let package = install.install_path.canonicalize()?;
            if !package.starts_with(root.join("plugins/cache")) {
                return Err(IndexError::InvalidRoot);
            }
            let manifest = package.join(".claude-plugin/plugin.json");
            match manifest.symlink_metadata() {
                Ok(_) => (),
                // Claude Code allows installations without a manifest.
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error.into()),
            }
            if !manifest.canonicalize()?.starts_with(&package) {
                return Err(IndexError::InvalidRoot);
            }
            receipts.push(Receipt {
                id: id.clone(),
                manifest,
                version: install.version,
            });
        }
    }
    Ok(receipts)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct KnownMarket {
    source: serde_json::Value,
    install_location: PathBuf,
}

pub(crate) struct LocalMarket {
    pub name: String,
    pub index: PathBuf,
}

pub(crate) fn local_markets(agent: &Agent) -> Result<Vec<LocalMarket>, IndexError> {
    let root = Path::new(&agent.root);
    let known = root.join("plugins/known_marketplaces.json");
    if !known.try_exists()? {
        return Ok(vec![]);
    }
    crate::backup::check(&known)?;
    let markets: BTreeMap<String, KnownMarket> = serde_json::from_slice(&fs::read(known)?)?;
    let mut result = vec![];
    for (name, record) in markets {
        if record.source["source"] != "directory" {
            continue;
        }
        let Some(directory) = record.source["path"].as_str().map(Path::new) else {
            return Err(IndexError::InvalidConfig);
        };
        // Follow only explicitly registered local directories that belong to this instance.
        if !directory.is_absolute() {
            return Err(IndexError::InvalidRoot);
        }
        crate::backup::check(directory)?;
        let directory = directory.canonicalize()?;
        if !directory.starts_with(root) || directory != record.install_location.canonicalize()? {
            continue;
        }
        let index = directory.join(".claude-plugin/marketplace.json");
        crate::backup::check(&index)?;
        if !index.canonicalize()?.starts_with(root) {
            return Err(IndexError::InvalidRoot);
        }
        result.push(LocalMarket { name, index });
    }
    Ok(result)
}

pub(crate) fn installed_plugins(agent: &Agent) -> Result<Vec<Entry>, IndexError> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for receipt in user_manifest_receipts(agent)? {
        let manifest = receipt.manifest;
        if !seen.insert(manifest.clone()) {
            continue;
        }
        let details: Manifest =
            serde_json::from_slice(&fs::read(&manifest)?).map_err(|_| IndexError::InvalidConfig)?;
        if details.name.trim().is_empty() {
            return Err(IndexError::InvalidConfig);
        }
        entries.push(Entry::new(
            &agent.id,
            &manifest,
            Evidence {
                scope: LocalScope::User,
                origin: Origin::User,
                proof: Proof::InstallRecord,
                storage: Storage::Cache,
                state: Effective::Incomplete,
            },
            Definition::Plugin { name: details.name },
        )?);
    }
    Ok(entries)
}

/// Parses a marketplace already selected as local, without following its entries.
pub(crate) fn catalog(agent: &Agent, index: &Path) -> Result<Vec<Entry>, IndexError> {
    if !index.is_absolute() || !index.ends_with(".claude-plugin/marketplace.json") {
        return Err(IndexError::InvalidRoot);
    }
    let market: Marketplace =
        serde_json::from_slice(&fs::read(index)?).map_err(|_| IndexError::InvalidConfig)?;
    let mut keys = HashSet::new();
    let mut entries = Vec::new();
    for plugin in market.plugins {
        let CatalogSource::Relative(source) = plugin.source else {
            continue;
        };
        let Some(relative) = source.strip_prefix("./") else {
            continue;
        };
        if relative.is_empty()
            || Path::new(relative)
                .components()
                .any(|part| !matches!(part, Component::CurDir | Component::Normal(_)))
        {
            return Err(IndexError::InvalidConfig);
        }
        if !keys.insert(plugin.name.clone()) {
            return Err(IndexError::InvalidConfig);
        }
        entries.push(Entry::new(
            &agent.id,
            index,
            Evidence {
                scope: LocalScope::User,
                origin: Origin::User,
                proof: Proof::Marketplace,
                storage: Storage::Native,
                state: Effective::Incomplete,
            },
            Definition::Catalog {
                key: plugin.name.clone(),
                name: plugin.name,
            },
        )?);
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::{Client, Discovery};
    use serde_json::json;

    #[test]
    fn cache_requires_user_install_record_and_catalog_stays_separate() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let agent = Agent {
            client: Client::ClaudeCode,
            id: "claude-fixture".into(),
            name: "Claude".into(),
            root: root.to_str().unwrap().into(),
            discovery: Discovery::Manual,
            capabilities: vec![],
        };
        let cached = root.join("plugins/cache/local/published/1");
        let manifest = cached.join(".claude-plugin/plugin.json");
        fs::create_dir_all(manifest.parent().unwrap()).unwrap();
        fs::write(
            &manifest,
            r#"{"name":"manifest-name","hooks":{"token":"SENTINEL"}}"#,
        )
        .unwrap();
        assert!(installed_plugins(&agent).unwrap().is_empty());
        let index = root.join("plugins/installed_plugins.json");
        let records = json!({"version":2,"plugins":{
            "published@local":[{"scope":"user","installPath":cached}],
            "project@local":[{"scope":"project","installPath":"do-not-open"}]
        }});
        fs::write(&index, records.to_string()).unwrap();
        let before = fs::metadata(&index).unwrap().modified().unwrap();
        let installed = installed_plugins(&agent).unwrap();
        assert_eq!(installed.len(), 1);
        let plugin = serde_json::to_value(&installed[0]).unwrap();
        assert_eq!(plugin["kind"], "Plugin");
        assert_eq!(plugin["proof"], "InstallRecord");
        assert_eq!(plugin["state"], "Unknown");
        assert!(!plugin.to_string().contains("SENTINEL"));
        let market = root.join("market/.claude-plugin/marketplace.json");
        fs::create_dir_all(market.parent().unwrap()).unwrap();
        fs::write(&market, r#"{"plugins":[{"name":"published","source":"./plugins/published"},{"name":"remote","source":{"source":"github"}}]}"#).unwrap();
        let catalog = serde_json::to_value(catalog(&agent, &market).unwrap()).unwrap();
        assert_eq!(catalog.as_array().unwrap().len(), 1);
        assert_eq!(catalog[0]["kind"], "Catalog");
        assert_ne!(catalog[0]["resource_id"], plugin["resource_id"]);
        assert_eq!(fs::read_to_string(&index).unwrap(), records.to_string());
        assert_eq!(fs::metadata(&index).unwrap().modified().unwrap(), before);
    }
}
