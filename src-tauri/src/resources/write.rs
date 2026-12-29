use super::{Agent, Client, ScanMode, agents, digest, write_snapshot};
use super::{
    documents,
    instruction_templates::{self as templates, TemplateApplication},
    mcp_write::{self as mcp, Edit, Meta},
};
use crate::backup;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize, Type)]
pub enum Error {
    Database,
    UnsupportedOperation,
    UnsafeTarget,
    InvalidConfig,
    Conflict(String),
    ExternalConflict(String),
    BackupFailed,
    Missing,
    Corrupted,
    ReplaceFailed,
    VerificationFailed {
        backup_id: String,
        current_version: Option<String>,
    },
    IndexFailed(String),
    CleanupFailed(String),
}
use Error::*;
impl From<rusqlite::Error> for Error {
    fn from(_: rusqlite::Error) -> Self {
        Database
    }
}
type Result<T> = std::result::Result<T, Error>;
#[derive(Debug, Serialize, Type, PartialEq)]
pub enum Availability {
    Available,
    Missing,
    Corrupted,
    Expired,
}
#[derive(Debug, Serialize, Type)]
pub struct JournalEntry {
    id: String,
    created: String,
    target: String,
    action: String,
    before_version: String,
    after_version: String,
    availability: Availability,
    #[serde(skip)]
    key: String,
    #[serde(skip)]
    config: bool,
    #[serde(skip)]
    locator: String,
}
#[derive(Serialize, Type)]
pub struct Preview {
    pub(super) current_version: Option<String>,
    external_change: bool,
    changed_lines: u32,
    redacted: bool,
    /// Removed lines are on disk. Added lines are from the backup.
    changes: Vec<super::compare::LineChange>,
}
struct Target {
    path: PathBuf,
    entry: Option<PathBuf>,
    locator: String,
}
impl Target {
    fn key(&self) -> String {
        digest(self.path.as_os_str().as_encoded_bytes())
    }
    fn read(&self) -> Result<String> {
        backup::check(&self.path).map_err(|_| UnsafeTarget)?;
        let meta = self.path.metadata().map_err(|_| UnsafeTarget)?;
        if !meta.is_file() || meta.permissions().readonly() {
            return Err(UnsafeTarget);
        }
        fs::read_to_string(&self.path).map_err(|_| InvalidConfig)
    }
    fn validate(&self, data: &str) -> Result<()> {
        if self.locator.starts_with("document:") {
            return if data.len() as u64 <= documents::MAX_PREVIEW_BYTES {
                Ok(())
            } else {
                Err(InvalidConfig)
            };
        }
        let text = data.strip_prefix('\u{feff}').unwrap_or(data);
        let valid = match self.path.extension().and_then(|s| s.to_str()) {
            Some("md") => true,
            Some("json") => serde_json::from_str::<serde_json::Value>(text).is_ok(),
            Some("yaml" | "yml") => yaml_serde::from_str::<yaml_serde::Value>(text).is_ok(),
            Some("toml") => toml::from_str::<toml::Table>(text).is_ok(),
            _ => return Err(UnsupportedOperation),
        };
        if !valid {
            return Err(InvalidConfig);
        }
        if let Some(entry) = &self.entry {
            agents::codex::toggle(data, entry, true).map_err(|_| InvalidConfig)?;
        }
        Ok(())
    }
}
pub fn binding_version(db: &Connection, id: &str) -> Result<String> {
    let t = binding(db, id)?;
    let text = t.read()?;
    t.validate(&text)?;
    token(db, &text)
}
// Claude skillOverrides span settings scopes. Harness composes profiles.
// Neither adapter has a single authoritative writable Skill switch.
fn binding(db: &Connection, id: &str) -> Result<Target> {
    let (agent,entry):(String,String)=db.query_row("SELECT a.data,b.data->>'target' FROM bindings b JOIN agents a ON b.agent=a.id WHERE b.id=?",[id],|r|Ok((r.get(0)?,r.get(1)?))).optional()?.ok_or(UnsafeTarget)?;
    let agent: Agent = serde_json::from_str(&agent).map_err(|_| Database)?;
    if agent.client != Client::Codex {
        return Err(UnsupportedOperation);
    }
    Ok(Target {
        path: Path::new(&agent.root).join("config.toml"),
        entry: Some(entry.into()),
        locator: id.into(),
    })
}

