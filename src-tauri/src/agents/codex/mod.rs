pub(crate) mod mcp;
pub(crate) mod plugins;

use crate::resources::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn discover(root: PathBuf, discovery: Discovery) -> Result<Option<Agent>, IndexError> {
    if !root.is_absolute() {
        return Err(IndexError::InvalidRoot);
    }
    if !root.try_exists()? && discovery != Discovery::Manual {
        return Ok(None);
    }
    if !root.metadata()?.is_dir() {
        return Err(IndexError::InvalidRoot);
    }
    if !(root.join("skills").try_exists()?
        || root.join("sessions").try_exists()?
        || root.join("config.toml").try_exists()?
        || root.join("plugins/cache").try_exists()?
        || (discovery == Discovery::DefaultHome
            && root
                .with_file_name(".agents")
                .join("plugins/marketplace.json")
                .try_exists()?))
    {
        return if discovery == Discovery::DefaultHome {
            Ok(None)
        } else {
            Err(IndexError::InvalidRoot)
        };
    }
    let root = path_text(&root.canonicalize()?)?;
    let id = Client::Codex.instance_id(&root);
    Ok(Some(Agent {
        name: format!("{} {}", Client::Codex.name(), reference(&id)),
        id,
        root,
        discovery,

        client: Client::Codex,
        capabilities: vec![Capability::ReadUserSkills, Capability::ReadSkillControls],
    }))
}

#[derive(Deserialize)]
struct Config {
    skills: Option<Skills>,
}
#[derive(Deserialize)]
struct Skills {
    #[serde(default)]
    config: Vec<Control>,
}
#[derive(Serialize, Deserialize)]
pub struct Controls {
    version: String,
    entries: Vec<Control>,
}
#[derive(Serialize, Deserialize)]
struct Control {
    path: PathBuf,
    enabled: bool,
}
#[derive(Deserialize)]
struct Header {
    name: String,
    description: String,
}

// Codex project Skills: only the registered root, never CWD ancestors.
pub(super) fn project_skills(
    db: &rusqlite::Connection,
    agent: &Agent,
    projects: &[inventory::Project],
) -> Result<Vec<inventory::Entry>, IndexError> {
    let mut rows = Vec::new();
    for project in projects {
        for path in super::registered_skill_paths(db, project, ".agents/skills", false)? {
            let file = super::read_skill_file(&path.source)?;
            let name = component_name(&file.bytes);
            rows.push(inventory::Entry::project_skill(
                &agent.id,
                project,
                &path.target,
                path.storage,
                file,
                name,
            )?);
        }
    }
    Ok(rows)
}

pub(super) fn component_name(bytes: &[u8]) -> Option<String> {
    parse(bytes).map(|header| header.name)
}

fn parse(bytes: &[u8]) -> Option<Header> {
    let mut lines = std::str::from_utf8(bytes)
        .ok()?
        .trim_start_matches('\u{feff}')
        .lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    let mut yaml = String::new();
    for line in lines {
        if line.trim_end() == "---" {
            let header: Header = yaml_serde::from_str(&yaml).ok()?;
            return (!header.name.trim().is_empty() && !header.description.trim().is_empty())
                .then_some(header);
        }
        yaml.push_str(line);
        yaml.push('\n');
    }
    None
}

pub fn controls(
    db: &rusqlite::Connection,
    agent: &Agent,
    cached: Option<Controls>,
) -> Result<Option<Controls>, Failure> {
    read_controls(db, Path::new(&agent.root), cached)
        .map_err(|e| e.at(format!("Codex {} / config.toml", reference(&agent.id))))
}
fn read_controls(
    db: &rusqlite::Connection,
    root: &Path,
    cached: Option<Controls>,
) -> Result<Option<Controls>, IndexError> {
    let config = root.join("config.toml");
    if !config.try_exists()? {
        return Ok(None);
    }
    let data = fs::read_to_string(config)?;
    let version = crate::backup::version_token(&crate::backup::token_key(db)?, data.as_bytes());
    if let Some(prev) = cached
        && prev.version == version
    {
        return Ok(Some(prev));
    }
    let entries = parse_controls(&data)?;
    Ok(Some(Controls { version, entries }))
}

pub(crate) fn validate_controls(data: &str) -> Result<(), IndexError> {
    parse_controls(data).map(|_| ())
}
fn parse_controls(data: &str) -> Result<Vec<Control>, IndexError> {
    let config: Config = toml::from_str(data.trim_start_matches('\u{feff}'))
        .map_err(|_| IndexError::InvalidConfig)?;
    let entries = config.skills.map(|x| x.config).unwrap_or_default();
    if entries.iter().any(|c| !c.path.is_absolute()) {
        return Err(IndexError::InvalidConfig);
    }
    Ok(entries)
}

