//! Windows NTFS probe. Only handles entries created in this test.
#[cfg(all(test, windows))]
mod tests {
    use std::{
        fs, io,
        path::{Path, PathBuf},
        process::Command,
    };

    struct Distribution {
        entry: PathBuf,
        source: PathBuf,
    }
    impl Distribution {
        fn create(source: &Path, entry: PathBuf) -> io::Result<Self> {
            let expected = source.canonicalize()?;
            junction::create(source, &entry)?;
            Ok(Self {
                entry,
                source: expected,
            })
        }
        fn unlink(&self) -> io::Result<()> {
            if !junction::exists(&self.entry)? || self.entry.canonicalize()? != self.source {
                return Err(io::Error::other("unexpected entry"));
            }
            // RemoveDirectoryW on the entry only. Never traverse or recurse.
            fs::remove_dir(&self.entry)
        }
    }

    #[test]
    fn junction_lifecycle() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let src = root.path().join("source");
        let entry = root.path().join("entry");
        let other = root.path().join("other");
        fs::create_dir(&src)?;
        fs::create_dir(&other)?;
        fs::write(src.join("sentinel"), "keep")?;
        let managed = Distribution::create(&src, entry.clone())?;
        assert!(junction::exists(&entry)?);
        assert_eq!(fs::read(entry.join("sentinel"))?, b"keep");
        managed.unlink()?;
        assert!(managed.unlink().is_err());
        assert_eq!(
            fs::read_dir(&src)?.collect::<io::Result<Vec<_>>>()?.len(),
            1
        );
        assert_eq!(
            fs::symlink_metadata(&entry).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        assert_eq!(fs::read(src.join("sentinel"))?, b"keep");
        fs::create_dir(&entry)?;
        assert!(managed.unlink().is_err());
        assert!(entry.is_dir());
        fs::remove_dir(&entry)?;
        junction::create(&other, &entry)?;
        assert!(managed.unlink().is_err());
        assert!(junction::exists(&entry)?);
        assert_eq!(entry.canonicalize()?, other.canonicalize()?);
        fs::remove_dir(&entry)?;
        assert_eq!(fs::read(src.join("sentinel"))?, b"keep");
        Ok(())
    }

    #[test]
    fn denied_creation() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let dest = root.path().join("dest");
        let src = root.path().join("src");
        fs::create_dir(&dest)?;
        fs::create_dir(&src)?;
        fs::write(src.join("sentinel"), "keep")?;
        // Deny add-subdirectory on the disposable parent only.
        assert!(
            Command::new("icacls")
                .arg(&dest)
                .args(["/deny", "*S-1-1-0:(AD)"])
                .status()?
                .success()
        );
        let entry = dest.join("entry");
        let result = Distribution::create(&src, entry.clone());
        assert!(matches!(result,Err(e) if e.kind()==io::ErrorKind::PermissionDenied));
        assert!(!entry.try_exists()?);
        assert_eq!(fs::read(src.join("sentinel"))?, b"keep");
        root.close()
    }
}

