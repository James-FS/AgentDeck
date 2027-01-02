use super::*;
use crate::agents::{claude, codex, harness};
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) struct Evidence {
    pub target: NativeTarget,
    pub paths: Vec<PathBuf>,
}

pub(super) fn name(name: &str) -> bool {
    valid(name).is_ok()
        && name
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn qualified(id: &str) -> bool {
    id.split_once('@')
        .is_some_and(|(plugin, market)| name(plugin) && name(market))
}

fn json(path: &Path) -> Result<Value> {
    serde_json::from_slice(&read(path)?.ok_or(NotFound)?).map_err(|_| InvalidPackage)
}

fn version(value: &Value) -> Option<String> {
    value.as_str().filter(|v| name(v)).map(str::to_owned)
}

fn catalog(entries: Vec<resources::inventory::Entry>) -> impl Iterator<Item = String> {
    entries.into_iter().filter_map(|row| {
        row.catalog_name()
            .filter(|value| name(value))
            .map(str::to_owned)
    })
}

fn instance_error(error: resources::IndexError) -> LibraryError {
    match error {
        resources::IndexError::InvalidRoot => UnsafePath,
        _ => InvalidPackage,
    }
}

fn local_source(index: &Path, value: &str, levels: usize) -> Result<Option<PathBuf>> {
    let base = index.ancestors().nth(levels).ok_or(UnsafePath)?;
    let candidate = base.join(value);
    if !exists(&candidate)? {
        return Ok(None);
    }
    check(&candidate)?;
    let resolved = candidate.canonicalize()?;
    if !resolved.is_dir() || !resolved.starts_with(base.canonicalize()?) {
        return Err(UnsafePath);
    }
    Ok(Some(resolved))
}

fn claude_targets(agent: &resources::Agent, root: &Path) -> Result<Vec<Evidence>> {
    let mut entries = BTreeMap::new();
    for receipt in claude::plugins::user_manifest_receipts(agent).map_err(instance_error)? {
        if !qualified(&receipt.id) {
            continue;
        }
        check(&receipt.manifest)?;
        let key = receipt.id.clone();
        let target = NativeTarget {
            id: receipt.id,
            profile: None,
            version: receipt.version.filter(|v| name(v)),
            state: PluginState::Installed,
            actions: vec![NativeAction::Uninstall],
        };
        if entries
            .insert(
                key,
                Evidence {
                    target,
                    paths: vec![receipt.manifest],
                },
            )
            .is_some()
        {
            return Err(TargetDrift);
        }
    }
    for market in claude::plugins::local_markets(agent).map_err(instance_error)? {
        if !name(&market.name) {
            continue;
        }
        let source = json(&market.index)?;
        if source["name"] != market.name {
            return Err(TargetDrift);
        }
        let plugins = source["plugins"].as_array().ok_or(InvalidPackage)?;
        let known = root.join("plugins/known_marketplaces.json");
        for plugin in
            catalog(claude::plugins::catalog(agent, &market.index).map_err(instance_error)?)
        {
            let item = plugins
                .iter()
                .find(|row| row["name"] == plugin)
                .ok_or(InvalidPackage)?;
            let Some(relative) = item["source"]
                .as_str()
                .and_then(|path| path.strip_prefix("./"))
            else {
                continue;
            };
            let Some(package) = local_source(&market.index, relative, 2)? else {
                continue;
            };
            let manifest = package.join(".claude-plugin/plugin.json");
            if !exists(&manifest)? {
                continue;
            }
            check(&manifest)?;
            let id = format!("{plugin}@{}", market.name);
            if let Some(installed) = entries.get_mut(&id) {
                installed.target.actions.push(NativeAction::Update);
                installed
                    .paths
                    .extend([known.clone(), market.index.clone(), manifest]);
            } else {
                entries.insert(
                    id.clone(),
                    Evidence {
                        target: NativeTarget {
                            id,
                            profile: None,
                            version: version(&item["version"]),
                            state: PluginState::Available,
                            actions: vec![NativeAction::Install],
                        },
                        paths: vec![known.clone(), market.index.clone(), manifest],
                    },
                );
            }
        }
    }
    Ok(entries.into_values().collect())
}

fn codex_targets(agent: &resources::Agent, root: &Path) -> Result<Vec<Evidence>> {
    // The scanner proves this marketplace only for the default Codex instance.
    if agent.discovery != resources::Discovery::DefaultHome || !root.ends_with(".codex") {
        return Ok(vec![]);
    }
    let index = root
        .with_file_name(".agents")
        .join("plugins/marketplace.json");
    if !exists(&index)? {
        return Ok(vec![]);
    }
    let source = json(&index)?;
    let Some(market) = source["name"].as_str().filter(|market| name(market)) else {
        return Ok(vec![]);
    };
    let plugins = source["plugins"].as_array().ok_or(InvalidPackage)?;
    let config = root.join("config.toml");
    let controls = if exists(&config)? {
        check(&config)?;
        let text = fs::read_to_string(&config)?;
        toml::from_str::<toml::Table>(text.trim_start_matches('\u{feff}'))
            .map_err(|_| InvalidPackage)?
    } else {
        toml::Table::new()
    };
    let mut result = vec![];
    for plugin in catalog(codex::plugins::catalog(agent, &index).map_err(instance_error)?) {
        let item = plugins
            .iter()
            .find(|row| row["name"] == plugin)
            .ok_or(InvalidPackage)?;
        if item["source"]["source"] != "local" {
            continue;
        }
        let mut paths = vec![index.clone()];
        let key = format!("{plugin}@{market}");
        let configured = controls
            .get("plugins")
            .and_then(|entries| entries.get(&key))
            .is_some();
        let package_cache = root.join("plugins/cache").join(market).join(&plugin);
        let mut observed = Vec::new();
        if exists(&package_cache)? {
            check(&package_cache)?;
            for item in package_cache.read_dir()? {
                let item = item?;
                if !item.file_type()?.is_dir() {
                    continue;
                }
                let entry = codex::plugins::installed_plugin(agent, &item.path(), None)
                    .map_err(instance_error)?;
                let manifest = entry.plugin_manifest().ok_or(InvalidPackage)?;
                paths.push(manifest.into());
                let cache_version = text(Path::new(&item.file_name()))?.to_owned();
                observed.push(version(&json(manifest)?["version"]).unwrap_or(cache_version));
            }
        }
        let (state, version, actions) = match (configured, observed.as_slice()) {
            (true, [current]) => (
                PluginState::Installed,
                Some(current.clone()),
                vec![NativeAction::Uninstall],
            ),
            (false, []) => {
                let relative = item["source"]["path"]
                    .as_str()
                    .and_then(|path| path.strip_prefix("./"))
                    .ok_or(InvalidPackage)?;
                let mut actions = vec![];
                if let Some(package) = local_source(&index, relative, 3)? {
                    let portable = package.join("plugin.json");
                    let manifest = if exists(&portable)? {
                        portable
                    } else {
                        package.join(".codex-plugin/plugin.json")
                    };
                    if exists(&manifest)? {
                        let data = json(&manifest)?;
                        if data["name"] != plugin {
                            return Err(InvalidPackage);
                        }
                        paths.push(manifest);
                        actions.push(NativeAction::Install);
                    }
                }
                (PluginState::Available, None, actions)
            }
            _ => (PluginState::Uncertain, None, vec![]),
        };
        result.push(Evidence {
            target: NativeTarget {
                id: key,
                profile: None,
                version,
                state,
                actions,
            },
            paths,
        });
    }
    Ok(result)
}

fn package(name: &str) -> bool {
    if let Some(scoped) = name.strip_prefix('@') {
        scoped
            .split_once('/')
            .is_some_and(|(scope, package)| self::name(scope) && self::name(package))
    } else {
        self::name(name)
    }
}

fn harness_targets(agent: &resources::Agent, root: &Path) -> Result<Vec<Evidence>> {
    let profiles = root.join("profiles");
    if !exists(&profiles)? {
        return Ok(vec![]);
    }
    check(&profiles)?;
    let mut result = vec![];
    for profile in profiles.read_dir()? {
        let profile = profile?;
        let folder = profile.path();
        let config = folder.join("package.json");
        let profile_name = text(Path::new(&profile.file_name()))?.to_owned();
        if !name(&profile_name) || !profile.file_type()?.is_dir() || !exists(&config)? {
            continue;
        }
        let profile_json = json(&config)?;
        for entry in harness::plugins::installed_plugins(agent, &folder).map_err(instance_error)? {
            let manifest = entry.plugin_manifest().ok_or(InvalidPackage)?;
            // pnpm may place resolved files under node_modules/.pnpm.
            let resolved = manifest.canonicalize()?;
            let bundle = json(&resolved)?;
            let Some(id) = bundle["name"].as_str().filter(|id| package(id)) else {
                continue;
            };
            let spec = profile_json["dependencies"][id].as_str();
            let registry = spec.is_some_and(|spec| {
                semver::Version::parse(spec.trim_start_matches(['~', '^'])).is_ok()
            });
            let actions = if registry && !id.starts_with("@deepseek-ai/dsh-") {
                vec![NativeAction::Uninstall]
            } else {
                vec![]
            };
            result.push(Evidence {
                target: NativeTarget {
                    id: id.into(),
                    profile: Some(profile_name.clone()),
                    version: version(&bundle["version"]),
                    state: PluginState::Installed,
                    actions,
                },
                paths: vec![resolved],
            });
        }
    }
    Ok(result)
}

pub(super) fn collect(agent: &resources::Agent) -> Result<Vec<Evidence>> {
    let root = Path::new(&agent.root);
    check(root)?;
    match agent.client {
        Client::ClaudeCode => claude_targets(agent, root),
        Client::Codex => codex_targets(agent, root),
        Client::DeepSeekHarness => harness_targets(agent, root),
    }
}

pub(super) fn harness_removed(root: &Path, profile: &str, id: &str) -> Result<bool> {
    let config = root.join("profiles").join(profile).join("package.json");
    let current = json(&config)?;
    let bundles = current["dsh"]["profile"]["bundles"]
        .as_array()
        .ok_or(InvalidPackage)?;
    Ok(current["dependencies"].get(id).is_none() && !bundles.iter().any(|name| name == id))
}
