use crate::resources::{
    Agent, IndexError,
    inventory::{
        Definition, Effective, Entry, Evidence, LocalScope, Origin, PluginConfiguration,
        PluginSetting, Proof, Storage,
    },
};
use serde::Deserialize;
use std::{
    collections::HashSet,
    fs,
    path::{Component, Path},
};

#[derive(Deserialize)]
struct ProfilePackage {
    dsh: ProfileSection,
}
#[derive(Deserialize)]
struct ProfileSection {
    profile: Profile,
}
#[derive(Deserialize)]
struct Profile {
    bundles: Vec<String>,
}

#[derive(Deserialize)]
struct BundlePackage {
    name: String,
    dsh: BundleSection,
}
#[derive(Deserialize)]
struct BundleSection {
    bundle: Bundle,
}
#[derive(Deserialize)]
struct Bundle {
    patch: String,
}

fn package_segment(part: &str) -> bool {
    !part.is_empty()
        && part != "."
        && part != ".."
        && part.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-._".contains(&byte)
        })
}

fn package_name(name: &str) -> bool {
    if let Some(scoped) = name.strip_prefix('@') {
        return scoped
            .split_once('/')
            .is_some_and(|(scope, package)| package_segment(scope) && package_segment(package));
    }
    package_segment(name)
}