use crate::{
    backup,
    resources::{self, Scope},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
pub mod batch;
pub mod github;
#[cfg(test)]
mod managed_tests;
pub mod mcp_template;
#[cfg(test)]
mod p42_tests;
pub mod plugins_native;
pub(crate) mod portable;
mod recycle;

#[derive(Debug, Serialize, Type, PartialEq)]
pub enum LibraryError {
    Database,
    UnsafePath,
    InvalidPackage,
    AlreadyExists,
    Unsupported,
    UnsupportedNetworkTransport,
    GithubRequestFailed(u32),
    GithubContentLimit,
    GithubTaskFailed,
    NativePluginBusy,
    NativeCliIsolated,
    NotFound,
    PermissionDenied,
    LinkFailed,
    ConfirmationRequired,
    Conflict(LinkConflict),
    TargetDrift,
    SourceMissing,
    StillDistributed(Vec<String>),
    BackupFailed,
    RecoveryRequired(String),
    ConversionPreserved { backup_id: String, copy_id: String },
    RecycleBinUnavailable,
    RefreshFailed,
}
use LibraryError::*;
type Result<T> = std::result::Result<T, LibraryError>;
impl From<rusqlite::Error> for LibraryError {
    fn from(_: rusqlite::Error) -> Self {
        Database
    }
}
impl From<io::Error> for LibraryError {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::PermissionDenied => PermissionDenied,
            io::ErrorKind::AlreadyExists => AlreadyExists,
            io::ErrorKind::NotFound => NotFound,
            _ => UnsafePath,
        }
    }
}
#[derive(Debug, Serialize, Type, PartialEq)]
pub enum LinkConflict {
    IdenticalCopy,
    DifferentCopy,
    UnrelatedOrOtherManaged,
}
#[derive(Deserialize, Type, PartialEq, Clone, Copy)]
pub enum ConflictMode {
    Reject,
    BackupAndReplace,
}
#[derive(Deserialize, Type)]
pub enum RepairAction {
    Recreate,
    ForgetMissing,
}
#[derive(Serialize, Type, PartialEq, Debug)]
pub enum LinkResult {
    Linked(String),
    AlreadyLinked(String),
}
#[derive(Serialize, Type, Debug)]
pub struct LibraryItem {
    id: String,
    name: String,
    kind: String,
    origin: String,
    version: String,
    created: String,
    #[serde(skip)]
    identity: String,
}
#[derive(Serialize, Type, Debug)]
pub struct Distribution {
    id: String,
    library_item_id: String,
    instance_id: String,
    entry_path: String,
    expected_source_path: String,
    scope: String,
    status: String,
    created: String,
}
#[derive(Serialize, Type, Debug)]
pub struct Library {
    folders: Vec<RegisteredFolder>,
    root: String,
    items: Vec<LibraryItem>,
    distributions: Vec<Distribution>,
}
#[derive(Serialize, Type, Debug, PartialEq)]
pub enum HealthIssue {
    SourceMissing(String),
    BrokenLink(String),
    TargetDrift(String),
    InvalidReference(String),
}
fn text(p: &Path) -> Result<&str> {
    p.to_str().ok_or(UnsafePath)
}
fn check(p: &Path) -> Result<()> {
    if p.components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(UnsafePath);
    }
    backup::check(p).map_err(|_| UnsafePath)
}
fn exists(p: &Path) -> Result<bool> {
    match p.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
fn valid(name: &str) -> Result<()> {
    if name.is_empty()
        || name.len() > 100
        || name.starts_with('.')
        || name.ends_with('.')
        || name.contains("..")
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || "-_.".contains(c))
    {
        return Err(UnsafePath);
    }
    let base = name.split('.').next().unwrap().to_ascii_uppercase();
    if ["CON", "AUX", "PRN", "NUL"].contains(&base.as_str())
        || base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit()
    {
        return Err(UnsafePath);
    }
    Ok(())
}
fn random(db: &Connection) -> Result<String> {
    Ok(db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?)
}
pub(crate) fn root(db: &Connection) -> Result<PathBuf> {
    let selected: Option<String> = db
        .query_row("SELECT path FROM library_root", [], |r| r.get(0))
        .optional()?;
    Ok(match selected {
        Some(s) => s.into(),
        None => backup::location(db)?.with_file_name("library"),
    })
}
fn ensure_root(db: &Connection) -> Result<PathBuf> {
    let p = root(db)?;
    check(p.parent().ok_or(UnsafePath)?)?;
    if !exists(&p)? {
        fs::create_dir(&p)?
    }
    check(&p)?;
    Ok(p.canonicalize()?)
}
pub fn register(db: &Connection, p: &Path) -> Result<()> {
    check(p)?;
    if db.query_row("SELECT EXISTS(SELECT 1 FROM library_items)", [], |r| {
        r.get::<_, bool>(0)
    })? || p.read_dir()?.next().is_some()
    {
        return Err(AlreadyExists);
    }
    let p = p.canonicalize()?;
    for agent in resources::agents(db).map_err(|_| Database)? {
        if p.starts_with(agent.root) {
            return Err(UnsafePath);
        }
    }
    db.execute(
        "INSERT OR REPLACE INTO library_root VALUES(1,?)",
        [text(&p)?],
    )?;
    Ok(())
}
#[cfg(windows)]
fn identity(p: &Path) -> Result<String> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::*;
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(p)?;
    file_id(&file)
}
#[cfg(windows)]
fn file_id(file: &fs::File) -> Result<String> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::*;
    let mut info = FILE_ID_INFO::default();
    // The directory handle stays open until the fixed-size FILE_ID_INFO is populated.
    if unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileIdInfo,
            (&raw mut info).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error().into());
    }
    Ok(format!(
        "{:016x}:{:032x}",
        info.VolumeSerialNumber,
        u128::from_le_bytes(info.FileId.Identifier)
    ))
}
#[cfg(not(windows))]
fn identity(_: &Path) -> Result<String> {
    Err(Unsupported)
}

// A sorted, length-delimited tree digest includes empty directories and filenames.
// No child links are traversed and every destination is created exclusively.
fn tree(src: &Path, dst: Option<&Path>, private: bool) -> Result<String> {
    use sha2::{Digest, Sha256};
    check(src)?;
    if let Some(out) = dst {
        fs::create_dir(out)?;
        if private {
            backup::protect(out)?
        }
    }
    let mut files = src.read_dir()?.collect::<io::Result<Vec<_>>>()?;
    files.sort_by_key(|f| f.file_name());
    let mut hash = Sha256::new();
    for f in files {
        let p = f.path();
        check(&p)?;
        let target = dst.map(|d| d.join(f.file_name()));
        let name = f.file_name();
        let bytes = name.as_encoded_bytes();
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
        let ty = f.file_type()?;
        if ty.is_dir() {
            hash.update([0]);
            hash.update(tree(&p, target.as_deref(), private)?.as_bytes())
        } else if ty.is_file() {
            let data = fs::read(&p)?;
            hash.update([1]);
            hash.update((data.len() as u64).to_le_bytes());
            hash.update(&data);
            if let Some(out) = target {
                let mut dest = fs::File::create_new(&out)?;
                if private {
                    backup::protect(&out)?
                }
                dest.write_all(&data)?;
                dest.sync_all()?;
            }
        } else {
            return Err(UnsafePath);
        }
    }
    let mut out = String::new();
    for b in hash.finalize() {
        use std::fmt::Write;
        write!(out, "{b:02x}").unwrap()
    }
    Ok(out)
}
fn copy(src: &Path, dst: &Path, private: bool) -> Result<String> {
    let before = tree(src, None, false)?;
    if tree(src, Some(dst), private)? != before
        || tree(dst, None, false)? != before
        || tree(src, None, false)? != before
    {
        return Err(TargetDrift);
    }
    Ok(before)
}
#[derive(Serialize, Type)]
pub struct LocalImport {
    kind: String,
    client_root: Option<PathBuf>,
}

