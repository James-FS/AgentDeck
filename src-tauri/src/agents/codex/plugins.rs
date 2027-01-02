use crate::agents::plugin_settings::{UserPluginSettings, marketplace_id};
use crate::resources::{
    Agent, IndexError,
    inventory::{
        Definition, Effective, Entry, Evidence, LocalScope, Origin, PluginConfiguration,
        PluginSetting, Proof, Storage,
    },
};
use serde::Deserialize;
use std::{
    fs,
    path::{Component, Path},
};

const PORTABLE_SCHEMA: &str = "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json";

#[derive(Deserialize)]
struct Manifest {
    #[serde(rename = "$schema")]
    schema: Option<String>,
    name: String,
    #[serde(default, deserialize_with = "manifest_version")]
    version: Option<String>,
}

fn manifest_version<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<Option<String>, D::Error> {
    String::deserialize(input).map(Some)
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
    Local {
        path: String,
        source: Option<String>,
    },
    Other(serde::de::IgnoredAny),
}

/// Read the user layer only; project/managed/profile overrides are not resolved here.
pub(crate) fn user_settings(agent: &Agent) -> UserPluginSettings {
    #[derive(Deserialize)]
    struct Config {
        plugins: Option<toml::Value>,
    }
    UserPluginSettings::read(&Path::new(&agent.root).join("config.toml"), |text| {
        let config: Config = toml::from_str(text).ok()?;
        let Some(plugins) = config.plugins else {
            return Some(Default::default());
        };
        Some(
            plugins
                .as_table()?
                .iter()
                .map(|(id, entry)| {
                    let setting = match entry.as_table() {
                        Some(table) => match table.get("enabled") {
                            Some(toml::Value::Boolean(true)) => PluginSetting::Enabled,
                            Some(toml::Value::Boolean(false)) => PluginSetting::Disabled,
                            None => PluginSetting::Unspecified,
                            _ => PluginSetting::Unavailable,
                        },
                        None => PluginSetting::Unavailable,
                    };
                    (id.clone(), setting)
                })
                .collect(),
        )
    })
}

/// An explicitly selected package in the native installation cache.
pub(crate) fn installed_plugin(
    agent: &Agent,
    package: &Path,
    settings: Option<&UserPluginSettings>,
) -> Result<Entry, IndexError> {
    let root = Path::new(&agent.root).canonicalize()?;
    let cache = root.join("plugins/cache").canonicalize()?;
    let package = package.canonicalize()?;
    let relative = package
        .strip_prefix(&cache)
        .map_err(|_| IndexError::InvalidRoot)?;
    let [market, name, version] = relative
        .components()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| IndexError::InvalidRoot)?;
    if !cache.starts_with(&root) || !matches!(market, Component::Normal(_)) {
        return Err(IndexError::InvalidRoot);
    }
    let portable = package.join("plugin.json");
    let is_portable = portable.try_exists()?;
    let manifest = if is_portable {
        portable
    } else {
        package.join(".codex-plugin/plugin.json")
    };
    if !manifest.canonicalize()?.starts_with(&package) {
        return Err(IndexError::InvalidRoot);
    }
    let Manifest {
        schema,
        name: declared,
        version: declared_version,
    } = serde_json::from_slice(&fs::read(&manifest)?).map_err(|_| IndexError::InvalidConfig)?;
    let supported_format = if is_portable {
        schema.as_deref() == Some(PORTABLE_SCHEMA)
    } else {
        declared_version.is_some()
    };
    if !supported_format
        || name.as_os_str() != declared.as_str()
        || declared_version.as_ref().is_some_and(|v| {
            v.trim().is_empty()
                || version.as_os_str() != "local" && version.as_os_str() != v.as_str()
        })
    {
        return Err(IndexError::InvalidConfig);
    }
    let entry = Entry::new(
        &agent.id,
        &manifest,
        Evidence {
            scope: LocalScope::User,
            origin: Origin::User,
            proof: Proof::Manifest,
            storage: Storage::Cache,
            state: Effective::Incomplete,
        },
        Definition::Plugin {
            name: declared.clone(),
        },
    )?;
    let Some(settings) = settings else {
        return Ok(entry);
    };
    let market = market.as_os_str().to_str().ok_or(IndexError::InvalidRoot)?;
    let id = format!("{declared}@{market}");
    let unambiguous = marketplace_id(&id) == Some((declared.as_str(), market));
    Ok(entry.with_plugin_configuration(PluginConfiguration {
        setting: if unambiguous {
            settings.setting(&id)
        } else {
            PluginSetting::Unavailable
        },
        market: unambiguous.then(|| market.to_owned()),
        cache_version: version.as_os_str().to_str().map(str::to_owned),
        profile: None,
    }))
}

