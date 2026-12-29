use super::{IndexError, digest, inventory, path_text};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    fs::File,
    io::Read,
    path::{Component, Path, PathBuf},
};

type Result<T> = std::result::Result<T, IndexError>;
pub(super) const MAX_PREVIEW_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Type)]
pub enum DocumentCategory {
    Instructions,
    Design,
    Progress,
    Decisions,
    Acceptance,
    Handoff,
    Reference,
}

#[derive(Clone, Debug, Deserialize, Serialize, Type)]
pub struct DocumentProperties {
    pub alias: String,
    pub category: DocumentCategory,
    pub pinned: bool,
    pub position: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Type)]
pub enum DocumentStatus {
    Available,
    Missing,
    PermissionDenied,
    Changed,
    OutsideScope,
    Unreadable,
}

#[derive(Clone, Debug, Serialize, Type)]
pub struct SelectedDocument {
    path: String,
    external: bool,
    target: String,
    #[serde(skip)]
    identity: String,
}

#[derive(Debug, Serialize, Type)]
pub struct ProjectDocument {
    id: String,
    path: String,
    external: bool,
    target: String,
    properties: DocumentProperties,
    status: DocumentStatus,
}

#[derive(Debug, Serialize, Type)]
pub struct DocumentText {
    pub(crate) path: String,
    pub(crate) text: String,
    pub(crate) version: String,
    pub(crate) bytes: u32,
    pub(crate) editable: bool,
    pub(crate) template_tracking: Option<super::instruction_templates::TemplateTracking>,
}

pub(crate) fn project(db: &Connection, id: &str) -> Result<inventory::Project> {
    inventory::projects(db)?
        .into_iter()
        .find(|project| project.id == id)
        .ok_or(IndexError::NotFound)
}

/// Normalize Windows disk prefixes without folding case or accepting UNC paths.
pub(crate) fn local_path(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
        return Err(IndexError::InvalidRoot);
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        let mut parts = path.components();
        let Some(Component::Prefix(prefix)) = parts.next() else {
            return Err(IndexError::InvalidRoot);
        };
        let drive = match prefix.kind() {
            Prefix::Disk(drive) | Prefix::VerbatimDisk(drive) => drive,
            _ => return Err(IndexError::InvalidRoot),
        };
        let drive = char::from(drive).to_ascii_uppercase();
        let volume = [drive as u16, u16::from(b':'), u16::from(b'\\'), 0];
        // Reject mapped network drives before the first file-system lookup.
        if unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(volume.as_ptr()) } == 4 {
            return Err(IndexError::InvalidRoot);
        }
        if parts.clone().any(|part| {
            matches!(part, Component::Normal(name) if name.as_encoded_bytes().iter().any(|b| matches!(b, b':' | b'*' | b'?')))
        }) {
            return Err(IndexError::InvalidRoot);
        }
        let mut normalized = PathBuf::from(format!("{drive}:\\"));
        for part in parts.skip(1) {
            normalized.push(part);
        }
        Ok(normalized)
    }
    #[cfg(not(windows))]
    Ok(path.components().collect())
}

pub(crate) fn canonical_local(path: &Path) -> Result<PathBuf> {
    local_path(&path.canonicalize()?)
}

pub(crate) fn check_physical(path: &Path) -> Result<()> {
    let ancestors: Vec<_> = path.ancestors().collect();
    for component in ancestors
        .into_iter()
        .rev()
        .filter(|ancestor| ancestor.has_root())
    {
        let metadata = component.symlink_metadata()?;
        #[cfg(windows)]
        let redirected = {
            use std::os::windows::fs::MetadataExt;
            metadata.file_attributes() & 0x400 != 0
        };
        #[cfg(not(windows))]
        let redirected = metadata.is_symlink();
        if redirected {
            return Err(IndexError::InvalidRoot);
        }
    }
    Ok(())
}

/// Resolve the spelling of each entry without replacing junctions with their targets.
#[cfg(windows)]
fn entry_spelling(path: &Path) -> Result<PathBuf> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::{
        Foundation::INVALID_HANDLE_VALUE,
        Storage::FileSystem::{FindClose, FindFirstFileW, WIN32_FIND_DATAW},
    };
    let mut components = path.components();
    let drive = components.next().ok_or(IndexError::InvalidRoot)?;
    let mut corrected = PathBuf::from(drive.as_os_str());
    corrected.push(r"\");
    for part in components.skip(1) {
        let candidate = corrected.join(part);
        let wide: Vec<_> = candidate.as_os_str().encode_wide().chain([0]).collect();
        let mut data = WIN32_FIND_DATAW::default();
        // The search names a single literal entry. Close the returned search handle here.
        let handle = unsafe { FindFirstFileW(wide.as_ptr(), &mut data) };
        if handle == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error().into());
        }
        unsafe { FindClose(handle) };
        let name = data.cFileName.split(|code| *code == 0).next().unwrap();
        corrected.push(std::ffi::OsString::from_wide(name));
    }
    Ok(corrected)
}

