//! Read-only scanning of instance-local user Skills.
pub(crate) mod mcp;
pub(crate) mod plugins;

use super::read_skill_file;
use crate::resources::*;
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

const CLIENT: Client = Client::ClaudeCode;

pub(super) fn discover(root: PathBuf, method: Discovery) -> Result<Option<Agent>, IndexError> {
    if !root.is_absolute() {
        return Err(IndexError::InvalidRoot);
    }
    let skills = root.join("skills");
    let has_skills = skills.try_exists()?;
    if !has_skills
        && !(root.join("projects").try_exists()?
            || (method == Discovery::DefaultHome && root.join("settings.json").try_exists()?)
            || root.join("plugins/installed_plugins.json").try_exists()?
            || (method == Discovery::DefaultHome
                && root.try_exists()?
                && root.with_file_name(".claude.json").try_exists()?))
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
        for path in super::registered_skill_paths(db, project, ".claude/skills", false)? {
            let folder = path
                .target
                .parent()
                .and_then(Path::file_name)
                .expect("Skill bundle has a folder");
            let folder = path_text(Path::new(folder))?;
            let file = read_skill_file(&path.source)?;
            let name = parse(&file.bytes, &folder).map(|(name, _)| name);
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
    let skills = Path::new(&agent.root).join("skills");
    if !skills.try_exists()? {
        return Ok(results);
    }
    for entry in fs::read_dir(skills)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let metadata = path.metadata()?;
        if !metadata.is_dir() {
            continue;
        }
        let file = path.join("SKILL.md");
        let name = path_text(Path::new(&name))?;
        let target = path_text(&file)?;
        let (id, physical, version, status, name, description) = if file.try_exists()? {
            let input = read_skill_file(&file)?;
            let (status, name, description) = match parse(&input.bytes, &name) {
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
    Ok(results)
}

#[derive(Default, Deserialize)]
struct Header {
    name: Option<String>,
    description: Option<String>,
}

pub(super) fn parse(bytes: &[u8], folder: &str) -> Option<(String, String)> {
    let text = std::str::from_utf8(bytes)
        .ok()?
        .trim_start_matches('\u{feff}');
    let mut lines = text.lines();
    let header = if lines.next().is_some_and(|line| line.trim_end() == "---") {
        let mut yaml = String::new();
        loop {
            let line = lines.next()?;
            if line.trim_end() == "---" {
                break;
            }
            yaml.push_str(line);
            yaml.push('\n');
        }
        yaml_serde::from_str::<Option<Header>>(&yaml)
            .ok()?
            .unwrap_or_default()
    } else {
        lines = text.lines();
        Header::default()
    };
    let name = header.name.unwrap_or_else(|| folder.to_owned());
    let description = header.description.unwrap_or_else(|| {
        lines
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or_default()
            .to_owned()
    });
    Some((name, description))
}

#[cfg(test)]
mod tests;
pub(super) mod usage;