/// Resolves only declarations backed by a manifest inside the selected profile's node_modules.
pub(crate) fn installed_plugins(agent: &Agent, profile: &Path) -> Result<Vec<Entry>, IndexError> {
    let root = Path::new(&agent.root).canonicalize()?;
    let profiles = root.join("profiles");
    let profile = profile.canonicalize()?;
    if profile.parent() != Some(profiles.as_path()) {
        return Err(IndexError::InvalidRoot);
    }
    let profile_name = profile
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(IndexError::InvalidRoot)?;
    let index = profile.join("package.json");
    if !index.canonicalize()?.starts_with(&profile) {
        return Err(IndexError::InvalidRoot);
    }
    let index: ProfilePackage =
        serde_json::from_slice(&fs::read(index)?).map_err(|_| IndexError::InvalidConfig)?;
    let modules = profile.join("node_modules");
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for name in index.dsh.profile.bundles {
        if !package_name(&name) {
            return Err(IndexError::InvalidConfig);
        }
        let path = modules.join(&name).join("package.json");
        // Shipped bundles may resolve from the CLI installation, outside this bounded parser.
        if !seen.insert(name.clone()) || !path.try_exists()? {
            continue;
        }
        if !path.canonicalize()?.starts_with(&modules) {
            return Err(IndexError::InvalidRoot);
        }
        let package: BundlePackage =
            serde_json::from_slice(&fs::read(&path)?).map_err(|_| IndexError::InvalidConfig)?;
        let patch = Path::new(&package.dsh.bundle.patch);
        if package.name != name
            || patch.as_os_str().is_empty()
            || patch
                .components()
                .any(|part| !matches!(part, Component::CurDir | Component::Normal(_)))
        {
            return Err(IndexError::InvalidConfig);
        }
        entries.push(
            Entry::new(
                &agent.id,
                &path,
                Evidence {
                    scope: LocalScope::User,
                    origin: Origin::User,
                    proof: Proof::Manifest,
                    storage: Storage::Native,
                    state: Effective::Incomplete,
                },
                Definition::Plugin { name },
            )?
            .with_plugin_configuration(PluginConfiguration {
                setting: PluginSetting::Declared,
                market: None,
                cache_version: None,
                profile: Some(profile_name.to_owned()),
            }),
        );
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::{Client, Discovery, digest};

    // The fixture supplies an explicit publisher index. Production only scans installed bundles.
    #[derive(Deserialize)]
    struct MarketIndex {
        format: u32,
        plugins: Vec<MarketPlugin>,
    }

    #[derive(Deserialize)]
    struct MarketPlugin {
        name: String,
        versions: Vec<MarketVersion>,
    }

    #[derive(Deserialize)]
    struct MarketVersion {
        version: String,
    }

    /// A publisher index already present on disk. No index sources are discovered or fetched.
    fn catalog(agent: &Agent, path: &Path) -> Result<Vec<Entry>, IndexError> {
        if !path.is_absolute() {
            return Err(IndexError::InvalidRoot);
        }
        let index: MarketIndex =
            serde_json::from_slice(&fs::read(path)?).map_err(|_| IndexError::InvalidConfig)?;
        if index.format != 1 {
            return Err(IndexError::InvalidConfig);
        }
        let mut seen = HashSet::new();
        index
            .plugins
            .into_iter()
            .map(|plugin| {
                if !package_name(&plugin.name)
                    || !seen.insert(plugin.name.clone())
                    || plugin.versions.is_empty()
                    || plugin.versions.iter().any(|v| v.version.is_empty())
                {
                    return Err(IndexError::InvalidConfig);
                }
                Entry::new(
                    &agent.id,
                    path,
                    Evidence {
                        scope: LocalScope::User,
                        origin: Origin::User,
                        proof: Proof::Marketplace,
                        storage: Storage::Native,
                        state: Effective::Incomplete,
                    },
                    Definition::Catalog {
                        key: digest(plugin.name.as_bytes()),
                        name: plugin.name,
                    },
                )
            })
            .collect()
    }

    #[test]
    fn only_profile_declared_local_bundle_with_manifest_is_installed() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let agent = Agent {
            client: Client::DeepSeekHarness,
            id: "harness-fixture".into(),
            name: "Harness".into(),
            root: root.to_str().unwrap().into(),
            discovery: Discovery::Manual,
            capabilities: vec![],
        };
        let profile = root.join("profiles/default");
        let bundle = profile.join("node_modules/@local/example");
        let undeclared = profile.join("node_modules/undeclared");
        fs::create_dir_all(&bundle).unwrap();
        fs::create_dir_all(&undeclared).unwrap();
        let index = profile.join("package.json");
        fs::write(
            &index,
            r#"{"dsh":{"profile":{"bundles":["@local/example","missing"]}}}"#,
        )
        .unwrap();
        let manifest = bundle.join("package.json");
        let contents = r#"{"name":"@local/example","dsh":{"bundle":{"patch":"./patch.yml"}},"scripts":{"install":"SENTINEL"}}"#;
        fs::write(&manifest, contents).unwrap();
        fs::write(undeclared.join("package.json"), "unreadable JSON sentinel").unwrap();
        fs::write(bundle.join("patch.yml"), "!!js SENTINEL").unwrap();
        let mtime = manifest.metadata().unwrap().modified().unwrap();
        let entries = installed_plugins(&agent, &profile).unwrap();
        assert_eq!(entries.len(), 1);
        let row = serde_json::to_value(&entries[0]).unwrap();
        assert_eq!(row["kind"], "Plugin");
        assert_eq!(row["state"], "Unknown");
        assert_eq!(row["owner_binding"], serde_json::Value::Null);
        assert!(!row.to_string().contains("SENTINEL"));
        assert_eq!(fs::read_to_string(&manifest).unwrap(), contents);
        assert_eq!(manifest.metadata().unwrap().modified().unwrap(), mtime);
        let market = root.join("index.json");
        fs::write(&market, r#"{"format":1,"title":"Local fixture","plugins":[{"name":"@local/example","versions":[{"version":"1.0.0","source":{"type":"npm"}}]}]}"#).unwrap();
        let rows = serde_json::to_value(catalog(&agent, &market).unwrap()).unwrap();
        assert_eq!(rows[0]["kind"], "Catalog");
        assert_ne!(rows[0]["resource_id"], row["resource_id"]);
        fs::write(&index, r#"{"dsh":{"profile":{"bundles":["../escape"]}}}"#).unwrap();
        assert!(matches!(
            installed_plugins(&agent, &profile),
            Err(IndexError::InvalidConfig)
        ));
    }
}