pub(crate) fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"))
}

#[cfg(windows)]
fn verify_open_path(file: &File, expected: &Path) -> Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;
    // Query the opened handle so a redirect between resolution and open cannot authorize a read.
    let handle = file.as_raw_handle();
    let size = unsafe { GetFinalPathNameByHandleW(handle, std::ptr::null_mut(), 0, 0) };
    if size == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let mut buffer = vec![0; size as usize];
    let len = unsafe { GetFinalPathNameByHandleW(handle, buffer.as_mut_ptr(), size, 0) };
    if len == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    if len >= size {
        return Err(IndexError::DocumentChanged);
    }
    let path = String::from_utf16(&buffer[..len as usize]).map_err(|_| IndexError::InvalidRoot)?;
    if local_path(Path::new(&path))? != expected {
        return Err(IndexError::DocumentChanged);
    }
    Ok(())
}

pub(crate) fn open_local_document(entry: &Path, root: Option<&Path>) -> Result<(File, PathBuf)> {
    open_document_at(entry, root, None)
}

fn open_document_at(
    entry: &Path,
    root: Option<&Path>,
    expected: Option<&Path>,
) -> Result<(File, PathBuf)> {
    if !is_markdown(entry) {
        return Err(IndexError::InvalidConfig);
    }
    let (file, resolved) = open_scoped_file(entry, root, expected)?;
    if !is_markdown(&resolved) {
        return Err(IndexError::InvalidConfig);
    }
    Ok((file, resolved))
}

pub(crate) fn open_scoped_file(
    entry: &Path,
    root: Option<&Path>,
    expected: Option<&Path>,
) -> Result<(File, PathBuf)> {
    let entry = local_path(entry)?;
    if let Some(root) = root {
        let root = local_path(root)?;
        if !entry.starts_with(&root) || canonical_local(&root)? != root {
            return Err(IndexError::InvalidRoot);
        }
    }
    let resolved = canonical_local(&entry)?;
    if let Some(root) = root
        && !resolved.starts_with(local_path(root)?)
    {
        return Err(IndexError::InvalidRoot);
    }
    if expected.is_some_and(|expected| resolved != expected) {
        return Err(IndexError::DocumentChanged);
    }
    if !resolved.metadata()?.is_file() {
        return Err(IndexError::InvalidConfig);
    }
    let file = File::open(&resolved)?;
    if !file.metadata()?.is_file() {
        return Err(IndexError::InvalidConfig);
    }
    #[cfg(windows)]
    verify_open_path(&file, &resolved)?;
    if canonical_local(&entry)? != resolved {
        return Err(IndexError::DocumentChanged);
    }
    Ok((file, resolved))
}

impl SelectedDocument {
    fn open(&self, root: &Path) -> Result<(File, PathBuf)> {
        let path = Path::new(&self.path);
        let entry = if self.external {
            path.to_owned()
        } else {
            if !path
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
            {
                return Err(IndexError::InvalidRoot);
            }
            root.join(path)
        };
        let (file, target) = open_document_at(
            &entry,
            (!self.external).then_some(root),
            Some(Path::new(&self.target)),
        )?;
        if crate::agents::file_id(&file)? != self.identity {
            return Err(IndexError::DocumentChanged);
        }
        Ok((file, target))
    }

    fn status(&self, root: &Path) -> DocumentStatus {
        match self.open(root) {
            Ok(_) => DocumentStatus::Available,
            Err(IndexError::NotFound) => DocumentStatus::Missing,
            Err(IndexError::PermissionDenied) => DocumentStatus::PermissionDenied,
            Err(IndexError::DocumentChanged) => DocumentStatus::Changed,
            Err(IndexError::InvalidRoot) => DocumentStatus::OutsideScope,
            Err(_) => DocumentStatus::Unreadable,
        }
    }
}

pub(crate) fn select(
    db: &Connection,
    project_id: &str,
    paths: &[PathBuf],
) -> Result<Vec<SelectedDocument>> {
    let project = project(db, project_id)?;
    let root = local_path(Path::new(project.root()))?;
    paths
        .iter()
        .map(|path| {
            let entry = local_path(path)?;
            #[cfg(windows)]
            let entry = entry_spelling(&entry)?;
            let relative = entry.strip_prefix(&root).ok();
            let (file, target) = open_local_document(&entry, relative.map(|_| root.as_path()))?;
            Ok(SelectedDocument {
                path: path_text(relative.unwrap_or(&entry))?,
                external: relative.is_none(),
                target: path_text(&target)?,
                identity: crate::agents::file_id(&file)?,
            })
        })
        .collect()
}

