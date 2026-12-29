use crate::resources::{
    Agent, Client, IndexError, agents, digest,
    documents::{self, DocumentText},
    path_text,
};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    fs::File,
    io::Read,
    path::{Component, Path, PathBuf},
};

mod claude;
mod codex;

type Result<T> = std::result::Result<T, IndexError>;

#[derive(Clone, Deserialize, Type)]
pub(crate) struct InstructionQuery {
    pub instance_id: String,
    pub project_id: Option<String>,
    pub directory: String,
    pub target_file: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Type)]
pub(crate) enum InstructionScope {
    Global,
    Project,
    Directory,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Type)]
pub(crate) enum InstructionState {
    Selected,
    Limited,
    OverLimit,
    Shadowed,
    Empty,
    Missing,
    PermissionDenied,
    OutsideScope,
    Unreadable,
    Uncertain,
    Unsupported,
    NotRegular,
    EmptyAtLimit,
    Conditional,
    ConditionMatch,
    ConditionMismatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Type)]
pub(crate) enum InstructionNote {
    CodexRuntime,
    CodexConfigUnavailable,
    ProjectRootUnverified,
    HarnessUnverified,
    ClaudeRuntime,
    ClaudeRulesUnavailable,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct InstructionCandidate {
    pub id: Option<String>,
    pub path: String,
    pub scope: InstructionScope,
    pub state: InstructionState,
    pub bytes: Option<u32>,
    pub included_bytes: Option<u32>,
    pub duplicate_of: Option<String>,
}

#[derive(Serialize, Type)]
pub(crate) struct InstructionScan {
    pub client: Client,
    pub directory: Option<String>,
    pub resolved_project_root: Option<String>,
    #[specta(type = f64)]
    pub scanned_at_ms: u64,
    pub byte_limit: Option<u32>,
    pub limit_source: Option<String>,
    pub notes: Vec<InstructionNote>,
    pub candidates: Vec<InstructionCandidate>,
    pub references: Vec<InstructionReference>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Type)]