pub fn scan(
    agent: &Agent,
    controls: Option<&Controls>,
    cache: &CodexCache,
) -> Result<Vec<(Summary, Binding)>, Failure> {
    let entries = controls.map_or(&[][..], |c| c.entries.as_slice());
    read_entries(agent, Path::new(&agent.root), entries, cache).map_err(|e| {
        e.at(format!(
            "Codex {} / skills/*/SKILL.md",
            reference(&agent.id)
        ))
    })
}
fn read_entries(
    agent: &Agent,
    root: &Path,
    controls: &[Control],
    cache: &CodexCache,
) -> Result<Vec<(Summary, Binding)>, IndexError> {
    let mut results = vec![];
    let skills = root.join("skills");
    let mut dirs = Vec::new();
    if let Some(shared) = super::shared_skills(agent)? {
        dirs.push((shared, Source::User));
    }
    if skills.try_exists()? {
        dirs.push((
            skills.clone(),
            if agent.discovery == Discovery::Manual {
                Source::Custom
            } else {
                Source::User
            },
        ));
    }
    while let Some((dir, source)) = dirs.pop() {
        let shared = dir != skills && source == Source::User;
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let kind = if shared {
                entry.file_type()?
            } else {
                path.metadata()?.file_type()
            };
            if !kind.is_dir() {
                continue;
            }
            let folder = path_text(Path::new(path.file_name().unwrap()))?;
            if path == skills.join(".system") {
                dirs.push((path, Source::Builtin));
                continue;
            }
            if folder.starts_with('.') {
                continue;
            }
            let file = path.join("SKILL.md");
            let exists = file.try_exists()?;
            if shared && !exists {
                continue;
            }
            if shared && file.canonicalize()? != file {
                return Err(IndexError::InvalidRoot);
            }
            let target = path_text(&file)?;
            let mut state = ConfigState::Unconfigured;
            for control in controls {
                if same_entry(&control.path, &file)? {
                    state = if control.enabled {
                        ConfigState::Enabled
                    } else {
                        ConfigState::Disabled
                    };
                }
            }
            let mut summary = Summary {
                kind: ResourceKind::Skill,
                id: format!("missing:{target}"),
                path: target.clone(),
                name: folder,
                description: String::new(),
                status: FileStatus::Missing,
                version: None,
                favorite: false,
                authored: false,
            };

            if exists {
                let input = super::read_skill_file(&file)?;
                if let Some(cached) = input.cached(cache) {
                    // Invalid front matter uses the current directory name, even after a rename.
                    if cached.status == FileStatus::Normal {
                        summary.name.clone_from(&cached.name);
                    }
                    summary.description.clone_from(&cached.description);

                    summary.status = cached.status;
                } else {
                    if let Some(header) = parse(&input.bytes) {
                        summary.name = header.name;
                        summary.description = header.description;
                        summary.status = FileStatus::Normal;
                    } else {
                        summary.status = FileStatus::Invalid;
                    }
                }
                summary.version = Some(input.version);
                summary.id = input.id;
                summary.path = input.path;
            } else {
                summary.path = path_text(&path.canonicalize()?.join("SKILL.md"))?;
            }
            let binding = Binding {
                id: digest(format!("{}\0{target}", agent.id).as_bytes()),
                instance_id: agent.id.clone(),
                target,
                source,
                state,
                scope: Scope::User,
                management: Management::Native,
                operations: vec![Operation::Inspect],
            };
            results.push((summary, binding));
        }
    }
    Ok(results)
}

#[derive(Deserialize)]
struct EditConfig {
    skills: Option<EditSkills>,
}
#[derive(Deserialize)]
struct EditSkills {
    #[serde(default)]
    config: Vec<EditControl>,
}
#[derive(Deserialize)]
struct EditControl {
    path: PathBuf,
    enabled: toml::Spanned<bool>,
}

pub(crate) fn toggle(text: &str, target: &Path, enabled: bool) -> Result<String, IndexError> {
    let raw = text.strip_prefix('\u{feff}').unwrap_or(text);
    let cfg: EditConfig = toml::from_str(raw).map_err(|_| IndexError::InvalidConfig)?;
    let entries = cfg.skills.map(|s| s.config).unwrap_or_default();
    let mut span = None;
    for (i, c) in entries.iter().enumerate() {
        if !c.path.is_absolute() {
            return Err(IndexError::InvalidConfig);
        }
        for prev in &entries[..i] {
            if same_entry(&prev.path, &c.path)? {
                return Err(IndexError::InvalidConfig);
            }
        }
        if same_entry(&c.path, target)? {
            span = Some(c.enabled.span())
        }
    }
    let mut out = text.to_owned();
    if let Some(range) = span {
        let start = text.len() - raw.len();
        out.replace_range(start + range.start..start + range.end, &enabled.to_string());
    } else {
        let nl = if raw.contains("\r\n") { "\r\n" } else { "\n" };
        let path = toml::Value::String(path_text(target)?).to_string();
        if !raw.is_empty() && !raw.ends_with('\n') {
            out.push_str(nl)
        }
        out.push_str(&format!(
            "[[skills.config]]{nl}path = {path}{nl}enabled = {enabled}"
        ));
        if raw.ends_with('\n') {
            out.push_str(nl)
        }
    }
    let check: Config = toml::from_str(out.trim_start_matches('\u{feff}'))
        .map_err(|_| IndexError::InvalidConfig)?;
    for c in check.skills.ok_or(IndexError::InvalidConfig)?.config {
        if same_entry(&c.path, target)? && c.enabled == enabled {
            return Ok(out);
        }
    }
    Err(IndexError::InvalidConfig)
}
pub(super) mod usage;