fn mcp_target(db: &Connection, id: &str) -> Result<(Target, String)> {
    let (path, key): (String, String) = db
        .query_row(
            "SELECT data->>'target',json_extract(data,'$.definition.Mcp.key') FROM local_entries
 WHERE id=? AND owner IS NULL AND data->>'kind'='Mcp' AND data->>'proof'='Configuration'
 AND data->>'storage'='Native' AND data->>'origin' IN ('User','Project','Custom')",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(UnsupportedOperation)?;
    Ok((
        Target {
            path: path.into(),
            entry: None,
            locator: "mcp".into(),
        },
        key,
    ))
}
fn token(db: &Connection, text: &str) -> Result<String> {
    Ok(backup::version_token(
        &backup::token_key(db).map_err(|_| BackupFailed)?,
        text.as_bytes(),
    ))
}
pub fn meta(db: &Connection, id: &str) -> Result<Meta> {
    Ok(read_mcp(db, id)?.0)
}
pub(crate) fn read_mcp(db: &Connection, id: &str) -> Result<(Meta, String)> {
    let (t, key) = mcp_target(db, id)?;
    let text = t.read()?;
    let format = mcp::format(&t.path)?;
    mcp::check(format, &text, &key)?;
    Ok((
        Meta {
            format,
            token: token(db, &text)?,
        },
        text,
    ))
}
pub fn config_token(db: &Connection, id: &str) -> Result<String> {
    let (_, t, _) = source(db, id)?;
    mcp::format(&t.path)?;
    token(db, &t.read()?)
}
fn resource(db: &Connection, id: Option<&str>, key: Option<&str>) -> Result<Target> {
    let mut stmt=db.prepare("SELECT data->>'target' FROM bindings WHERE (?1 IS NULL OR skill=?1) AND data->>'source'<>'Builtin'
 UNION SELECT data->>'target' FROM local_entries WHERE (?1 IS NULL OR resource=?1) AND data->>'storage'='Native' AND owner IS NULL AND data->>'origin' IN ('User','Project','Custom')")?;
    for item in stmt.query_map([id], |r| r.get::<_, String>(0))? {
        let t = Target {
            path: item?.into(),
            entry: None,
            locator: String::new(),
        };
        if key.is_none_or(|k| k == t.key()) {
            return Ok(t);
        }
    }
    Err(UnsafeTarget)
}
fn file(dir: &Path, id: &str) -> Result<PathBuf> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Database);
    }
    Ok(dir.join(id))
}
// Older journal entries used SHA-256. Reading history never initializes the key.
fn recorded_version(dir: &Path, text: &str, recorded: &str) -> Result<String> {
    if recorded.starts_with("v1:") {
        return Ok(backup::version_token(
            &backup::read_key(dir).map_err(|_| BackupFailed)?,
            text.as_bytes(),
        ));
    }
    Ok(digest(text.as_bytes()))
}
fn load(dir: &Path, id: &str, hash: &str) -> Result<String> {
    let path = file(dir, id)?;
    if !path.try_exists().map_err(|_| BackupFailed)? {
        return Err(Missing);
    }
    backup::check(&path).map_err(|_| Corrupted)?;
    let text = fs::read_to_string(path).map_err(|_| Corrupted)?;
    if recorded_version(dir, &text, hash)? != hash {
        return Err(Corrupted);
    }
    Ok(text)
}
#[derive(Deserialize, Serialize)]
struct DocumentRecovery {
    binding: String,
    path: String,
    version: String,
}

fn recovery_note(dir: &Path, id: &str) -> Result<PathBuf> {
    Ok(file(dir, id)?.with_extension("document-recovery"))
}

