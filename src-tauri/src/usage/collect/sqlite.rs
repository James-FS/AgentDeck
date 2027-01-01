//! Keep the database and sidecars pinned while a read transaction is open.
use super::*;
use rusqlite::OpenFlags;

pub(super) fn with_file<T>(
    path: &Path,
    scan: impl FnOnce(&mut File, bool) -> UsageResult<T>,
) -> UsageResult<T> {
    let sidecar = |suffix: &str| {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        PathBuf::from(name)
    };
    let wal = sidecar("-wal");
    let shm = sidecar("-shm");
    if sidecar("-journal").try_exists()? {
        return Err(UsageError::ActiveDatabase);
    }
    let live = wal.try_exists()?;
    if live != shm.try_exists()? {
        return Err(UsageError::ActiveDatabase);
    }
    let open = |path: &Path| -> UsageResult<File> {
        backup::check(path)?;
        let mut options = File::options();
        options.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // Pin the names while SQLite opens them. A closed snapshot must
            // exclude writers, while active WAL readers share with the client.
            options.share_mode(if live { 3 } else { 1 });
        }
        let file = options.open(path)?;
        if !single_link(&file)? || !file.metadata()?.is_file() {
            return Err(UsageError::ReadFailed);
        }
        Ok(file)
    };
    let mut file = open(path)?;
    let _sidecars = if live {
        Some((open(&wal)?, open(&shm)?))
    } else {
        None
    };
    if !live && (wal.try_exists()? || shm.try_exists()? || sidecar("-journal").try_exists()?) {
        return Err(UsageError::ActiveDatabase);
    }

    scan(&mut file, live)
}

pub(super) fn read<T>(
    path: &Path,
    live: bool,
    decode: impl FnOnce(&Connection) -> UsageResult<T>,
) -> UsageResult<T> {
    let mut url = tauri::Url::from_file_path(path).map_err(|_| UsageError::ReadFailed)?;
    url.set_query(Some(if live {
        "mode=ro"
    } else {
        "mode=ro&immutable=1"
    }));
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NOFOLLOW
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let source =
        Connection::open_with_flags(url.as_str(), flags).map_err(|_| UsageError::ReadFailed)?;
    source
        .execute_batch(
            "PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;
                                PRAGMA temp_store=MEMORY; BEGIN;",
        )
        .map_err(|_| UsageError::ReadFailed)?;
    decode(&source).map_err(|error| match error {
        UsageError::Database => UsageError::ReadFailed,
        other => other,
    })
}