pub fn inspect_import(path: &Path) -> Result<LocalImport> {
    let kind = kind(path)?;
    let client_root = path
        .parent()
        .filter(|p| {
            kind == "Skill"
                && p.file_name()
                    .is_some_and(|name| name.eq_ignore_ascii_case("skills"))
        })
        .and_then(Path::parent)
        .filter(|p| p.file_name().is_some())
        .map(Path::to_owned);
    Ok(LocalImport {
        kind: kind.to_owned(),
        client_root,
    })
}

fn kind(p: &Path) -> Result<&'static str> {
    check(p)?;
    if exists(&p.join("SKILL.md"))? {
        let path = p.join("SKILL.md");
        check(&path)?;
        if fs::read_to_string(path)?.trim().is_empty() {
            return Err(InvalidPackage);
        }
        return Ok("Skill");
    }
    for file in [
        ".claude-plugin/plugin.json",
        ".codex-plugin/plugin.json",
        "plugin.json",
    ] {
        let manifest = p.join(file);
        if exists(&manifest)? {
            check(&manifest)?;
            let doc: serde_json::Value =
                serde_json::from_slice(&fs::read(manifest)?).map_err(|_| InvalidPackage)?;
            if doc["name"].as_str().is_some_and(|s| !s.trim().is_empty()) {
                return Ok("Plugin");
            }
        }
    }
    Err(InvalidPackage)
}
fn item_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<LibraryItem> {
    Ok(LibraryItem {
        id: r.get("id")?,
        name: r.get("name")?,
        kind: r.get("kind")?,
        origin: r.get("origin")?,
        version: r.get("version")?,
        identity: r.get("identity")?,
        created: r.get("created")?,
    })
}
fn dist_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Distribution> {
    Ok(Distribution {
        id: r.get("id")?,
        library_item_id: r.get("library_item_id")?,
        instance_id: r.get("instance_id")?,
        entry_path: r.get("entry_path")?,
        expected_source_path: r.get("expected_source_path")?,
        scope: r.get("scope")?,
        status: r.get("status")?,
        created: r.get("created")?,
    })
}
#[derive(Serialize, Type, Debug)]
pub struct RegisteredFolder {
    id: String,
    path: String,
    kind: String,
}

pub fn register_folder(db: &Connection, path: &Path) -> Result<()> {
    let kind = kind(path)?;
    let path = path.canonicalize()?;
    let library = root(db)?;
    if path.starts_with(&library) || library.starts_with(&path) {
        return Err(UnsafePath);
    }
    let id = random(db)?;
    if db.execute(
        "INSERT INTO registered_folders VALUES(?,?,?,?) ON CONFLICT DO NOTHING",
        params![id, text(&path)?, kind, identity(&path)?],
    )? == 0
    {
        return Err(AlreadyExists);
    }
    Ok(())
}

pub fn forget_folder(db: &Connection, id: &str) -> Result<()> {
    if db.execute("DELETE FROM registered_folders WHERE id=?", [id])? == 0 {
        return Err(NotFound);
    }
    Ok(())
}

