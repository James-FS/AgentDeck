use super::*;
use crate::agents::zcode::{Position, SOURCE, read};

#[cfg(test)]
mod tests;

pub(super) fn collect(
    db: &mut Connection,
    path: &Path,
    full: bool,
    report: &mut RefreshUsage,
) -> UsageResult<()> {
    if !path.try_exists()? {
        return Ok(());
    }
    if backup::check(path).is_err() {
        report.unsafe_entries += 1;
        return Ok(());
    }
    let result = sqlite::with_file(path, |file, live| {
        let file_id = physical(file)?;
        let (previous, revision) = db
            .query_row(
                "SELECT byte_offset,checkpoint,revision FROM usage_cursors
                 WHERE file_id=? AND source_key=?",
                params![file_id, SOURCE],
                |row| {
                    let position = Position {
                        row: row.get(0)?,
                        identity: row.get(1)?,
                    };
                    Ok((position, row.get::<_, i64>(2)?))
                },
            )
            .optional()?
            .unwrap_or_default();
        let batch = sqlite::read(path, live, |source| read(source, &previous, full))?;
        report.skipped_lines += batch.skipped;
        if !batch.restart && previous == batch.end && batch.records.is_empty() {
            return Ok(None);
        }
        // SQLite has no append-only byte offset. Store the last settled rowid
        // and its ID digest together with the records in the same transaction.
        let cursor = CursorUpdate {
            file_id,
            byte_offset: batch.end.row,
            checkpoint: batch.end.identity,
            last_size: file.metadata()?.len(),
            last_mtime: 0,
            generation: 0,
            restart: batch.restart,
            revision,
        };
        commit_scan(
            db,
            Source {
                source_key: SOURCE,
                instance_id: SOURCE,
            },
            cursor,
            batch.records,
            vec![],
            None,
        )
        .map(Some)
    });
    match result {
        Ok(batch) => {
            report.scanned_files += 1;
            if let Some(batch) = batch {
                report.inserted += batch.inserted as u32;
                report.existing_records_changed |= batch.existing_records_changed;
            }
        }
        Err(UsageError::UnsupportedLayout) => report.unsupported_files += 1,
        Err(UsageError::InvalidRecord | UsageError::ReadFailed | UsageError::ActiveDatabase) => {
            report.unreadable_sessions += 1
        }
        Err(error) => return Err(error),
    }
    Ok(())
}