pub fn read_document_recovery(
    db: &Connection,
    project_id: &str,
    id: &str,
    backup_id: &str,
) -> Result<String> {
    let dir = backup::location(db).map_err(|_| BackupFailed)?;
    let note = recovery_note(&dir, backup_id)?;
    if !note.try_exists().map_err(|_| BackupFailed)? {
        return Err(Missing);
    }
    backup::check(&note).map_err(|_| Corrupted)?;
    let record: DocumentRecovery =
        serde_json::from_slice(&fs::read(note).map_err(|_| Corrupted)?).map_err(|_| Corrupted)?;
    let target = documents::bound_target(db, project_id, id).map_err(document_error)?;
    if record.binding != id || record.path != target {
        return Err(UnsafeTarget);
    }
    load(&dir, backup_id, &record.version)
}

fn history(
    db: &Connection,
    target: Option<&str>,
    offset: u32,
    id: Option<&str>,
) -> Result<Vec<JournalEntry>> {
    let dir = backup::location(db).map_err(|_| BackupFailed)?;
    let current_key = match target.map(|id| resource(db, Some(id), None)) {
        Some(Ok(t)) => Some(t.key()),
        Some(Err(UnsafeTarget)) | None => None,
        Some(Err(e)) => return Err(e),
    };
    let mut stmt=db.prepare("SELECT o.id,created,target,action,before_version,after_version,file_key,config,locator,b.operation FROM operations o LEFT JOIN backups b ON b.operation=o.id WHERE (?1 IS NULL OR target=?1 OR file_key=?4) AND (?2 IS NULL OR o.id=?2) ORDER BY o.rowid DESC LIMIT 50 OFFSET ?3")?;
    let mut rows = stmt.query(params![target, id, offset, current_key])?;
    let mut result = vec![];
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        let before_version: String = r.get(4)?;
        let availability = if r.get::<_, Option<String>>(9)?.is_none() {
            Availability::Expired
        } else {
            match load(&dir, &id, &before_version) {
                Ok(_) => Availability::Available,
                Err(Missing) => Availability::Missing,
                Err(Corrupted) => Availability::Corrupted,
                Err(e) => return Err(e),
            }
        };
        result.push(JournalEntry {
            id,
            created: r.get(1)?,
            target: r.get(2)?,
            action: r.get(3)?,
            before_version,
            after_version: r.get(5)?,
            key: r.get(6)?,
            config: r.get(7)?,
            locator: r.get(8)?,
            availability,
        });
    }
    Ok(result)
}
pub fn list(db: &Connection, target: Option<&str>, offset: u32) -> Result<Vec<JournalEntry>> {
    let mut entries = history(db, target, offset, None)?;
    for op in &mut entries {
        // Old journals did not mark plain-text configuration saves. Only expose
        // legacy SHA versions for positively identified Markdown targets.
        let legacy_config = if !op.config
            && op.locator != "mcp"
            && !op.locator.starts_with("document:")
            && !op.before_version.starts_with("v1:")
        {
            match resource(db, None, Some(&op.key)) {
                Ok(t) => t.path.extension().is_none_or(|ext| ext != "md"),
                Err(UnsafeTarget) => true,
                Err(e) => return Err(e),
            }
        } else {
            false
        };
        if op.config || op.locator == "mcp" || legacy_config {
            op.before_version.clear();
            op.after_version.clear();
        }
    }
    Ok(entries)
}
fn source(db: &Connection, id: &str) -> Result<(JournalEntry, Target, String)> {
    let op = history(db, None, 0, Some(id))?.pop().ok_or(Missing)?;
    match op.availability {
        Availability::Expired | Availability::Missing => return Err(Missing),
        Availability::Corrupted => return Err(Corrupted),
        Availability::Available => (),
    }
    let t = if let Some(id) = op.locator.strip_prefix("document:") {
        document_target(db, None, id)?
    } else if op.config {
        binding(db, &op.locator)?
    } else {
        resource(db, None, Some(&op.key))?
    };
    if t.key() != op.key {
        return Err(UnsafeTarget);
    }
    let text = load(
        &backup::location(db).map_err(|_| BackupFailed)?,
        id,
        &op.before_version,
    )?;
    Ok((op, t, text))
}
fn mask(lines: &str, marker: &str) -> String {
    if lines.is_empty() {
        return "[absent]".into();
    }
    let mut out = String::new();
    for line in lines.split_inclusive('\n') {
        out.push_str(marker);
        if line.ends_with("\r\n") {
            out.push_str("\r\n")
        } else if line.ends_with('\n') {
            out.push('\n')
        }
    }
    out
}