pub(crate) enum ReferenceState {
    MarkdownLink,
    NativeImport,
    OutsideScope,
    Missing,
    Cycle,
    DepthLimit,
    Unsupported,
    ConditionalImport,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct InstructionReference {
    pub source: String,
    pub line: u32,
    pub target: String,
    pub state: ReferenceState,
}

struct Inspection {
    scan: InstructionScan,
    files: Vec<(String, CandidateFile)>,
}

struct CandidateFile {
    entry: PathBuf,
    root: PathBuf,
    target: PathBuf,
    identity: String,
    full_digest: Option<String>,
}

const SAMPLE_BYTES: u64 = 64 * 1024;

fn sample(file: &File) -> Result<(u32, Vec<u8>, std::time::SystemTime)> {
    let metadata = file.metadata()?;
    let bytes = u32::try_from(metadata.len()).map_err(|_| IndexError::RestrictedPreview)?;
    let mut prefix = Vec::new();
    file.take(SAMPLE_BYTES).read_to_end(&mut prefix)?;
    Ok((bytes, prefix, metadata.modified()?))
}

fn key(
    path: &str,
    identity: &str,
    bytes: u32,
    prefix: &[u8],
    modified: std::time::SystemTime,
) -> Result<String> {
    Ok(digest(&serde_json::to_vec(&(
        path,
        identity,
        bytes,
        digest(prefix),
        modified,
    ))?))
}

impl Inspection {
    fn push(
        &mut self,
        path: &Path,
        root: &Path,
        scope: InstructionScope,
        budget: Option<u32>,
    ) -> Result<usize> {
        let path_label = path_text(path)?;
        let mut candidate = InstructionCandidate {
            id: None,
            path: path_label,
            scope,
            state: InstructionState::Selected,
            bytes: None,
            included_bytes: None,
            duplicate_of: None,
        };
        let opened = documents::check_physical(path)
            .and_then(|()| documents::open_local_document(path, Some(root)));
        match opened {
            Ok((file, target)) => match sample(&file) {
                Ok((bytes, prefix, modified)) => {
                    let identity = super::file_id(&file)?;
                    let id = key(&candidate.path, &identity, bytes, &prefix, modified)?;
                    let full_digest = (bytes as usize == prefix.len()).then(|| digest(&prefix));
                    candidate.bytes = Some(bytes);
                    if String::from_utf8_lossy(&prefix)
                        .trim_start_matches('\u{feff}')
                        .trim()
                        .is_empty()
                    {
                        candidate.state = if u64::from(bytes) <= SAMPLE_BYTES {
                            InstructionState::Empty
                        } else {
                            InstructionState::Uncertain
                        };
                    }
                    if candidate.state == InstructionState::Selected
                        && let Some(limit) = budget
                        && limit > 0
                        && limit < bytes
                        && (limit as usize) <= prefix.len()
                        && String::from_utf8_lossy(&prefix[..limit as usize])
                            .trim_start_matches('\u{feff}')
                            .trim()
                            .is_empty()
                    {
                        candidate.state = InstructionState::EmptyAtLimit;
                        candidate.included_bytes = Some(0);
                    }
                    candidate.id = Some(id.clone());
                    self.files.push((
                        id,
                        CandidateFile {
                            entry: path.into(),
                            root: root.into(),
                            target,
                            identity,
                            full_digest,
                        },
                    ));
                }
                Err(error) => candidate.state = file_error(error),
            },
            Err(IndexError::InvalidConfig)
                if path
                    .symlink_metadata()
                    .is_ok_and(|metadata| metadata.is_dir()) =>
            {
                candidate.state = InstructionState::NotRegular;
            }
            Err(error) => candidate.state = file_error(error),
        }
        let index = self.scan.candidates.len();
        self.scan.candidates.push(candidate);
        Ok(index)
    }
}

fn file_error(error: IndexError) -> InstructionState {
    match error {
        IndexError::NotFound => InstructionState::Missing,
        IndexError::PermissionDenied => InstructionState::PermissionDenied,
        IndexError::InvalidRoot | IndexError::DocumentChanged => InstructionState::OutsideScope,
        _ => InstructionState::Unreadable,
    }
}

struct Workspace {
    root: PathBuf,
    directory: PathBuf,
}

fn workspace(db: &Connection, query: &InstructionQuery) -> Result<Option<Workspace>> {
    let Some(project_id) = &query.project_id else {
        if !query.directory.is_empty() {
            return Err(IndexError::InvalidRoot);
        }
        return Ok(None);
    };
    let project = documents::project(db, project_id)?;
    let root = documents::local_path(Path::new(project.root()))?;
    documents::check_physical(&root)?;
    if documents::canonical_local(&root)? != root {
        return Err(IndexError::InvalidRoot);
    }
    let relative = Path::new(&query.directory);
    if !relative
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
    {
        return Err(IndexError::InvalidRoot);
    }
    let directory = root.join(relative);
    documents::check_physical(&directory)?;
    let directory = documents::canonical_local(&directory)?;
    if !directory.starts_with(&root) || !directory.is_dir() {
        return Err(IndexError::InvalidRoot);
    }
    Ok(Some(Workspace { root, directory }))
}

fn inspect(db: &Connection, query: &InstructionQuery) -> Result<Inspection> {
    let agent = agents(db)?
        .into_iter()
        .find(|agent| agent.id == query.instance_id)
        .ok_or(IndexError::NotFound)?;
    let workspace = workspace(db, query)?;
    let directory = workspace
        .as_ref()
        .map(|workspace| path_text(&workspace.directory))
        .transpose()?;
    let mut result = Inspection {
        scan: InstructionScan {
            client: agent.client,
            directory,
            resolved_project_root: None,
            scanned_at_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system clock")
                .as_millis() as u64,
            byte_limit: None,
            limit_source: None,
            notes: Vec::new(),
            candidates: Vec::new(),
            references: Vec::new(),
        },
        files: Vec::new(),
    };
    match agent.client {
        Client::Codex => codex::inspect(&agent, workspace.as_ref(), &mut result)?,
        Client::ClaudeCode => claude::inspect(
            &agent,
            workspace.as_ref(),
            query.target_file.as_deref(),
            &mut result,
        )?,
        Client::DeepSeekHarness => result.scan.notes.push(InstructionNote::HarnessUnverified),
    }
    let fingerprints: std::collections::HashMap<_, _> = result
        .files
        .iter()
        .filter_map(|(id, file)| file.full_digest.as_deref().map(|digest| (id, digest)))
        .collect();
    let mut source = std::collections::HashMap::new();
    for candidate in &mut result.scan.candidates {
        if matches!(
            candidate.state,
            InstructionState::Selected | InstructionState::Limited
        ) && let Some(hash) = candidate.id.as_ref().and_then(|id| fingerprints.get(id))
        {
            match source.entry(*hash) {
                std::collections::hash_map::Entry::Occupied(entry) => {
                    candidate.duplicate_of = Some(String::clone(entry.get()))
                }
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(candidate.path.clone());
                }
            }
        }
    }
    Ok(result)
}

pub(crate) fn scan(db: &Connection, query: &InstructionQuery) -> Result<InstructionScan> {
    Ok(inspect(db, query)?.scan)
}

pub(crate) fn read(db: &Connection, query: &InstructionQuery, id: &str) -> Result<DocumentText> {
    let found = inspect(db, query)?
        .files
        .into_iter()
        .find_map(|(key, candidate)| (key == id).then_some(candidate))
        .ok_or(IndexError::DocumentChanged)?;
    read_candidate(&found, id)
}

fn read_candidate(found: &CandidateFile, id: &str) -> Result<DocumentText> {
    documents::check_physical(&found.entry)?;
    let (file, target) =
        documents::open_scoped_file(&found.entry, Some(&found.root), Some(&found.target))?;
    let identity = super::file_id(&file)?;
    let (bytes, prefix, modified) = sample(&file)?;
    if identity != found.identity
        || key(
            &path_text(&found.entry)?,
            &identity,
            bytes,
            &prefix,
            modified,
        )? != id
    {
        return Err(IndexError::DocumentChanged);
    }
    // sample advanced this handle. Rewind it instead of opening a different file for the preview.
    use std::io::Seek;
    let mut file = file;
    file.rewind()?;
    documents::read_open(file, &target)
}

#[cfg(test)]
mod tests;