struct Binding {
    id: String,
    entry: SelectedDocument,
    properties: String,
}

fn binding_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Binding> {
    Ok(Binding {
        id: row.get(0)?,
        entry: SelectedDocument {
            path: row.get(1)?,
            external: row.get(2)?,
            target: row.get(3)?,
            identity: row.get(4)?,
        },
        properties: row.get(5)?,
    })
}

pub(crate) fn list(db: &Connection, project_id: &str) -> Result<Vec<ProjectDocument>> {
    let project = project(db, project_id)?;
    let mut statement = db.prepare(
        "SELECT id,path,external,target,identity,properties FROM project_documents
         WHERE project_root=? ORDER BY json_extract(properties,'$.pinned') DESC,
         json_extract(properties,'$.position'), path, id",
    )?;
    statement
        .query_map([project.root()], binding_row)?
        .map(|row| {
            let row = row?;
            let status = row.entry.status(Path::new(project.root()));
            Ok(ProjectDocument {
                id: row.id,
                path: row.entry.path,
                external: row.entry.external,
                target: row.entry.target,
                properties: serde_json::from_str(&row.properties)?,
                status,
            })
        })
        .collect()
}

pub(crate) fn count(db: &Connection, project_id: &str) -> Result<u32> {
    let project = project(db, project_id)?;
    Ok(db.query_row(
        "SELECT count(*) FROM project_documents WHERE project_root=?",
        [project.root()],
        |row| row.get(0),
    )?)
}

fn props(properties: &DocumentProperties) -> Result<String> {
    if properties.alias.len() > 256 || properties.alias.contains(['\r', '\n']) {
        return Err(IndexError::InvalidConfig);
    }
    Ok(serde_json::to_string(properties)?)
}

pub(crate) fn bind(
    db: &mut Connection,
    project_id: &str,
    picked: &[SelectedDocument],
    properties: &[DocumentProperties],
) -> Result<Vec<String>> {
    if picked.len() != properties.len() {
        return Err(IndexError::InvalidConfig);
    }
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let project = project(&tx, project_id)?;
    let mut ids = Vec::with_capacity(picked.len());
    for (entry, properties) in picked.iter().zip(properties) {
        entry.open(Path::new(project.root()))?;
        let id: String = tx.query_row(
            "INSERT INTO project_documents(id,project_root,path,external,target,identity,properties)
             VALUES(lower(hex(randomblob(16))),?1,?2,?3,?4,?5,?6)
             ON CONFLICT(project_root,external,path) DO UPDATE SET id=id RETURNING id",
            params![project.root(),entry.path,entry.external,entry.target,entry.identity,props(properties)?],
            |row| row.get(0),
        )?;
        ids.push(id);
    }
    tx.commit()?;
    Ok(ids)
}

pub(crate) fn relocate(
    db: &mut Connection,
    project_id: &str,
    id: &str,
    entry: &SelectedDocument,
) -> Result<()> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let project = project(&tx, project_id)?;
    entry.open(Path::new(project.root()))?;
    let duplicate: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM project_documents WHERE project_root=? AND path=? AND external=? AND id<>?)",
        params![project.root(), entry.path, entry.external, id],
        |row| row.get(0),
    )?;
    if duplicate {
        return Err(IndexError::DocumentAlreadyBound);
    }
    if tx.execute(
        "UPDATE project_documents SET path=?1,external=?2,target=?3,identity=?4 WHERE project_root=?5 AND id=?6",
        params![entry.path,entry.external,entry.target,entry.identity,project.root(),id],
    )? != 1 {
        return Err(IndexError::NotFound);
    }
    tx.commit()?;
    Ok(())
}

pub(crate) fn update(
    db: &Connection,
    project_id: &str,
    id: &str,
    properties: &DocumentProperties,
) -> Result<()> {
    let project = project(db, project_id)?;
    if db.execute(
        "UPDATE project_documents SET properties=? WHERE project_root=? AND id=?",
        params![props(properties)?, project.root(), id],
    )? != 1
    {
        return Err(IndexError::NotFound);
    }
    Ok(())
}