fn diff(path: &Path, now: &str, text: &str, after_version: &str) -> Result<Preview> {
    let current_version = digest(now.as_bytes());
    let redacted = !documents::is_markdown(path);
    let mut changes = super::compare::changes(now, text).map_err(|_| InvalidConfig)?;
    let mut changed_lines = 0usize;
    for change in &mut changes {
        changed_lines += change
            .removed
            .lines()
            .count()
            .max(change.added.lines().count());
        if redacted {
            change.removed = mask(&change.removed, "[REDACTED:current]");
            change.added = mask(&change.added, "[REDACTED:backup]");
        }
    }
    Ok(Preview {
        external_change: current_version != after_version,
        current_version: (!redacted).then_some(current_version),
        changed_lines: u32::try_from(changed_lines).map_err(|_| InvalidConfig)?,
        redacted,
        changes,
    })
}
pub fn preview(db: &Connection, id: &str) -> Result<Preview> {
    let (op, t, text) = source(db, id)?;
    let now = t.read()?;
    let mut preview = diff(&t.path, &now, &text, &op.after_version)?;
    if let Some(binding) = t.locator.strip_prefix("document:") {
        let current = documents::writable(db, None, binding).map_err(document_error)?;
        if current.path != t.path || current.text.text != now {
            return Err(UnsafeTarget);
        }
        preview.current_version = Some(document_restore_token(id, &current)?);
    }
    if op.after_version.starts_with("v1:") {
        preview.external_change = recorded_version(
            &backup::location(db).map_err(|_| BackupFailed)?,
            &now,
            &op.after_version,
        )? != op.after_version;
    }
    Ok(preview)
}

fn document_restore_token(
    operation: &str,
    current: &documents::WritableDocument,
) -> Result<String> {
    Ok(digest(
        &serde_json::to_vec(&(
            operation,
            &current.path,
            &current.identity,
            &current.text.version,
        ))
        .map_err(|_| InvalidConfig)?,
    ))
}

fn document_error(error: super::IndexError) -> Error {
    match error {
        super::IndexError::Database => Database,
        super::IndexError::InvalidConfig | super::IndexError::RestrictedPreview => InvalidConfig,
        super::IndexError::NotFound => Missing,
        _ => UnsafeTarget,
    }
}

fn document_target(db: &Connection, project: Option<&str>, id: &str) -> Result<Target> {
    let document = documents::writable(db, project, id).map_err(document_error)?;
    Ok(Target {
        path: document.path,
        entry: None,
        locator: format!("document:{id}"),
    })
}

#[derive(Serialize, Type)]
pub struct DocumentChangePreview {
    pub path: String,
    pub projects: Vec<String>,
    pub token: String,
    pub diff: Preview,
}

fn document_confirmation(
    db: &Connection,
    id: &str,
    before: &documents::WritableDocument,
    after: &str,
    application: Option<&TemplateApplication>,
) -> Result<(String, Vec<String>)> {
    if let Some(application) = application {
        templates::validate(db, application).map_err(document_error)?;
    }
    let projects =
        documents::affected(db, &before.text.path, &before.identity).map_err(document_error)?;
    let token = digest(
        &serde_json::to_vec(&(
            id,
            &before.path,
            &before.identity,
            &before.text.version,
            digest(after.as_bytes()),
            &projects,
            application,
        ))
        .map_err(|_| InvalidConfig)?,
    );
    Ok((token, projects))
}

