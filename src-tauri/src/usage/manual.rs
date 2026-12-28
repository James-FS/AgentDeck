//! User-selected sources are read once. Only metadata and file cursors persist.
use super::{collect::RefreshUsage, *};
use crate::backup;
use std::{
    fs,
    io::{BufRead, Read},
    path::{Path, PathBuf},
};

#[derive(Deserialize, Type, Clone, Copy)]
pub enum LocalUsageSource {
    KimiCode,
    GeminiCli,
    OpenCode,
}

impl LocalUsageSource {
    pub fn id(self) -> &'static str {
        match self {
            Self::KimiCode => kimi::SOURCE,
            Self::GeminiCli => gemini::SOURCE,
            Self::OpenCode => opencode::SOURCE,
        }
    }
    pub fn import(self, db: &mut Connection, root: &Path) -> UsageResult<RefreshUsage> {
        #[cfg(windows)]
        {
            use std::path::{Component, Prefix};
            if !matches!(root.components().next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)))
            {
                return Err(UsageError::ReadFailed);
            }
        }
        backup::check(root)?;
        let report = match self {
            Self::KimiCode => kimi::import(db, root),
            Self::GeminiCli => gemini::import(db, root),
            Self::OpenCode => opencode::import(db, root),
        }?;
        if report.scanned_files == 0
            && report.unreadable_sessions == 0
            && report.unsafe_entries == 0
            && report.unsupported_files == 0
        {
            return Err(UsageError::NoSessions);
        }
        Ok(report)
    }
}

pub(super) fn next_line(reader: &mut impl BufRead, line: &mut Vec<u8>) -> UsageResult<bool> {
    const LIMIT: usize = 8 * 1024 * 1024;
    line.clear();
    if reader.take(LIMIT as u64 + 1).read_until(b'\n', line)? == 0 {
        return Ok(false);
    }
    if line.len() > LIMIT || !line.ends_with(b"\n") {
        return Err(UsageError::InvalidRecord);
    }
    Ok(true)
}

pub(super) fn directories(parent: &Path, report: &mut RefreshUsage) -> UsageResult<Vec<PathBuf>> {
    backup::check(parent)?;
    let mut dirs = Vec::new();
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        let path = entry.path();
        if backup::check(&path).is_err() {
            report.unsafe_entries += 1;
        } else if entry.file_type()?.is_dir() {
            dirs.push(path);
        }
    }
    Ok(dirs)
}