pub fn copy_folder(db: &Connection, id: &str) -> Result<LibraryItem> {
    let (path, key, ty): (String, String, String) = db
        .query_row(
            "SELECT path,identity,kind FROM registered_folders WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or(NotFound)?;
    let path = Path::new(&path);
    check(path)?;
    if identity(path)? != key || kind(path)? != ty {
        return Err(TargetDrift);
    }
    import(db, path)
}

pub fn list(db: &Connection) -> Result<Library> {
    let items = db
        .prepare("SELECT * FROM library_items ORDER BY name")?
        .query_map([], item_row)?
        .collect::<rusqlite::Result<_>>()?;
    let distributions = db
        .prepare(
            "SELECT * FROM distributions UNION ALL
            SELECT id,library_item_id,instance_id,'User',entry_path,'','Configured',created
            FROM mcp_distributions ORDER BY id",
        )?
        .query_map([], dist_row)?
        .collect::<rusqlite::Result<_>>()?;
    let folders = db
        .prepare("SELECT id,path,kind FROM registered_folders ORDER BY path")?
        .query_map([], |r| {
            Ok(RegisteredFolder {
                id: r.get(0)?,
                path: r.get(1)?,
                kind: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Library {
        folders,
        root: text(&root(db)?)?.into(),
        items,
        distributions,
    })
}
fn item(db: &Connection, id: &str) -> Result<LibraryItem> {
    db.query_row(
        "SELECT * FROM library_items WHERE id=? AND relative_path=id",
        [id],
        item_row,
    )
    .optional()?
    .ok_or(NotFound)
}
fn dist(db: &Connection, id: &str) -> Result<Distribution> {
    db.query_row("SELECT * FROM distributions WHERE id=?", [id], dist_row)
        .optional()?
        .ok_or(NotFound)
}
fn source(db: &Connection, item: &LibraryItem) -> Result<PathBuf> {
    valid(&item.id)?;
    let p = root(db)?.join(&item.id);
    if !exists(&p)? {
        return Err(SourceMissing);
    }
    check(&p)?;
    if identity(&p)? != item.identity {
        return Err(TargetDrift);
    }
    Ok(p.canonicalize()?)
}
fn insert(db: &Connection, name: &str, src: Option<&Path>, origin: &str) -> Result<LibraryItem> {
    valid(name)?;
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM library_items WHERE name=?)",
        [name],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(AlreadyExists);
    }
    if let Some(p) = src {
        let planned = root(db)?;
        let parent = planned.parent().ok_or(UnsafePath)?.canonicalize()?;
        if parent.starts_with(p.canonicalize()?) {
            return Err(UnsafePath);
        }
    }
    let id = random(db)?;
    let root = ensure_root(db)?;
    let dst = root.join(&id);
    let kind = if let Some(p) = src {
        check(p)?;
        let p = p.canonicalize()?;
        if root.starts_with(&p) || p.starts_with(&root) {
            return Err(UnsafePath);
        }
        let ty = kind(&p)?;
        copy(&p, &dst, false)?;
        ty
    } else {
        fs::create_dir(&dst)?;
        let mut f = fs::File::create_new(dst.join("SKILL.md"))?;
        writeln!(
            f,
            "---\nname: {name}\ndescription: Skill {name}\n---\n\n# {name}"
        )?;
        f.sync_all()?;
        "Skill"
    };
    let version = tree(&dst, None, false)?;
    db.execute("INSERT INTO library_items(id,kind,name,relative_path,origin,version,identity) VALUES(?,?,?,?,?,?,?)",params![id,kind,name,id,origin,version,identity(&dst)?])?;
    item(db, &id)
}
pub fn create(db: &Connection, name: &str) -> Result<LibraryItem> {
    insert(db, name, None, "Created")
}
pub fn import_native(db: &Connection, id: &str) -> Result<LibraryItem> {
    let (path, _) = native(db, id)?;
    import(db, &path)
}
pub fn import(db: &Connection, p: &Path) -> Result<LibraryItem> {
    check(p)?;
    tree(p, None, false)?;
    insert(
        db,
        p.file_name().and_then(|n| n.to_str()).ok_or(UnsafePath)?,
        Some(p),
        "LocalCopy",
    )
}
fn destination(db: &Connection, instance: &str, name: &str) -> Result<PathBuf> {
    valid(name)?;
    let path: String = db
        .query_row(
            "SELECT data->>'root' FROM agents WHERE id=?",
            [instance],
            |r| r.get(0),
        )
        .optional()?
        .ok_or(NotFound)?;
    let parent = Path::new(&path).join("skills");
    check(Path::new(&path))?;
    if exists(&parent)? {
        check(&parent)?;
    }
    Ok(parent.join(name))
}
fn native(db: &Connection, id: &str) -> Result<(PathBuf, String)> {
    let mut stmt=db.prepare("SELECT b.data->>'target',b.agent,s.data->>'version',s.id FROM bindings b JOIN skills s ON s.id=b.skill WHERE (b.id=?1 OR b.skill=?1) AND b.data->>'source' IN ('User','Custom') AND b.data->>'management'='Native' AND s.data->>'version' IS NOT NULL")?;
    let mut rows = stmt.query([id])?;
    let r = rows.next()?.ok_or(Unsupported)?;
    let file = PathBuf::from(r.get::<_, String>(0)?);
    let agent: String = r.get(1)?;
    let version: String = r.get(2)?;
    let skill_id: String = r.get(3)?;
    if rows.next()?.is_some() || file.file_name() != Some("SKILL.md".as_ref()) {
        return Err(Unsupported);
    }
    let parent = file.parent().ok_or(UnsafePath)?;
    if destination(
        db,
        &agent,
        text(Path::new(parent.file_name().ok_or(UnsafePath)?))?,
    )? != parent
    {
        return Err(UnsafePath);
    }
    check(&file)?;
    if format!("skill:{}",identity(&file)?)!=skill_id||db.query_row("SELECT EXISTS(SELECT 1 FROM local_entries WHERE resource=? AND (owner IS NOT NULL OR data->>'storage'='Cache' OR data->>'origin' IN ('Builtin','Plugin','CacheOnly')))",[&skill_id],|r|r.get::<_,bool>(0))?{return Err(Unsupported)}
    if file.metadata()?.permissions().readonly() || parent.metadata()?.permissions().readonly() {
        return Err(PermissionDenied);
    }
    if resources::digest(&fs::read(&file)?) != version
        || db.query_row(
            "SELECT EXISTS(SELECT 1 FROM distributions WHERE entry_path=?)",
            [text(parent)?],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Err(TargetDrift);
    }
    tree(parent, None, false)?;
    Ok((parent.into(), agent))
}
#[cfg(windows)]
fn link(src: &Path, dst: &Path) -> Result<()> {
    let path = text(src)?;
    let target = path.strip_prefix(r"\\?\").unwrap_or(path);
    if target.as_bytes().get(1) != Some(&b':') {
        return Err(Unsupported);
    }
    junction::create(target, dst).map_err(|e| {
        if e.kind() == io::ErrorKind::PermissionDenied {
            PermissionDenied
        } else {
            LinkFailed
        }
    })
}
#[cfg(windows)]
fn points(entry: &Path, src: &Path) -> Result<bool> {
    check(entry.parent().ok_or(UnsafePath)?)?;
    use std::os::windows::fs::MetadataExt;
    if entry.symlink_metadata()?.file_attributes() & 0x400 == 0 || !junction::exists(entry)? {
        return Ok(false);
    }
    let target = junction::get_target(entry)?;
    // NTFS may expose the substitute name as \??\Global\D:\... .
    let target = Path::new(
        text(&target)?
            .strip_prefix(r"Global\")
            .unwrap_or(text(&target)?),
    );
    check(target)?;
    Ok(target.canonicalize()? == src && entry.canonicalize()? == src)
}
#[cfg(not(windows))]
fn link(_: &Path, _: &Path) -> Result<()> {
    Err(Unsupported)
}
#[cfg(not(windows))]
fn points(_: &Path, _: &Path) -> Result<bool> {
    Err(Unsupported)
}
fn scoped_destination(db: &Connection, instance: &str, name: &str, scope: &str) -> Result<PathBuf> {
    if scope == "User" {
        return destination(db, instance, name);
    }
    valid(name)?;
    let project = resources::inventory::projects(db)
        .map_err(|_| Database)?
        .into_iter()
        .find(|p| p.id == scope)
        .ok_or(NotFound)?;
    let agent = resources::agents(db)
        .map_err(|_| Database)?
        .into_iter()
        .find(|a| a.id == instance)
        .ok_or(NotFound)?;
    let root = Path::new(project.root());
    check(root)?;
    let folder = root.join(match agent.client {
        resources::Client::Codex => ".agents",
        resources::Client::ClaudeCode => ".claude",
        resources::Client::DeepSeekHarness => ".dsh",
    });
    if exists(&folder)? {
        check(&folder)?
    }
    let parent = folder.join("skills");
    if exists(&parent)? {
        check(&parent)?
    }
    Ok(parent.join(name))
}

// Recorded distributions must still point to the exact managed source, even when a
// same-named shared skill exists in this project.
pub(crate) fn project_source(
    db: &Connection,
    project: &resources::inventory::Project,
    entry: &Path,
) -> Result<(PathBuf, resources::inventory::Storage)> {
    use resources::inventory::Storage;
    let d = db
        .query_row(
            "SELECT * FROM distributions WHERE scope=? AND entry_path=?",
            params![project.id, text(entry)?],
            dist_row,
        )
        .optional()?;
    let (src, storage) = if let Some(d) = d {
        let (src, expected) = validate_link(db, &d)?;
        if expected != entry {
            return Err(TargetDrift);
        }
        (src, Storage::Managed)
    } else {
        // Claude can reference a native bundle already in the registered project's
        // shared Skills directory. Derive the allowed path independently of the junction.
        let root = Path::new(project.root());
        if entry.parent() != Some(root.join(".claude/skills").as_path()) {
            return Err(TargetDrift);
        }
        let shared = root
            .join(".agents/skills")
            .join(entry.file_name().ok_or(UnsafePath)?);
        (shared, Storage::Native)
    };
    if !points(entry, &src)? {
        return Err(TargetDrift);
    }
    let file = src.join("SKILL.md");
    check(&file)?;
    Ok((file, storage))
}
fn validate_link(db: &Connection, d: &Distribution) -> Result<(PathBuf, PathBuf)> {
    let i = item(db, &d.library_item_id)?;
    let src = source(db, &i)?;
    let entry = scoped_destination(db, &d.instance_id, &i.name, &d.scope)?;
    if entry != Path::new(&d.entry_path) || src != Path::new(&d.expected_source_path) {
        return Err(TargetDrift);
    }
    Ok((src, entry))
}
// A same-volume rename retains the original ACL. Protect the archived original
// as well as the verified copy. Never change ACLs on externally linked files.
fn archived_tree(p: &Path, secure: bool) -> Result<()> {
    check(p)?;
    if p.is_dir() {
        for e in p.read_dir()? {
            archived_tree(&e?.path(), secure)?
        }
    } else {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::Storage::FileSystem::{
                BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
            };
            let file = fs::File::open(p)?;
            let mut info = BY_HANDLE_FILE_INFORMATION::default();
            // GetFileInformationByHandle writes the fixed-size structure while the file is live.
            if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
                || info.nNumberOfLinks != 1
            {
                return Err(UnsafePath);
            }
        }
    }
    if secure {
        backup::protect(p)?
    }
    Ok(())
}
fn archive(db: &Connection, p: &Path) -> Result<(String, PathBuf, String)> {
    let id = random(db)?;
    archived_tree(p, false)?;
    let dir = backup::root(db).map_err(|_| BackupFailed)?.join(&id);
    fs::create_dir(&dir).map_err(|_| BackupFailed)?;
    backup::protect(&dir).map_err(|_| BackupFailed)?;
    if dir.canonicalize()?.starts_with(p.canonicalize()?) {
        return Err(UnsafePath);
    }
    let hash = copy(p, &dir.join("snapshot"), true).map_err(|_| BackupFailed)?;
    Ok((id, dir, hash))
}
fn audit(
    db: &Connection,
    id: &str,
    target: &str,
    action: &str,
    before: &str,
    after: &str,
) -> Result<()> {
    db.execute("INSERT INTO operations(id,target,locator,file_key,config,action,before_version,after_version) VALUES(?,?,'library',?,0,?,?,?)",params![id,target,format!("library:{target}"),action,before,after])?;
    Ok(())
}
type Archive = (String, PathBuf, String);
fn install(
    db: &Connection,
    i: &LibraryItem,
    instance: &str,
    scope: &str,
    mode: ConflictMode,
    prior: Option<Archive>,
    create_link: fn(&Path, &Path) -> Result<()>,
) -> Result<LinkResult> {
    use LinkConflict::*;
    if i.kind != "Skill" {
        return Err(Unsupported);
    }
    let src = source(db, i)?;
    let version = tree(&src, None, false)?;
    if kind(&src)? != "Skill" {
        return Err(InvalidPackage);
    }
    let entry = scoped_destination(db, instance, &i.name, scope)?;
    if scope != "User" {
        let folder = entry.parent().unwrap().parent().unwrap();
        if !exists(folder)? {
            fs::create_dir(folder)?
        }
        check(folder)?;
    }
    let parent = entry.parent().unwrap();
    if !exists(parent)? {
        fs::create_dir(parent)?
    }
    check(parent)?;
    let other: Option<Distribution> = db
        .query_row(
            "SELECT * FROM distributions WHERE entry_path=?",
            [text(&entry)?],
            dist_row,
        )
        .optional()?;
    if let Some(row) = other {
        if row.library_item_id == i.id
            && row.instance_id == instance
            && row.scope == scope
            && exists(&entry)?
            && matches!(points(&entry, &src), Ok(true))
        {
            return Ok(LinkResult::AlreadyLinked(row.id));
        }
        return Err(Conflict(UnrelatedOrOtherManaged));
    }
    let already = exists(&entry)? && matches!(points(&entry, &src), Ok(true));
    let backup = if exists(&entry)? && !already {
        if check(&entry).is_err() || !entry.is_dir() || !matches!(kind(&entry), Ok("Skill")) {
            return Err(Conflict(UnrelatedOrOtherManaged));
        }
        let old = tree(&entry, None, false)?;
        if mode == ConflictMode::Reject {
            return Err(Conflict(if old == version {
                IdenticalCopy
            } else {
                DifferentCopy
            }));
        }
        let data = match prior {
            Some(a) => a,
            None => archive(db, &entry)?,
        };
        if data.2 != old {
            return Err(TargetDrift);
        }
        Some(data)
    } else {
        if prior.is_some() {
            return Err(TargetDrift);
        }
        None
    };
    let id = random(db)?;
    db.execute("INSERT INTO distributions(id,library_item_id,instance_id,scope,entry_path,expected_source_path,status) VALUES(?,?,?,?,?,?,'Linked')",params![id,i.id,instance,scope,text(&entry)?,text(&src)?])?;
    if already {
        return Ok(LinkResult::AlreadyLinked(id));
    }
    let stage = parent.join(format!(".agentdeck-{id}"));
    if let Some((aid, _, hash)) = &backup {
        audit(
            db,
            aid,
            &i.id,
            if i.origin == "ConvertedNative" {
                "convert"
            } else {
                "replace-copy"
            },
            hash,
            &version,
        )?;
    }
    create_link(&src, &stage)?;
    if !points(&stage, &src)? {
        return Err(TargetDrift);
    }
    let prepare = (|| -> Result<()> {
        if tree(&src, None, false)? != version {
            return Err(TargetDrift);
        }
        if let Some((_, dir, hash)) = &backup {
            if tree(&entry, None, false)? != *hash {
                return Err(TargetDrift);
            }
            fs::rename(&entry, dir.join("original"))?;
        }
        Ok(())
    })();
    if let Err(e) = prepare {
        unlink(&stage, &src)?;
        return Err(e);
    }
    let result = (|| -> Result<()> {
        if let Some((_, dir, hash)) = &backup {
            let original = dir.join("original");
            if tree(&original, None, false)? != *hash {
                return Err(TargetDrift);
            }
            archived_tree(&original, true)?;
        }
        if exists(&entry)? {
            return Err(TargetDrift);
        }
        fs::rename(&stage, &entry)?;
        if !points(&entry, &src)?
            || fs::read(entry.join("SKILL.md"))? != fs::read(src.join("SKILL.md"))?
        {
            return Err(LinkFailed);
        }
        Ok(())
    })();
    if let Err(error) = result {
        if let Some((aid, dir, _)) = backup
            && (exists(&entry)? || fs::rename(dir.join("original"), &entry).is_err())
        {
            return Err(RecoveryRequired(aid));
        }
        if exists(&stage)? {
            unlink(&stage, &src)?
        }
        return Err(error);
    }
    Ok(LinkResult::Linked(id))
}
pub fn distribute(
    db: &Connection,
    id: &str,
    instance: &str,
    scope: Scope,
    mode: ConflictMode,
) -> Result<LinkResult> {
    let scope = match &scope {
        Scope::User => "User",
        Scope::Project(id) if id.starts_with("project:") => id,
        Scope::Project(_) => return Err(UnsafePath),
    };
    install(db, &item(db, id)?, instance, scope, mode, None, link)
}
pub fn convert(db: &Connection, target: &str, confirm: bool) -> Result<LinkResult> {
    convert_with(db, target, confirm, link)
}
fn convert_with(
    db: &Connection,
    target: &str,
    confirm: bool,
    make: fn(&Path, &Path) -> Result<()>,
) -> Result<LinkResult> {
    if !confirm {
        return Err(ConfirmationRequired);
    }
    let (p, instance) = native(db, target)?;
    let backup = archive(db, &p)?;
    let aid = backup.0.clone();
    let i = insert(
        db,
        text(Path::new(p.file_name().unwrap()))?,
        Some(&p),
        "ConvertedNative",
    )?;
    if backup.2 != i.version {
        return Err(TargetDrift);
    }
    install(
        db,
        &i,
        &instance,
        "User",
        ConflictMode::BackupAndReplace,
        Some(backup),
        make,
    )
    .map_err(|e| match e {
        RecoveryRequired(_) => e,
        _ => ConversionPreserved {
            backup_id: aid,
            copy_id: i.id,
        },
    })
}
#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn DeviceIoControl(
        handle: *mut std::ffi::c_void,
        code: u32,
        input: *const std::ffi::c_void,
        input_size: u32,
        output: *mut std::ffi::c_void,
        output_size: u32,
        returned: *mut u32,
        overlapped: *mut std::ffi::c_void,
    ) -> i32;
}

#[cfg(windows)]
fn reparse_data(file: &fs::File) -> Result<Vec<u8>> {
    use std::os::windows::io::AsRawHandle;
    let mut data = vec![0u8; 16384];
    let mut n = 0;
    // FSCTL_GET_REPARSE_POINT, synchronous, MAXIMUM_REPARSE_DATA_BUFFER_SIZE.
    if unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            0x900a8,
            std::ptr::null(),
            0,
            data.as_mut_ptr().cast(),
            data.len() as u32,
            &mut n,
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(TargetDrift);
    }
    data.truncate(n as usize);
    Ok(data)
}