pub fn preview_document(
    db: &Connection,
    project_id: &str,
    id: &str,
    expected: &str,
    draft: &str,
    application: Option<&TemplateApplication>,
) -> Result<DocumentChangePreview> {
    let before = documents::writable(db, Some(project_id), id).map_err(document_error)?;
    if before.text.version != expected {
        return Err(Conflict(before.text.version));
    }
    let formatted = document_format(&before.text.text, draft)?;
    let (token, projects) = document_confirmation(db, id, &before, &formatted, application)?;
    Ok(DocumentChangePreview {
        diff: diff(&before.path, &before.text.text, &formatted, expected)?,
        path: before.text.path,
        projects,
        token,
    })
}

fn document_format(old: &str, input: &str) -> Result<String> {
    if input.len() as u64 > documents::MAX_PREVIEW_BYTES {
        return Err(InvalidConfig);
    }
    let text = format_text(old, input)?;
    if text.len() as u64 > documents::MAX_PREVIEW_BYTES {
        return Err(InvalidConfig);
    }
    Ok(text)
}

pub enum Change<'a> {
    Save(&'a str),
    Document {
        project_id: &'a str,
        draft: &'a str,
        confirmation: &'a str,
        application: Option<&'a TemplateApplication>,
    },
    Toggle(bool),
    Restore(bool),
    Mcp(&'a Edit),
    ManagedMcp {
        path: &'a Path,
        updated: &'a str,
        record: ManagedMcpRecord<'a>,
    },
}
pub enum ManagedMcpRecord<'a> {
    Insert {
        id: &'a str,
        template: &'a str,
        instance: &'a str,
        version: &'a str,
    },
    Update {
        id: &'a str,
        previous: &'a str,
        version: &'a str,
    },
    Remove {
        id: &'a str,
        previous: &'a str,
    },
}

