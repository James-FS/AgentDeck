use super::{
    Content, ContentAction, ContentEntry, Destination, Result, check, document, exists, identity,
};
use crate::{datapackage::PackageError::*, library};
use rusqlite::{Connection, params};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

struct Entry {
    index: usize,
    identity: String,
    published: bool,
}

pub struct Restoration {
    root: PathBuf,
    stage_guard: fs::File,
    stage: tempfile::TempDir,
    entries: Vec<Entry>,
    _root_guard: fs::File,
}

#[cfg(windows)]
pub(super) fn pin_directory(path: &Path) -> Result<fs::File> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::*;
    check(path)?;
    let guard = fs::File::options()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?;
    let metadata = guard.metadata()?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(UnsafeEntry);
    }
    Ok(guard)
}

#[cfg(not(windows))]
pub(super) fn pin_directory(_: &Path) -> Result<fs::File> {
    Err(UnsafeEntry)
}

#[cfg(windows)]
fn move_new(from: &Path, to: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let from: Vec<_> = from.as_os_str().encode_wide().chain([0]).collect();
    let to: Vec<_> = to.as_os_str().encode_wide().chain([0]).collect();
    // Synchronous rename on the same volume, with replacement and copying disabled.
    let ok = unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) };
    if ok == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn move_new(_: &Path, _: &Path) -> Result<()> {
    Err(UnsafeEntry)
}

fn verify(path: &Path, content: &Content, expected: &str) -> Result<()> {
    check(path)?;
    if identity(path)? != expected {
        return Err(VerificationFailed);
    }
    // Check only expected documents. Never read unexpected files or descend into directories.
    let count = fs::read_dir(path)?
        .take(content.files.len() + 1)
        .try_fold(0, |count, entry| entry.map(|_| count + 1))?;
    if count != content.files.len() {
        return Err(VerificationFailed);
    }
    for f in &content.files {
        if document(path, &f.info.path)?.is_none_or(|actual| actual.info.sha256 != f.info.sha256) {
            return Err(VerificationFailed);
        }
    }
    Ok(())
}

impl Restoration {
    pub fn prepare(
        db: &Connection,
        destination: &Destination,
        items: &[Content],
        preview: &[ContentEntry],
    ) -> Result<Self> {
        let root = &destination.path;
        if destination.identity.is_none() {
            if exists(root)? {
                return Err(PreviewChanged);
            }
            check(root.parent().ok_or(UnsafeEntry)?)?;
            fs::create_dir(root)?;
        }
        let guard = pin_directory(root)?;
        #[cfg(windows)]
        if let Some(expected) = &destination.identity
            && library::file_id(&guard)? != *expected
        {
            return Err(PreviewChanged);
        }
        let stage = tempfile::Builder::new()
            .prefix(".package-import-")
            .tempdir_in(root)?;
        crate::backup::protect(stage.path())?;
        let stage_guard = pin_directory(stage.path())?;
        let mut entries = Vec::new();
        for (index, (item, entry)) in items.iter().zip(preview).enumerate() {
            if entry.action != ContentAction::Add {
                continue;
            }
            let path = stage.path().join(&item.id);
            fs::create_dir(&path)?;
            let _item_guard = pin_directory(&path)?;
            let key = identity(&path)?;
            for f in &item.files {
                let mut file = fs::File::create_new(path.join(&f.info.path))?;
                file.write_all(f.text.as_bytes())?;
                file.sync_all()?;
            }
            verify(&path, item, &key)?;
            let version = library::tree(&path, None, false)?;
            db.execute(
                "INSERT INTO library_items(id,kind,name,relative_path,origin,version,identity)
                 VALUES(?1,?2,?3,?1,'LocalCopy',?4,?5)",
                params![item.id, item.kind.label(), item.name, version, key],
            )?;
            let stored = library::item(db, &item.id)?;
            if stored.name != item.name
                || stored.kind != item.kind.label()
                || stored.origin != "LocalCopy"
                || stored.identity != key
                || stored.version != version
            {
                return Err(VerificationFailed);
            }
            entries.push(Entry {
                index,
                identity: key,
                published: false,
            });
        }
        Ok(Self {
            root: root.clone(),
            stage_guard,
            stage,
            entries,
            _root_guard: guard,
        })
    }

    pub fn publish(&mut self, items: &[Content]) -> Result<()> {
        for entry in &mut self.entries {
            let item = &items[entry.index];
            let target = self.root.join(&item.id);
            if exists(&target)? {
                return Err(PreviewChanged);
            }
            let from = self.stage.path().join(&item.id);
            verify(&from, item, &entry.identity)?;
            move_new(&from, &target)?;
            entry.published = true;
        }
        Ok(())
    }

    pub fn verify_published(&self, items: &[Content]) -> Result<()> {
        for entry in &self.entries {
            let item = &items[entry.index];
            verify(&self.root.join(&item.id), item, &entry.identity)?;
        }
        Ok(())
    }

    pub fn abort(self, items: &[Content]) -> std::result::Result<(), String> {
        let folder = self
            .stage
            .path()
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        for entry in self.entries.iter().rev().filter(|entry| entry.published) {
            let item = &items[entry.index];
            let target = self.root.join(&item.id);
            let staged = self.stage.path().join(&item.id);
            // Move only the verified directory back to the owned staging area.
            // If a concurrent change is observed, retain the stage for recovery.
            if verify(&target, item, &entry.identity)
                .and_then(|()| move_new(&target, &staged))
                .and_then(|()| verify(&staged, item, &entry.identity))
                .is_err()
            {
                let _retained = self.stage.keep();
                return Err(folder);
            }
        }
        drop(self.stage_guard);
        self.stage.close().map_err(|_| folder)
    }

    pub fn finish(self) -> std::result::Result<u32, String> {
        drop(self.stage_guard);
        let stage = self.stage.keep();
        // A successful import leaves an empty staging directory.
        fs::remove_dir(&stage)
            .map_err(|_| stage.file_name().unwrap().to_str().unwrap().to_owned())?;
        Ok(self.entries.len() as u32)
    }
}
