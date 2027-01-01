use super::*;
use crate::agents::antigravity::{SOURCE, read};
use uuid::Uuid;

#[cfg(test)]
mod tests;

pub(super) fn collect(
    db: &mut Connection,
    dirs: [PathBuf; 2],
    full: bool,
    dirty: Option<&BTreeSet<PathBuf>>,
    report: &mut RefreshUsage,
) -> UsageResult<()> {
    let [desktop, cli] = dirs;
    for (dir, semantics) in [
        (desktop, TokenSemantics::AntigravityDesktopSplit),
        (cli, TokenSemantics::AntigravityCliSplit),
    ] {
        if dirty.is_some_and(|paths| !paths.iter().any(|p| p.parent() == Some(&dir))) {
            continue;
        }
        if !dir.try_exists()? {
            continue;
        }
        if backup::check(&dir).is_err() {
            report.unsafe_entries += 1;
            continue;
        }
        if let Some(paths) = dirty {
            for path in paths.iter().filter(|p| p.parent() == Some(&dir)) {
                if path.try_exists()? {
                    collect_one(db, path, semantics, true, report)?;
                }
            }
        } else {
            for entry in fs::read_dir(dir)? {
                let path = entry?.path();
                if path.extension().is_some_and(|e| e == "db") {
                    collect_one(db, &path, semantics, full, report)?;
                }
            }
        }
    }
    Ok(())
}

fn collect_one(
    db: &mut Connection,
    path: &Path,
    semantics: TokenSemantics,
    force: bool,
    report: &mut RefreshUsage,
) -> UsageResult<()> {
    let Some(session) = path
        .file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| Uuid::try_parse(s).ok())
    else {
        report.unsupported_files += 1;
        return Ok(());
    };
    match scan(db, path, session, semantics, force, report) {
        Ok(result) => {
            report.scanned_files += 1;
            report.inserted += result.inserted as u32;
            report.existing_records_changed |= result.existing_records_changed;
        }
        Err(UsageError::UnsupportedLayout) => report.unsupported_files += 1,
        Err(UsageError::ReadFailed | UsageError::InvalidRecord | UsageError::ActiveDatabase) => {
            report.unreadable_sessions += 1
        }
        Err(error) => return Err(error),
    }
    Ok(())
}

fn scan(
    db: &mut Connection,
    path: &Path,
    session: Uuid,
    semantics: TokenSemantics,
    force: bool,
    report: &mut RefreshUsage,
) -> UsageResult<ScanResult> {
    sqlite::with_file(path, |file, live| {
        // A WAL commit need not change the main file. Re-read that conversation's
        // metadata in one SQLite snapshot; the shared record key deduplicates both roots.
        scan_file(
            db,
            Source {
                source_key: SOURCE,
                instance_id: SOURCE,
            },
            file,
            force || live,
            false,
            |_, _, size| {
                let records = sqlite::read(path, live, |source| {
                    read(source, session, semantics, &mut report.skipped_lines)
                })?;
                Ok(ReadBatch {
                    end: size,
                    records,
                    turns: Vec::new(),
                    quota: None,
                })
            },
        )
    })
}
