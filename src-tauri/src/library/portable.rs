//! Portable, non-executable subset. Never traverse a resource tree or serialize
//! its origin, client registrations, distributions, or local template history.
use super::{LibraryError, check, exists, identity, item, root, source, valid};
use crate::{
    datapackage::PackageError,
    resources::{agents, digest},
};
use PackageError::*;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    collections::BTreeSet,
    fs,
    io::Read,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, PackageError>;
const MAX_ITEMS: usize = 512;
const FILE_LIMIT: usize = 512 * 1024;
const TOTAL: usize = 8 * 1024 * 1024;
const DOCS: [&str; 2] = ["README.md", "LICENSE"];

mod restore;
pub use restore::Restoration;

impl From<LibraryError> for PackageError {
    fn from(e: LibraryError) -> Self {
        match e {
            LibraryError::Database => Database,
            LibraryError::PermissionDenied => LibraryIo,
            _ => UnsafeEntry,
        }
    }
}
impl From<std::io::Error> for PackageError {
    fn from(_: std::io::Error) -> Self {
        LibraryIo
    }
}

#[derive(Debug, Serialize, Deserialize, Type, Clone, Copy, PartialEq)]
pub enum ContentKind {
    Skill,
    Plugin,
}
impl ContentKind {
    fn marker(self) -> &'static str {
        match self {
            Self::Skill => "SKILL.md",
            Self::Plugin => "plugin.json",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Skill => "Skill",
            Self::Plugin => "Plugin",
        }
    }
}
#[derive(Debug, Serialize, Deserialize, Type, Clone)]
#[serde(deny_unknown_fields)]
pub struct ContentFile {
    pub path: String,
    pub bytes: u32,
    pub sha256: String,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    info: ContentFile,
    text: String,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Content {
    id: String,
    name: String,
    kind: ContentKind,
    files: Vec<Document>,
}
#[derive(Debug, Serialize, Type, PartialEq)]
pub enum ContentAction {
    Included,
    Add,
    IdConflict,
    NameConflict,
    DirectoryConflict,
}
#[derive(Debug, Serialize, Type)]
pub struct ContentEntry {
    pub id: String,
    pub name: String,
    pub kind: ContentKind,
    pub files: Vec<ContentFile>,
    pub action: ContentAction,
}
impl Content {
    pub fn entry(&self, action: ContentAction) -> ContentEntry {
        ContentEntry {
            id: self.id.clone(),
            name: self.name.clone(),
            kind: self.kind,
            files: self.files.iter().map(|f| f.info.clone()).collect(),
            action,
        }
    }
}

pub(crate) fn safe_text(text: &str) -> bool {
    let lower = text.to_lowercase();
    !text.contains('\0')
        && ![
            "password",
            "passwd",
            "secret",
            "token",
            "api_key",
            "api key",
            "auth.json",
            "accesskey",
            "apikey",
            "api-key",
            "authorization",
            "bearer ",
            "private key",
            "credential",
            "sk-",
            "ghp_",
            "github_pat_",
            "akia",
            "cookie:",
            "session_id",
            "access_key",
            "密钥",
            "密码",
        ]
        .iter()
        .any(|s| lower.contains(s))
        && !text
            .split(|c: char| !c.is_ascii_alphanumeric() && !"_-/+".contains(c))
            .any(|s| s.len() >= 32 && s.bytes().any(|c| c.is_ascii_digit()))
}
fn allowed(path: &str, text: &str) -> bool {
    if !safe_text(text) {
        return false;
    }
    if path == "plugin.json" {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Manifest {
            name: String,
        }
        return serde_json::from_str::<Manifest>(text)
            .is_ok_and(|m| valid(&m.name).is_ok() && safe_text(&m.name));
    }
    !text.trim().is_empty()
}
fn safe_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

pub fn validate(items: &[Content]) -> Result<()> {
    if items.len() > MAX_ITEMS {
        return Err(TooLarge);
    }
    let mut names = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut total = 0;
    for i in items {
        valid(&i.name)?;
        if !safe_text(&i.name)
            || !safe_id(&i.id)
            || !ids.insert(&i.id)
            || !names.insert(i.name.to_lowercase())
        {
            return Err(UnsafeEntry);
        }
        let mut seen = BTreeSet::new();
        for f in &i.files {
            let path = f.info.path.as_str();
            if !seen.insert(path) || (path != i.kind.marker() && !DOCS.contains(&path)) {
                return Err(UnsafeEntry);
            }
            total += f.text.len();
            if f.text.len() > FILE_LIMIT || total > TOTAL {
                return Err(TooLarge);
            }
            if f.text.len() != f.info.bytes as usize || digest(f.text.as_bytes()) != f.info.sha256 {
                return Err(VerificationFailed);
            }
            if !allowed(path, &f.text) {
                return Err(UnsafeEntry);
            }
        }
        if !seen.contains(i.kind.marker()) {
            return Err(UnsafeEntry);
        }
    }
    Ok(())
}

fn managed_root(db: &Connection) -> Result<PathBuf> {
    let dir = root(db)?;
    let app = Path::new(db.path().ok_or(Database)?)
        .parent()
        .ok_or(Database)?;
    let default = app.join("library");
    let dir = if dir == default && !exists(&dir)? {
        check(app)?;
        app.canonicalize()?.join("library")
    } else {
        check(&dir)?;
        dir.canonicalize()?
    };
    if dir.iter().any(|c| {
        [".codex", ".claude", ".dsh"]
            .iter()
            .any(|name| c.eq_ignore_ascii_case(std::ffi::OsStr::new(name)))
    }) {
        return Err(UnsafeEntry);
    }
    for agent in agents(db).map_err(|_| Database)? {
        if dir.starts_with(&agent.root) {
            return Err(UnsafeEntry);
        }
    }
    Ok(dir)
}

#[derive(Serialize)]
pub struct Destination {
    path: PathBuf,
    identity: Option<String>,
}

pub fn destination_version(db: &Connection) -> Result<Destination> {
    let path = managed_root(db)?;
    let identity = if exists(&path)? {
        Some(identity(&path)?)
    } else {
        None
    };
    Ok(Destination { path, identity })
}

fn document(dir: &Path, name: &str) -> Result<Option<Document>> {
    let path = dir.join(name);
    if !exists(&path)? {
        return Ok(None);
    }
    check(&path)?;
    let mut opts = fs::File::options();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::*;
        opts.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .share_mode(FILE_SHARE_READ);
    }
    let file = opts.open(&path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.is_symlink() {
        return Err(UnsafeEntry);
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::*;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // The File owns the live handle for this call and info is writable.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err(LibraryIo);
        }
        if info.nNumberOfLinks != 1 || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(UnsafeEntry);
        }
    }
    let mut bytes = Vec::new();
    file.take(FILE_LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > FILE_LIMIT {
        return Err(TooLarge);
    }
    let Ok(text) = String::from_utf8(bytes) else {
        return Ok(None);
    };
    if !allowed(name, &text) {
        return Ok(None);
    }
    Ok(Some(Document {
        info: ContentFile {
            path: name.into(),
            bytes: text.len() as u32,
            sha256: digest(text.as_bytes()),
        },
        text,
    }))
}

