use super::*;
use crate::{agents::workbuddy, quota};

#[cfg(test)]
mod tests;

pub(super) fn collect(
    db: &mut Connection,
    id: &str,
    root: &Path,
    full: bool,
    dirty: Option<&BTreeSet<PathBuf>>,
    report: &mut RefreshUsage,
) -> UsageResult<()> {
    if dirty.is_some_and(|paths| !paths.iter().any(|p| p.starts_with(root))) {
        return Ok(());
    }
    let projects = root.join("projects");
    let ledger = root.join("workbuddy.db");
    if dirty.is_none_or(|paths| paths.contains(&ledger)) {
        let charges = if ledger.try_exists()? {
            sqlite::with_file(&ledger, |_, live| {
                sqlite::read(&ledger, live, workbuddy::credits)
            })
        } else {
            Ok(None)
        };
        let changed = match charges {
            Ok(amount) => quota::update_local_charges(db, id, amount),
            Err(UsageError::UnsupportedLayout) => {
                report.unsupported_files += 1;
                quota::expire_local_charges(db, id)
            }
            Err(
                UsageError::ReadFailed | UsageError::InvalidRecord | UsageError::ActiveDatabase,
            ) => {
                report.unreadable_sessions += 1;
                quota::expire_local_charges(db, id)
            }
            Err(error) => return Err(error),
        }
        .map_err(|_| UsageError::Database)?;
        report.quota_updates += u32::from(changed);
    }

    let mut pending = match dirty {
        Some(paths) => paths
            .iter()
            .filter(|p| p.starts_with(&projects))
            .cloned()
            .collect(),
        None => vec![projects],
    };
    while let Some(path) = pending.pop() {
        if !path.try_exists()? {
            continue;
        }
        if backup::check(&path).is_err() {
            report.unsafe_entries += 1;
            continue;
        }
        if path.is_dir() {
            for entry in fs::read_dir(&path)? {
                let entry = entry?;
                if entry.file_type()?.is_dir()
                    || entry.path().extension().is_some_and(|ext| ext == "jsonl")
                {
                    pending.push(entry.path());
                }
            }
        } else if path.extension().is_some_and(|ext| ext == "jsonl") {
            let mut file = match File::open(&path) {
                Ok(file) => file,
                Err(_) => {
                    report.unreadable_sessions += 1;
                    continue;
                }
            };
            if !single_link(&file)? {
                report.unsafe_entries += 1;
                continue;
            }
            let source = Source {
                source_key: id,
                instance_id: id,
            };
            let result = scan_mode(db, source, &mut file, full, false, |_, _| {
                let skipped = &mut report.skipped_lines;
                Ok(move |_, line: &[u8]| {
                    let record = match workbuddy::parse(line) {
                        Ok(record) => record,
                        Err(UsageError::InvalidRecord) => {
                            *skipped += 1;
                            None
                        }
                        Err(error) => return Err(error),
                    };
                    Ok(DecodedLine {
                        record,
                        ..Default::default()
                    })
                })
            })?;
            report.scanned_files += 1;
            report.inserted += result.inserted as u32;
            report.existing_records_changed |= result.existing_records_changed;
        }
    }
    Ok(())
}