pub(crate) fn unbind(db: &Connection, project_id: &str, id: &str) -> Result<()> {
    let project = project(db, project_id)?;
    if db.execute(
        "DELETE FROM project_documents WHERE project_root=? AND id=?",
        params![project.root(), id],
    )? != 1
    {
        return Err(IndexError::NotFound);
    }
    Ok(())
}

pub(crate) fn read(db: &Connection, project_id: &str, id: &str) -> Result<DocumentText> {
    let project = project(db, project_id)?;
    let binding = db.query_row(
        "SELECT id,path,external,target,identity,properties FROM project_documents WHERE project_root=? AND id=?",
        params![project.root(), id],
        binding_row,
    ).optional()?.ok_or(IndexError::NotFound)?;
    let root = Path::new(project.root());
    let (file, path) = binding.entry.open(root)?;
    let editable = plain(&binding.entry, root, &file, &path).is_ok();
    let mut text = read_open(file, &path)?;
    text.editable = editable;
    text.template_tracking = super::instruction_templates::tracking(db, id, &text.version)?;
    Ok(text)
}

#[cfg(windows)]
fn one_link(file: &File) -> std::io::Result<bool> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // Query link count on the same handle as the authorized file identity.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(info.nNumberOfLinks == 1)
}

#[cfg(unix)]
fn one_link(file: &File) -> std::io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    Ok(file.metadata()?.nlink() == 1)
}

fn plain(entry: &SelectedDocument, root: &Path, file: &File, target: &Path) -> Result<()> {
    if entry.external
        || local_path(&root.join(&entry.path))? != target
        || file.metadata()?.permissions().readonly()
        || !one_link(file)?
    {
        return Err(IndexError::InvalidRoot);
    }
    crate::backup::check(target)?;
    Ok(())
}

pub(super) struct WritableDocument {
    pub path: PathBuf,
    pub identity: String,
    pub text: DocumentText,
}

pub(super) fn writable(
    db: &Connection,
    project_id: Option<&str>,
    id: &str,
) -> Result<WritableDocument> {
    let root: String = db
        .query_row(
            "SELECT project_root FROM project_documents WHERE id=?",
            [id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(IndexError::NotFound)?;
    if let Some(project_id) = project_id
        && project(db, project_id)?.root() != root
    {
        return Err(IndexError::NotFound);
    }
    let binding = db.query_row(
        "SELECT id,path,external,target,identity,properties FROM project_documents WHERE id=?",
        [id],
        binding_row,
    )?;
    let root = Path::new(&root);
    let (file, path) = binding.entry.open(root)?;
    plain(&binding.entry, root, &file, &path)?;
    let text = read_open(file, &path)?;
    Ok(WritableDocument {
        path,
        identity: binding.entry.identity,
        text,
    })
}

pub(super) fn affected(db: &Connection, path: &str, identity: &str) -> Result<Vec<String>> {
    let mut statement = db.prepare("SELECT DISTINCT project_root FROM project_documents WHERE target=? AND identity=? ORDER BY project_root")?;
    Ok(statement
        .query_map(params![path, identity], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn bound_target(db: &Connection, project_id: &str, id: &str) -> Result<String> {
    let project = project(db, project_id)?;
    db.query_row(
        "SELECT target FROM project_documents WHERE id=? AND project_root=?",
        params![id, project.root()],
        |row| row.get(0),
    )
    .optional()?
    .ok_or(IndexError::NotFound)
}

pub(super) fn follow_replacement(
    db: &Connection,
    path: &Path,
    before: &str,
    after: &str,
) -> Result<()> {
    db.execute(
        "UPDATE project_documents SET identity=? WHERE target=? AND identity=?",
        params![after, path_text(path)?, before],
    )?;
    Ok(())
}

pub(super) fn verify_replacement(path: &Path) -> Result<(String, DocumentText)> {
    let (file, target) = open_document_at(path, None, Some(path))?;
    if !one_link(&file)? {
        return Err(IndexError::InvalidRoot);
    }
    crate::backup::check(&target)?;
    let identity = crate::agents::file_id(&file)?;
    Ok((identity, read_open(file, &target)?))
}

pub(crate) fn read_open(file: File, path: &Path) -> Result<DocumentText> {
    let mut data = Vec::new();
    file.take(MAX_PREVIEW_BYTES + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MAX_PREVIEW_BYTES {
        return Err(IndexError::RestrictedPreview);
    }
    let bytes = data.len() as u32;
    let version = digest(&data);
    let text = String::from_utf8(data).map_err(|_| IndexError::InvalidConfig)?;
    Ok(DocumentText {
        path: path_text(path)?,
        text,
        version,
        bytes,
        editable: false,
        template_tracking: None,
    })
}

#[cfg(test)]
mod tests;