#[cfg(windows)]
fn mount_target(file: &fs::File) -> Result<PathBuf> {
    let data = reparse_data(file)?;
    // REPARSE_DATA_BUFFER: 8-byte header, four 16-bit offset/length fields,
    // then PathBuffer. SubstituteName offsets and lengths are byte counts.
    if data.len() < 16 || data[..4] != 0xa0000003u32.to_le_bytes() {
        return Err(TargetDrift);
    }
    let word = |i: usize| u16::from_le_bytes([data[i], data[i + 1]]) as usize;
    let offset = word(8);
    let len = word(10);
    if word(4) + 8 != data.len() || offset % 2 != 0 || len % 2 != 0 {
        return Err(TargetDrift);
    }
    let bytes = data
        .get(16 + offset..16 + offset + len)
        .ok_or(TargetDrift)?;
    let wide: Vec<_> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_le_bytes)
        .collect();
    let name = String::from_utf16(&wide).map_err(|_| TargetDrift)?;
    let name = name.strip_prefix(r"\??\").ok_or(TargetDrift)?;
    let target = Path::new(name.strip_prefix(r"Global\").unwrap_or(name));
    check(target).map_err(|_| TargetDrift)?;
    target.canonicalize().map_err(|_| TargetDrift)
}

#[cfg(windows)]
fn unlink(entry: &Path, src: &Path) -> Result<()> {
    let original = identity(entry).map_err(|_| TargetDrift)?;
    if !points(entry, src).map_err(|_| TargetDrift)? {
        return Err(TargetDrift);
    }
    unlink_checked(entry, src, &original)
}
#[cfg(windows)]
fn unlink_checked(entry: &Path, src: &Path, original: &str) -> Result<()> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::*;
    // Never delete via a second name lookup. Lock the reparse point itself,
    // recheck its identity and mount-point tag, then dispose only that handle.
    let handle = fs::OpenOptions::new()
        .access_mode(DELETE | FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(entry)?;
    if file_id(&handle)? != original {
        return Err(TargetDrift);
    }
    let mut tag = FILE_ATTRIBUTE_TAG_INFO::default();
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    unsafe {
        if GetFileInformationByHandleEx(
            handle.as_raw_handle(),
            FileAttributeTagInfo,
            (&raw mut tag).cast(),
            size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32,
        ) == 0
            || tag.ReparseTag != 0xa0000003
            || mount_target(&handle)? != src
        {
            return Err(TargetDrift);
        }
        if SetFileInformationByHandle(
            handle.as_raw_handle(),
            FileDispositionInfo,
            (&raw const disposition).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        ) == 0
        {
            return Err(io::Error::last_os_error().into());
        }
    }
    drop(handle);
    if exists(entry)? {
        return Err(TargetDrift);
    }
    Ok(())
}
#[cfg(not(windows))]
fn unlink(_: &Path, _: &Path) -> Result<()> {
    Err(Unsupported)
}
pub fn remove(db: &Connection, id: &str) -> Result<()> {
    let d = dist(db, id)?;
    let (src, entry) = validate_link(db, &d)?;
    unlink(&entry, &src)?;
    db.execute("DELETE FROM distributions WHERE id=?", [id])?;
    Ok(())
}
pub fn undo_import(db: &Connection, id: &str) -> Result<()> {
    let i = item(db, id)?;
    if i.origin != "LocalCopy" || tree(&source(db, &i)?, None, false)? != i.version {
        return Err(TargetDrift);
    }
    delete(db, id)
}
pub fn delete(db: &Connection, id: &str) -> Result<()> {
    let ids = db
        .prepare(
            "SELECT id FROM distributions WHERE library_item_id=?1
            UNION ALL SELECT id FROM mcp_distributions WHERE library_item_id=?1",
        )?
        .query_map([id], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if !ids.is_empty() {
        return Err(StillDistributed(ids));
    }
    let i = item(db, id)?;
    let src = source(db, &i)?;
    tree(&src, None, false)?;
    recycle::send(&src)?;
    db.execute("DELETE FROM library_items WHERE id=?", [id])?;
    Ok(())
}
pub fn trash(db: &Connection, id: &str) -> Result<()> {
    trash_with(db, id, recycle::send)
}
fn trash_with(db: &Connection, id: &str, send: fn(&Path) -> Result<()>) -> Result<()> {
    let (p, _) = native(db, id)?;
    send(&p)?;
    if exists(&p)? {
        return Err(RecycleBinUnavailable);
    }
    Ok(())
}
pub fn health(db: &Connection) -> Result<Vec<HealthIssue>> {
    let (mut items, links) = health_by_target(db)?;
    items.extend(links);
    Ok(items)
}
pub(crate) fn health_by_target(db: &Connection) -> Result<(Vec<HealthIssue>, Vec<HealthIssue>)> {
    let snapshot = list(db)?;
    let mut issues = vec![];
    for i in snapshot.items {
        match source(db, &i) {
            Err(SourceMissing) => issues.push(HealthIssue::SourceMissing(i.id)),
            Err(_) => issues.push(HealthIssue::InvalidReference(i.id)),
            Ok(p) => {
                if if i.kind == "Mcp" {
                    mcp_template::load(db, &i.id).is_err()
                } else {
                    kind(&p).ok() != Some(i.kind.as_str())
                } {
                    issues.push(HealthIssue::InvalidReference(i.id))
                }
            }
        }
    }
    let mut links = vec![];
    for d in snapshot.distributions {
        if d.status == "Configured" {
            if let Some(issue) = mcp_template::health(db, &d)? {
                links.push(issue);
            }
            continue;
        }
        let issue = match validate_link(db, &d) {
            Err(SourceMissing) => HealthIssue::BrokenLink(d.id),
            Err(_) => HealthIssue::InvalidReference(d.id),
            Ok((src, entry)) => {
                if !exists(&entry)? {
                    HealthIssue::BrokenLink(d.id)
                } else if !matches!(points(&entry, &src), Ok(true)) {
                    HealthIssue::TargetDrift(d.id)
                } else {
                    continue;
                }
            }
        };
        links.push(issue)
    }
    Ok((issues, links))
}
pub fn repair(db: &Connection, id: &str, action: RepairAction) -> Result<()> {
    let d = dist(db, id)?;
    let entry = Path::new(&d.entry_path);
    check(entry.parent().ok_or(UnsafePath)?)?;
    if exists(entry)? {
        return Err(TargetDrift);
    }
    match action {
        RepairAction::ForgetMissing => {
            db.execute("DELETE FROM distributions WHERE id=?", [id])?;
        }
        RepairAction::Recreate => {
            let (src, entry) = validate_link(db, &d)?;
            if kind(&src)? != "Skill" {
                return Err(InvalidPackage);
            }
            tree(&src, None, false)?;
            link(&src, &entry)?;
            if !points(&entry, &src)? {
                return Err(LinkFailed);
            }
        }
    }
    Ok(())
}
pub fn mutate<T>(db: &mut Connection, op: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let value = op(&tx)?;
    tx.commit()?;
    resources::refresh_registered(db).map_err(|_| RefreshFailed)?;
    Ok(value)
}
