use super::{PAYLOAD_LIMIT, UpdateError, UpdateError::*, read};
use crate::resources::digest;
use serde::Serialize;
use specta::Type;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Serialize, Type)]
pub enum FixtureLayout {
    Installed,
    Portable,
}

impl FixtureLayout {
    pub fn from_env() -> Result<Option<Self>, UpdateError> {
        match std::env::var("AGENTDECK_TEST_UPDATE_LAYOUT") {
            Ok(value) if cfg!(windows) && value == "installed" => Ok(Some(Self::Installed)),
            Ok(value) if cfg!(windows) && value == "portable" => Ok(Some(Self::Portable)),
            Err(std::env::VarError::NotPresent) => Ok(None),
            _ => Err(FixtureUnavailable),
        }
    }

    pub fn directory(self) -> &'static str {
        match self {
            Self::Installed => "installed",
            Self::Portable => "portable",
        }
    }
}

#[derive(Clone, Debug, Serialize, Type)]
pub struct FixturePreview {
    pub layout: FixtureLayout,
    pub target: String,
    pub previous_sha256: String,
}

#[derive(Debug, Serialize, Type)]
pub struct FixtureReplacement {
    pub target: String,
    pub backup: String,
}

pub(super) struct Target {
    pub preview: FixturePreview,
    path: PathBuf,
    previous: Vec<u8>,
    #[cfg(windows)]
    _directories: [fs::File; 2],
}

#[cfg(windows)]
fn pin(path: &Path) -> Result<fs::File, UpdateError> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    let dir = fs::File::options()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|_| FixtureUnavailable)?;
    let meta = dir.metadata().map_err(|_| FixtureUnavailable)?;
    if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(FixtureUnavailable);
    }
    Ok(dir)
}

impl Target {
    pub fn open(root: &Path, layout: FixtureLayout) -> Result<Self, UpdateError> {
        crate::backup::check(root).map_err(|_| FixtureUnavailable)?;
        let dir = root.join(layout.directory());
        #[cfg(windows)]
        let directories = [pin(root)?, pin(&dir)?];
        #[cfg(not(windows))]
        crate::backup::check(&dir).map_err(|_| FixtureUnavailable)?;
        let path = dir.join("AgentDeck.exe");
        let previous = read(&path, PAYLOAD_LIMIT).map_err(|_| FixtureUnavailable)?;
        if previous.is_empty() {
            return Err(FixtureUnavailable);
        }
        Ok(Self {
            preview: FixturePreview {
                layout,
                target: format!("{}/AgentDeck.exe", layout.directory()),
                previous_sha256: digest(&previous),
            },
            path,
            previous,
            #[cfg(windows)]
            _directories: directories,
        })
    }

    pub fn replace(self, bytes: &[u8]) -> Result<FixtureReplacement, UpdateError> {
        let dir = self.path.parent().unwrap();
        let payload = super::write_verified(tempfile::NamedTempFile::new_in(dir), bytes)
            .map_err(|_| FixtureReplaceFailed)?;
        let mut backup = super::write_verified(
            tempfile::Builder::new()
                .prefix("before-update-")
                .suffix(".bin")
                .tempfile_in(dir),
            &self.previous,
        )
        .map_err(|_| FixtureReplaceFailed)?;
        let backup_name = format!(
            "{}/{}",
            self.preview.layout.directory(),
            backup.path().file_name().unwrap().to_str().unwrap()
        );
        if read(&self.path, PAYLOAD_LIMIT).map_err(|_| PreviewChanged)? != self.previous {
            return Err(PreviewChanged);
        }
        // Same-directory rename. A locked destination leaves the old file in place.
        // Preserve the flushed backup if the process exits immediately after publication.
        backup.disable_cleanup(true);
        if payload.persist(&self.path).is_err() {
            // Keep the recovery evidence if Windows cannot prove the old file is still present.
            if read(&self.path, PAYLOAD_LIMIT).is_ok_and(|old| old == self.previous) {
                backup.disable_cleanup(false);
                return Err(FixtureReplaceFailed);
            }
            return Err(FixtureRecoveryRequired {
                backup: backup_name,
            });
        }
        if !read(&self.path, PAYLOAD_LIMIT).is_ok_and(|installed| installed == bytes) {
            return Err(FixtureRecoveryRequired {
                backup: backup_name,
            });
        }
        Ok(FixtureReplacement {
            target: self.preview.target,
            backup: backup_name,
        })
    }
}
