use super::*;
use std::io::Read;

const DEFAULT_LIMIT: u32 = 32 * 1024;
const STANDARD: [&str; 2] = ["AGENTS.override.md", "AGENTS.md"];

#[derive(Default, Deserialize)]
struct Settings {
    project_doc_max_bytes: Option<u32>,
    #[serde(default)]
    project_doc_fallback_filenames: Vec<String>,
    project_root_markers: Option<Vec<String>>,
}

fn settings(root: &Path) -> Result<Option<Settings>> {
    let path = root.join("config.toml");
    match documents::check_physical(&path) {
        Ok(()) => (),
        Err(IndexError::NotFound) => return Ok(None),
        Err(error) => return Err(error),
    }
    let file = match documents::open_scoped_file(&path, Some(root), Some(&path)) {
        Ok((file, _)) => file,
        Err(IndexError::NotFound) => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut text = String::new();
    file.take(1024 * 1024 + 1).read_to_string(&mut text)?;
    if text.len() > 1024 * 1024 {
        return Err(IndexError::RestrictedPreview);
    }
    toml::from_str(text.trim_start_matches('\u{feff}'))
        .map(Some)
        .map_err(|_| IndexError::InvalidConfig)
}

fn choose(
    result: &mut Inspection,
    boundary: &Path,
    directory: &Path,
    scope: InstructionScope,
    candidates: impl IntoIterator<Item = String>,
    remaining: &mut Option<u32>,
) -> Result<()> {
    let mut winner = false;
    let mut uncertain = false;
    for name in candidates {
        let path = directory.join(name);
        let index = if documents::is_markdown(&path) {
            result.push(
                &path,
                boundary,
                scope,
                if !winner && !uncertain {
                    *remaining
                } else {
                    None
                },
            )?
        } else {
            let index = result.scan.candidates.len();
            result.scan.candidates.push(InstructionCandidate {
                id: None,
                path: path_text(&path)?,
                scope,
                state: InstructionState::Unsupported,
                bytes: None,
                included_bytes: None,
                duplicate_of: None,
            });
            index
        };
        let candidate = &mut result.scan.candidates[index];
        if candidate.state != InstructionState::Selected {
            uncertain |= !winner
                && !matches!(
                    candidate.state,
                    InstructionState::Missing
                        | InstructionState::Empty
                        | InstructionState::NotRegular
                        | InstructionState::EmptyAtLimit
                );
            winner |= candidate.state == InstructionState::EmptyAtLimit;
            continue;
        }
        if winner {
            candidate.state = InstructionState::Shadowed;
        } else if let Some(remaining) = remaining
            && (!uncertain || *remaining == 0)
        {
            let bytes = candidate
                .bytes
                .expect("readable candidate has a byte count");
            let included = bytes.min(*remaining);
            *remaining -= included;
            candidate.included_bytes = Some(included);
            candidate.state = if included == 0 {
                InstructionState::OverLimit
            } else if included < bytes {
                InstructionState::Limited
            } else {
                InstructionState::Selected
            };
        } else {
            candidate.state = InstructionState::Uncertain;
        }
        winner = true;
    }
    if uncertain && *remaining != Some(0) {
        *remaining = None;
    }
    Ok(())
}

fn single_name(name: &str) -> bool {
    let mut components = Path::new(name).components();
    matches!(components.next(), Some(Component::Normal(part)) if part == name)
        && components.next().is_none()
}

pub(super) fn inspect(
    agent: &Agent,
    workspace: Option<&Workspace>,
    result: &mut Inspection,
) -> Result<()> {
    let root = documents::local_path(Path::new(&agent.root))?;
    result.scan.notes.push(InstructionNote::CodexRuntime);
    let config = match settings(&root) {
        Ok(config) => config.unwrap_or_default(),
        Err(_) => {
            result
                .scan
                .notes
                .push(InstructionNote::CodexConfigUnavailable);
            Settings::default()
        }
    };
    let standard = || STANDARD.map(str::to_owned);
    let mut global_limit = Some(u32::MAX);
    choose(
        result,
        &root,
        &root,
        InstructionScope::Global,
        standard(),
        &mut global_limit,
    )?;
    let Some(workspace) = workspace else {
        return Ok(());
    };
    let mut remaining = Some(config.project_doc_max_bytes.unwrap_or(DEFAULT_LIMIT));
    result.scan.byte_limit = remaining;
    if config.project_doc_max_bytes.is_some() {
        result.scan.limit_source = Some(path_text(&root.join("config.toml"))?);
    }
    let markers = config
        .project_root_markers
        .unwrap_or_else(|| vec![".git".into()]);
    let mut chain = Vec::new();
    let mut detected = None;
    for directory in workspace
        .directory
        .ancestors()
        .take_while(|path| path.starts_with(&workspace.root))
    {
        chain.push(directory);
        for marker in markers.iter().filter(|marker| single_name(marker)) {
            if directory.join(marker).symlink_metadata().is_ok() {
                detected = Some(path_text(directory)?);
                break;
            }
        }
        if detected.is_some() {
            break;
        }
    }
    if detected.is_none() {
        result
            .scan
            .notes
            .push(InstructionNote::ProjectRootUnverified);
        chain.truncate(1);
    }
    result.scan.resolved_project_root = detected;
    let mut names = standard().to_vec();
    for name in config.project_doc_fallback_filenames {
        if single_name(&name) {
            if !names.contains(&name) {
                names.push(name);
            }
        } else if !result
            .scan
            .notes
            .contains(&InstructionNote::CodexConfigUnavailable)
        {
            result
                .scan
                .notes
                .push(InstructionNote::CodexConfigUnavailable);
        }
    }
    for (index, directory) in chain.into_iter().rev().enumerate() {
        let scope = if index == 0 && result.scan.resolved_project_root.is_some() {
            InstructionScope::Project
        } else {
            InstructionScope::Directory
        };
        choose(
            result,
            &workspace.root,
            directory,
            scope,
            names.iter().cloned(),
            &mut remaining,
        )?;
    }
    Ok(())
}