fn format_text(old: &str, input: &str) -> Result<String> {
    let mut text = input
        .strip_prefix('\u{feff}')
        .unwrap_or(input)
        .replace("\r\n", "\n");
    if old.contains("\r\n") {
        if old.replace("\r\n", "").contains('\n') {
            return Err(InvalidConfig);
        }
        text = text.replace('\n', "\r\n");
    }
    if old.starts_with('\u{feff}') {
        text.insert(0, '\u{feff}')
    }
    if old.ends_with('\n') && !text.ends_with('\n') {
        text.push_str(if old.ends_with("\r\n") { "\r\n" } else { "\n" })
    }
    Ok(text)
}
#[cfg(windows)]
fn replace(temp: &Path, path: &Path) -> io::Result<()> {
    use std::{os::windows::ffi::OsStrExt, ptr::null};
    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    // Preserve the existing file's DACL. Both terminated names live through the call.
    if unsafe {
        ReplaceFileW(
            wide(path).as_ptr(),
            wide(temp).as_ptr(),
            null(),
            0,
            null(),
            null(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
#[cfg(unix)]
fn replace(temp: &Path, path: &Path) -> io::Result<()> {
    fs::set_permissions(temp, path.metadata()?.permissions())?;
    fs::rename(temp, path)
}
fn create(path: &Path, text: &str) -> io::Result<()> {
    let mut f = fs::File::create_new(path)?;
    backup::protect(path)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()
}

pub fn apply(db: &mut Connection, id: &str, expected: &str, change: Change<'_>) -> Result<String> {
    apply_in_batch(db, id, expected, change, &mut BatchVersions::new())
}

// A later toggle of the same config may follow only a verified write from this batch.
// Keep the preview token in the key so stale requests cannot inherit an unrelated edit.
pub(crate) type BatchVersions = std::collections::HashMap<(String, String), String>;
pub(crate) fn apply_in_batch(
    db: &mut Connection,
    id: &str,
    expected: &str,
    change: Change<'_>,
    versions: &mut BatchVersions,
) -> Result<String> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let mut server_key = None;
    let (t, target, action, restore) = match change {
        Change::Save(_) => {
            if tx.query_row("SELECT EXISTS(SELECT 1 FROM local_entries WHERE resource=? AND data->>'kind' IN ('Mcp','Catalog'))",[id],|r|r.get::<_,bool>(0))?{return Err(UnsupportedOperation)}
            (resource(&tx, Some(id), None)?, id.to_owned(), "save", None)
        }
        Change::Document { project_id, .. } => (
            document_target(&tx, Some(project_id), id)?,
            id.to_owned(),
            "save_document",
            None,
        ),
        Change::Mcp(_) => {
            let (t, key) = mcp_target(&tx, id)?;
            server_key = Some(key);
            (t, id.to_owned(), "mcp", None)
        }
        Change::ManagedMcp {
            path, ref record, ..
        } => (
            Target {
                path: path.into(),
                entry: None,
                locator: "mcp".into(),
            },
            match record {
                ManagedMcpRecord::Insert { id, .. }
                | ManagedMcpRecord::Update { id, .. }
                | ManagedMcpRecord::Remove { id, .. } => (*id).to_owned(),
            },
            if matches!(record, ManagedMcpRecord::Remove { .. }) {
                "mcp_unlink"
            } else {
                "mcp_distribute"
            },
            None,
        ),
        Change::Toggle(_) => (binding(&tx, id)?, id.to_owned(), "toggle", None),
        Change::Restore(force) => {
            let (op, mut t, text) = source(&tx, id)?;
            if matches!(op.action.as_str(), "mcp_distribute" | "mcp_unlink") {
                return Err(UnsupportedOperation);
            }
            let is_document = t.locator.starts_with("document:");
            if force && is_document {
                return Err(UnsupportedOperation);
            }
            if op.locator == "mcp" {
                t.locator = op.locator;
            }
            (
                t,
                op.target,
                if is_document {
                    "restore_document"
                } else {
                    "restore"
                },
                Some((text, force, op.after_version)),
            )
        }
    };
    let document_id = t.locator.strip_prefix("document:");
    let previous_document = document_id
        .map(|id| documents::writable(&tx, None, id).map_err(document_error))
        .transpose()?;
    let old = match &previous_document {
        Some(document) if document.path == t.path => document.text.text.clone(),
        Some(_) => return Err(UnsafeTarget),
        None => t.read()?,
    };

    let sensitive = document_id.is_none() && t.path.extension().is_none_or(|v| v != "md");
    let key = if sensitive {
        Some(backup::token_key(&tx).map_err(|_| BackupFailed)?)
    } else {
        None
    };
    let version = |text: &str| {
        if let Some(key) = &key {
            backup::version_token(key, text.as_bytes())
        } else {
            digest(text.as_bytes())
        }
    };
    let before = version(&old);
    if let Some((_, false, after)) = &restore
        && recorded_version(
            &backup::location(&tx).map_err(|_| BackupFailed)?,
            &old,
            after,
        )? != *after
    {
        return Err(ExternalConflict(before));
    }
    let batch_key = (t.key(), expected.to_owned());
    let expected_version = if matches!(change, Change::Restore(_))
        && let Some(document) = &previous_document
    {
        document_restore_token(id, document)?
    } else {
        before.clone()
    };
    if expected_version
        != versions
            .get(&batch_key)
            .map(String::as_str)
            .unwrap_or(expected)
    {
        return Err(Conflict(before));
    }
    if restore.is_none() {
        t.validate(&old)?;
    }
    let new = match change {
        Change::Mcp(edit) => {
            let fmt = mcp::format(&t.path)?;
            let key = server_key.as_deref().unwrap();
            mcp::check(fmt, &old, key)?;
            let updated = match edit {
                Edit::Raw(input) => format_text(&old, input)?,
                _ => mcp::edit(fmt, &old, key, edit)?,
            };
            mcp::check(fmt, &updated, key)?;
            updated
        }
        Change::ManagedMcp { updated, .. } => updated.to_owned(),
        Change::Save(input) => format_text(&old, input)?,
        Change::Toggle(value) => agents::codex::toggle(&old, t.entry.as_ref().unwrap(), value)
            .map_err(|_| InvalidConfig)?,
        Change::Document {
            draft,
            confirmation,
            application,
            ..
        } => {
            let formatted = document_format(&old, draft)?;
            let document = previous_document.as_ref().expect("document target");
            let (token, _) = document_confirmation(&tx, id, document, &formatted, application)?;
            if confirmation != token {
                return Err(Conflict(before));
            }
            formatted
        }
        Change::Restore(_) => restore.unwrap().0,
    };
    let validate = |text: &str| -> Result<()> {
        t.validate(text)?;
        if t.locator == "mcp"
            && !mcp::validate_config(mcp::format(&t.path)?, text, action == "mcp_unlink").is_empty()
        {
            return Err(InvalidConfig);
        }
        Ok(())
    };
    validate(&new)?;
    if let Change::ManagedMcp {
        path, ref record, ..
    } = change
    {
        let rows = match record {
            ManagedMcpRecord::Insert {
                id,
                template,
                instance,
                version,
            } => tx.execute(
                "INSERT INTO mcp_distributions(id,library_item_id,instance_id,entry_path,version)
                 SELECT ?1,?2,?3,?4,?5 WHERE EXISTS(SELECT 1 FROM agents WHERE id=?3)
                 AND EXISTS(SELECT 1 FROM library_items WHERE id=?2 AND version=?5)
                 ON CONFLICT DO NOTHING",
                params![
                    id,
                    template,
                    instance,
                    path.to_str().ok_or(UnsafeTarget)?,
                    version
                ],
            )?,
            ManagedMcpRecord::Update {
                id,
                previous,
                version,
            } => tx.execute(
                "UPDATE mcp_distributions SET version=?1 WHERE id=?2 AND version=?3
                 AND EXISTS(SELECT 1 FROM library_items WHERE id=library_item_id AND version=?1)",
                params![version, id, previous],
            )?,
            ManagedMcpRecord::Remove { id, previous } => tx.execute(
                "DELETE FROM mcp_distributions WHERE id=? AND version=?",
                params![id, previous],
            )?,
        };
        if rows != 1 {
            return Err(Conflict(before));
        }
    }
    let after = version(&new);
    #[cfg(windows)]
    let _document_directories = if document_id.is_some() {
        let parents: Vec<_> = t
            .path
            .ancestors()
            .skip(1)
            .filter(|path| path.has_root() && path.parent().is_some_and(Path::has_root))
            .collect();
        Some(
            parents
                .into_iter()
                .rev()
                .map(backup::open_pinned_directory)
                .collect::<io::Result<Vec<_>>>()
                .map_err(|_| UnsafeTarget)?,
        )
    } else {
        None
    };
    let dir = backup::root(&tx).map_err(|_| BackupFailed)?;
    let op: String = tx.query_row("SELECT hex(randomblob(16))", [], |r| r.get(0))?;
    let archive = file(&dir, &op)?;
    create(&archive, &old).map_err(|_| BackupFailed)?;
    load(&dir, &op, &before).map_err(|_| BackupFailed)?;
    let recovery = if let (Some(id), Some(document)) = (document_id, &previous_document) {
        let path = recovery_note(&dir, &op)?;
        let note = serde_json::to_string(&DocumentRecovery {
            binding: id.into(),
            path: document.text.path.clone(),
            version: before.clone(),
        })
        .map_err(|_| BackupFailed)?;
        if create(&path, &note).is_err() {
            fs::remove_file(&archive).map_err(|_| CleanupFailed(op.clone()))?;
            return Err(BackupFailed);
        }
        Some(path)
    } else {
        None
    };
    let temp = t.path.with_file_name(format!(".agentdeck-{op}.tmp"));
    let prepare = || -> Result<()> {
        if document_id.is_some() {
            documents::check_physical(&t.path).map_err(document_error)?;
        }
        create(&temp, &new).map_err(|_| ReplaceFailed)?;
        let current = if let (Some(id), Some(previous)) = (document_id, &previous_document) {
            let current = documents::writable(&tx, None, id).map_err(document_error)?;
            if current.path != t.path || current.identity != previous.identity {
                return Err(UnsafeTarget);
            }
            current.text.text
        } else {
            t.read()?
        };
        if current != old {
            return Err(Conflict(version(&current)));
        }
        replace(&temp, &t.path).map_err(|_| ReplaceFailed)
    };
    if let Err(err) = prepare() {
        if matches!(err, ReplaceFailed) && !matches!(t.read(),Ok(s) if s==old) {
            return Err(VerificationFailed {
                backup_id: op,
                current_version: t.read().ok().map(|s| version(&s)),
            });
        }
        if let Some(note) = &recovery {
            fs::remove_file(note).map_err(|_| CleanupFailed(op.clone()))?;
        }
        fs::remove_file(&archive).map_err(|_| CleanupFailed(op.clone()))?;
        if temp.try_exists().map_err(|_| ReplaceFailed)? {
            fs::remove_file(temp).map_err(|_| CleanupFailed(op))?;
        }
        return Err(err);
    }
    let mut replacement_identity = None;
    let read = if document_id.is_some() {
        documents::verify_replacement(&t.path)
            .map(|(identity, document)| {
                replacement_identity = Some(identity);
                document.text
            })
            .map_err(document_error)
    } else {
        t.read()
    };
    if !matches!(&read,Ok(s) if s==&new&&validate(s).is_ok()) {
        return Err(VerificationFailed {
            backup_id: op,
            current_version: read.ok().map(|s| version(&s)),
        });
    }
    let record = || -> Result<Vec<String>> {
        if let (Some(previous), Some(identity)) = (&previous_document, replacement_identity) {
            documents::follow_replacement(&tx, &t.path, &previous.identity, &identity)
                .map_err(document_error)?;
        }
        if let Change::Document {
            application: Some(application),
            ..
        } = change
            && application.linked
        {
            templates::record(&tx, id, application, &after).map_err(document_error)?;
        }
        tx.execute("INSERT INTO operations(id,target,locator,file_key,config,action,before_version,after_version) VALUES(?,?,?,?,?,?,?,?)",params![op,target,t.locator,t.key(),t.entry.is_some(),action,before,after])?;
        tx.execute("INSERT INTO backups VALUES(?)", [&op])?;
        let expired=tx.prepare("SELECT operation FROM backups JOIN operations o ON o.id=operation WHERE file_key=? ORDER BY o.rowid DESC LIMIT -1 OFFSET 10")?.query_map([t.key()],|r|r.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        for key in &expired {
            tx.execute("DELETE FROM backups WHERE operation=?", [key])?;
        }
        tx.commit()?;
        Ok(expired)
    };
    let expired = record().map_err(|_| IndexFailed(op.clone()))?;
    if let Some(note) = recovery {
        fs::remove_file(note).map_err(|_| CleanupFailed(op.clone()))?;
    }
    for key in expired {
        if let Err(e) = fs::remove_file(file(&dir, &key)?)
            && e.kind() != io::ErrorKind::NotFound
        {
            return Err(CleanupFailed(op));
        }
    }
    if document_id.is_some() {
        return Ok(op);
    }
    let mut refresh = || -> Result<()> {
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let agents = super::agents(&tx).map_err(|_| Database)?;
        // File identity changes on replacement. Follow the stable binding for preferences.
        let prior: Option<String> = tx
            .query_row(
                "SELECT skill FROM bindings WHERE data->>'target'=?",
                [t.path.to_str().ok_or(UnsafeTarget)?],
                |r| r.get(0),
            )
            .optional()?;
        write_snapshot(&tx, &agents, ScanMode::Refresh).map_err(|_| Database)?;
        if let Some(old_id) = prior {
            tx.execute(
                "INSERT OR REPLACE INTO preferences
             SELECT skill,favorite,authored FROM bindings JOIN preferences p ON p.id=?1
             WHERE bindings.data->>'target'=?2",
                params![old_id, t.path.to_str()],
            )?;
            tx.execute("DELETE FROM preferences WHERE id=? AND NOT EXISTS(SELECT 1 FROM skills WHERE id=?1 UNION ALL SELECT 1 FROM local_entries WHERE resource=?1)",[old_id])?;
        }
        tx.commit()?;
        Ok(())
    };
    refresh().map_err(|_| IndexFailed(op.clone()))?;
    if matches!(change, Change::Toggle(_)) {
        versions.insert(batch_key, after);
    }
    Ok(op)
}

#[cfg(test)]
mod tests;