/// Parses the selected personal index. Package paths are classified, never opened.
pub(crate) fn catalog(agent: &Agent, index: &Path) -> Result<Vec<Entry>, IndexError> {
    if !index.is_absolute() || !index.ends_with(".agents/plugins/marketplace.json") {
        return Err(IndexError::InvalidRoot);
    }
    let market: Marketplace =
        serde_json::from_slice(&fs::read(index)?).map_err(|_| IndexError::InvalidConfig)?;
    let mut keys = std::collections::HashSet::new();
    let mut entries = Vec::new();
    for plugin in market.plugins {
        let CatalogSource::Local {
            ref path,
            ref source,
        } = plugin.source
        else {
            continue;
        };
        if source.as_deref().is_some_and(|kind| kind != "local") {
            continue;
        }
        let path = Path::new(path);
        if path.as_os_str().is_empty()
            || path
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

    #[test]
    fn distinguishes_local_catalog_from_installed_manifest() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let agent = Agent {
            client: Client::Codex,
            id: "codex-fixture".into(),
            name: "Codex".into(),
            root: root.to_str().unwrap().into(),
            discovery: Discovery::Manual,
            capabilities: vec![],
        };
        let index = root.join(".agents/plugins/marketplace.json");
        let package = root.join("plugins/cache/local/sample/1");
        fs::create_dir_all(index.parent().unwrap()).unwrap();
        fs::create_dir_all(package.join(".codex-plugin")).unwrap();
        fs::write(&index, r#"{"plugins":[{"name":"sample","source":{"path":"./packages/sample"}},{"name":"remote","source":{"url":"https://example.invalid"}}]}"#).unwrap();
        let native = package.join("plugin.json");
        let compatible = package.join(".codex-plugin/plugin.json");
        fs::write(
            &compatible,
            r#"{"name":"sample","version":"1","mcpServers":{"secret":"SENTINEL"}}"#,
        )
        .unwrap();
        let before = fs::read(&index).unwrap();
        let mtime = fs::metadata(&index).unwrap().modified().unwrap();
        let rows = catalog(&agent, &index).unwrap();
        assert_eq!(rows.len(), 1);
        let row = serde_json::to_value(&rows[0]).unwrap();
        assert_eq!(row["kind"], "Catalog");
        assert_eq!(row["state"], "Unknown");
        let plugin =
            serde_json::to_value(installed_plugin(&agent, &package, None).unwrap()).unwrap();
        assert_eq!(plugin["kind"], "Plugin");
        assert_eq!(plugin["proof"], "Manifest");
        assert_eq!(plugin["storage"], "Cache");
        assert_eq!(plugin["owner_binding"], serde_json::Value::Null);
        assert!(!plugin.to_string().contains("SENTINEL"));
        assert_ne!(row["resource_id"], plugin["resource_id"]);
        fs::write(&native, r#"{"$schema":"https://agent-plugins.org/schemas/1.0.0/plugin.schema.json","name":"sample","version":"1"}"#).unwrap();
        let portable =
            serde_json::to_value(installed_plugin(&agent, &package, None).unwrap()).unwrap();
        assert_ne!(portable["resource_id"], plugin["resource_id"]);
        assert_eq!(fs::read(&index).unwrap(), before);
        assert_eq!(fs::metadata(&index).unwrap().modified().unwrap(), mtime);
        fs::write(
            &index,
            r#"{"plugins":[{"name":"bad","source":{"path":"../outside"}}]}"#,
        )
        .unwrap();
        assert!(matches!(
            catalog(&agent, &index),
            Err(IndexError::InvalidConfig)
        ));
    }

    #[test]
    fn validates_portable_schema_and_compatibility_version_before_creating_plugin() {
        use serde_json::json;

        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let agent = Agent {
            client: Client::Codex,
            id: "manifest-fixture".into(),
            name: "Codex".into(),
            root: root.to_str().unwrap().into(),
            discovery: Discovery::Manual,
            capabilities: vec![],
        };
        let package = root.join("plugins/cache/local/sample/1.0.0");
        let compatible = package.join(".codex-plugin/plugin.json");
        fs::create_dir_all(compatible.parent().unwrap()).unwrap();

        for invalid in [
            json!({"name":"sample"}),
            json!({"name":"sample","version":null}),
            json!({"name":"sample","version":1}),
            json!({"name":"sample","version":""}),
            json!({"name":"sample","version":" "}),
            json!({"name":"sample","version":"2.0.0"}),
        ] {
            fs::write(&compatible, invalid.to_string()).unwrap();
            assert!(
                matches!(
                    installed_plugin(&agent, &package, None),
                    Err(IndexError::InvalidConfig)
                ),
                "{invalid}"
            );
        }
        fs::write(&compatible, r#"{"name":"sample","version":"1.0.0"}"#).unwrap();
        let entry =
            serde_json::to_value(installed_plugin(&agent, &package, None).unwrap()).unwrap();
        assert_eq!(entry["kind"], "Plugin");
        assert_eq!(entry["proof"], "Manifest");

        let portable = package.join("plugin.json");
        for invalid in [
            json!({"name":"sample","version":"1.0.0"}),
            json!({"name":"sample","$schema":null}),
            json!({"name":"sample","$schema":1}),
            json!({"name":"sample","$schema":"https://example.invalid/plugin.schema.json"}),
            json!({"name":"sample","$schema":"https://agent-plugins.org/schemas/2.0.0/plugin.schema.json"}),
            json!({"name":"sample","$schema":PORTABLE_SCHEMA,"version":null}),
            json!({"name":"sample","$schema":PORTABLE_SCHEMA,"version":false}),
            json!({"name":"sample","$schema":PORTABLE_SCHEMA,"version":"2.0.0"}),
        ] {
            // The valid compatibility manifest must not mask a malformed portable manifest.
            fs::write(&portable, invalid.to_string()).unwrap();
            assert!(
                matches!(
                    installed_plugin(&agent, &package, None),
                    Err(IndexError::InvalidConfig)
                ),
                "{invalid}"
            );
        }
        fs::write(&portable, r#"{"name":"sample","$schema":"https://agent-plugins.org/schemas/1.0.0/plugin.schema.json"}"#).unwrap();
        let entry =
            serde_json::to_value(installed_plugin(&agent, &package, None).unwrap()).unwrap();
        assert_eq!(entry["kind"], "Plugin");
        assert_eq!(entry["proof"], "Manifest");
        assert_eq!(entry["target"], portable.to_str().unwrap());
    }
}