pub fn snapshot(db: &Connection) -> Result<Vec<Content>> {
    let mut q =
        db.prepare("SELECT id FROM library_items WHERE kind IN ('Skill','Plugin') ORDER BY id")?;
    let mut result = Vec::new();
    let mut root_guard = None;
    let mut total = 0;
    for (index, row) in q.query_map([], |r| r.get::<_, String>(0))?.enumerate() {
        if index >= MAX_ITEMS {
            return Err(TooLarge);
        }
        if root_guard.is_none() {
            root_guard = Some(restore::pin_directory(&managed_root(db)?)?);
        }
        let id = row?;
        if !safe_id(&id) {
            return Err(UnsafeEntry);
        }
        let local = item(db, &id)?;
        let kind = if local.kind == "Skill" {
            ContentKind::Skill
        } else {
            ContentKind::Plugin
        };
        if !safe_text(&local.name) {
            continue;
        }
        let dir = source(db, &local)?;
        let _item_guard = restore::pin_directory(&dir)?;
        #[cfg(windows)]
        if super::file_id(&_item_guard)? != local.identity {
            return Err(UnsafeEntry);
        }
        let Some(marker) = document(&dir, kind.marker())? else {
            continue;
        };
        let mut files = vec![marker];
        for name in DOCS {
            if let Some(file) = document(&dir, name)? {
                files.push(file)
            }
        }
        total += files.iter().map(|f| f.text.len()).sum::<usize>();
        if total > TOTAL {
            return Err(TooLarge);
        }
        result.push(Content {
            id,
            name: local.name,
            kind,
            files,
        });
    }
    validate(&result)?;
    Ok(result)
}

pub fn preview(
    db: &Connection,
    items: &[Content],
    destination: &Destination,
) -> Result<Vec<ContentEntry>> {
    let dir = &destination.path;
    let mut names = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut query = db.prepare("SELECT id,name,relative_path FROM library_items")?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        ids.insert(row.get::<_, String>(0)?.to_lowercase());
        ids.insert(row.get::<_, String>(2)?.to_lowercase());
        names.insert(row.get::<_, String>(1)?.to_lowercase());
    }
    items
        .iter()
        .map(|i| {
            let action = if ids.contains(&i.id) {
                ContentAction::IdConflict
            } else if names.contains(&i.name.to_lowercase()) {
                ContentAction::NameConflict
            } else if exists(&dir.join(&i.id))? {
                ContentAction::DirectoryConflict
            } else {
                ContentAction::Add
            };
            Ok(i.entry(action))
        })
        .collect()
}
