//! Read-only scanning of instance-local user Skills.
pub(crate) mod mcp;
pub(crate) mod plugins;
pub(crate) mod session;

use super::read_skill_file;
use crate::resources::*;
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

const CLIENT: Client = Client::DeepSeekHarness;

pub(super) fn discover(root: PathBuf, method: Discovery) -> Result<Option<Agent>, IndexError> {
    if !root.is_absolute() {
        return Err(IndexError::InvalidRoot);
    }
    let skills = root.join("skills");
    let has_skills = skills.try_exists()?;
    if !has_skills
        && !(root.join("sessions").try_exists()?
            || root.join("profiles").try_exists()?
            || root.join("cordis.patch.yml").try_exists()?)
    {
        return if method == Discovery::Manual {
            Err(IndexError::InvalidRoot)
        } else {
            Ok(None)
        };
    }
    if has_skills && !skills.metadata()?.is_dir() {
        return Err(IndexError::InvalidRoot);
    }
    let root = path_text(&root.canonicalize()?)?;
    let id = CLIENT.instance_id(&root);
    Ok(Some(Agent {
        name: format!("{} {}", CLIENT.name(), reference(&id)),
        id,
        root,
        discovery: method,
        client: CLIENT,
        capabilities: vec![Capability::ReadUserSkills],
    }))
}

pub(super) fn project_skills(
    db: &rusqlite::Connection,
    agent: &Agent,
    projects: &[inventory::Project],
) -> Result<Vec<inventory::Entry>, IndexError> {
    let mut rows = Vec::new();
    for project in projects {
        for root in [".dsh/skills", ".agents/skills"] {
            for path in super::registered_skill_paths(db, project, root, true)? {
                let file = read_skill_file(&path.source)?;
                let name = parse(&file.bytes).map(|(name, _)| name);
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
    }
    Ok(rows)
}

pub(super) fn scan(agent: &Agent, _cache: &SkillCache) -> Result<Vec<(Summary, Binding)>, Failure> {
    // The shared cache has no parser identity and can contain another client's summary.
    read_entries(agent).map_err(|e| {
        e.at(format!(
            "{} {} / skills",
            CLIENT.name(),
            reference(&agent.id)
        ))
    })
}

fn read_entries(agent: &Agent) -> Result<Vec<(Summary, Binding)>, IndexError> {
    let mut results = Vec::new();
    let local = Path::new(&agent.root).join("skills");
    let mut dirs = Vec::new();
    if local.try_exists()? {
        dirs.push(local.clone());
    }
    if let Some(shared) = super::shared_skills(agent)? {
        dirs.push(shared);
    }
    for skills in dirs {
        let shared = skills != local;
        for entry in fs::read_dir(skills)? {
            let entry = entry?;
            let path = entry.path();
            let name = entry.file_name();
            if name == ".system" || (shared && name.to_string_lossy().starts_with('.')) {
                continue;
            }
            let metadata = if shared {
                entry.file_type()?
            } else {
                path.metadata()?.file_type()
            };
            let (file, name) = if metadata.is_dir() {
                (path.join("SKILL.md"), path_text(Path::new(&name))?)
            } else if metadata.is_file() && path.extension().is_some_and(|ext| ext == "md") {
                let name = path_text(Path::new(
                    path.file_stem().expect("Markdown filename has a stem"),
                ))?;
                (path, name)
            } else {
                continue;
            };
            let exists = file.try_exists()?;
            if shared && !exists {
                continue;
            }
            if shared && file.canonicalize()? != file {
                return Err(IndexError::InvalidRoot);
            }
            let target = path_text(&file)?;
            let (id, physical, version, status, name, description) = if exists {
                let input = read_skill_file(&file)?;
                let (status, name, description) = match parse(&input.bytes) {
                    Some((name, description)) => (FileStatus::Normal, name, description),
                    None => (FileStatus::Invalid, name, String::new()),
                };
                (
                    input.id,
                    input.path,
                    Some(input.version),
                    status,
                    name,
                    description,
                )
            } else {
                (
                    format!("missing:{target}"),
                    target.clone(),
                    None,
                    FileStatus::Missing,
                    name,
                    String::new(),
                )
            };
            let summary = Summary {
                kind: ResourceKind::Skill,
                id,
                path: physical,
                name,
                description,
                status,
                version,
                favorite: false,
                authored: false,
            };
            let binding = Binding {
                id: digest(format!("{}\0{target}", agent.id).as_bytes()),
                instance_id: agent.id.clone(),
                target,
                source: if agent.discovery == Discovery::Manual {
                    Source::Custom
                } else {
                    Source::User
                },
                state: ConfigState::Unknown,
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
struct Header {
    name: String,
    description: String,
    #[serde(
        rename = "disable-model-invocation",
        default,
        deserialize_with = "invocation_flag"
    )]
    _disable_model_invocation: bool,
    #[serde(
        rename = "user-invocable",
        default,
        deserialize_with = "invocation_flag"
    )]
    _user_invocable: bool,
}

fn invocation_flag<'de, D: serde::Deserializer<'de>>(input: D) -> Result<bool, D::Error> {
    use serde_json::Value;
    match Value::deserialize(input)? {
        Value::Bool(value) => Ok(value),
        Value::Number(value) if value.as_i64() == Some(1) => Ok(true),
        Value::Number(value) if value.as_i64() == Some(0) => Ok(false),
        Value::String(value) => match value.to_ascii_lowercase().as_str() {
            "true" | "yes" | "on" | "1" => Ok(true),
            "false" | "no" | "off" | "0" => Ok(false),
            _ => Err(serde::de::Error::custom("invalid invocation flag")),
        },
        _ => Err(serde::de::Error::custom("invalid invocation flag")),
    }
}

fn parse(bytes: &[u8]) -> Option<(String, String)> {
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
            let name = header.name.trim();
            let description = header.description.trim();
            let valid = name.split('-').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            });
            return (valid && !description.is_empty())
                .then(|| (name.to_owned(), description.to_owned()));
        }
        yaml.push_str(line);
        yaml.push('\n');
    }
    None
}

#[cfg(test)]
mod tests;
pub(super) mod usage;
