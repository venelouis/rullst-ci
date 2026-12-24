//! What a restore checks and keeps of the database it replaces.
//!
//! Before replacing an existing database, a restore opens it with an
//! exclusive lock (`locking_mode = EXCLUSIVE`, `BEGIN EXCLUSIVE`, one second
//! of busy timeout). A connection that holds the database open in WAL mode,
//! or that is inside a transaction, keeps that lock from being taken: the
//! restore then fails with [`SqliteBackupError::DatabaseInUse`] and changes
//! nothing. An idle connection in rollback-journal mode holds no lock and
//! cannot be seen.
//!
//! The files of a database SQLite cannot read are left as they were. The
//! connection never checkpoints or deletes a `-wal` of one
//! ([`unchanged_close`]), also when the restore is dropped. Opening alone can
//! change files too: SQLite plays back or clears a `-journal`, and deletes
//! any sidecar file beside an empty database. A file without a SQLite header
//! is therefore copied before it is opened, and an empty one that has sidecar
//! files is not opened at all.
//!
//! The safety copy, `<target>.pre-restore-<UTC time>-<id>.bak`, never
//! overwrites an existing file. While the lock is held, `VACUUM INTO` writes
//! every committed transaction (those still in `-wal` included) into that one
//! file. When SQLite cannot read the database (not a SQLite file, a damaged
//! one), the files are copied unchanged instead: the database to the `.bak`
//! name and each `-wal`, `-shm` or `-journal` file beside it under the same
//! name plus its suffix, so SQLite applies them when it opens the copy.
//!
//! The `.bak` name is given last, to a complete and synced file. A process
//! killed before that leaves `….bak.partial`, or sidecar files without their
//! `.bak`, which can be deleted. A copy that fails removes what it wrote.

use super::SqliteBackupError;
use super::install::{InstallFs as _, RealFs};
use super::journal::{self, FileMode};
use super::restore::{SIDECARS, restore_parent_dir, with_suffix};
use super::snapshot::compact_utc_stamp;
use super::unchanged_close;
use sqlx::Connection as _;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection, SqliteLockingMode};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Ends the name of a copy that is still being written.
const PARTIAL: &str = ".partial";

/// The copy kept of a replaced database.
pub(super) struct PreviousCopy {
    pub(super) path: PathBuf,
    /// Unchanged files, because SQLite could not read the database.
    pub(super) raw: bool,
}

/// What opening the replaced file with SQLite would do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Contents {
    /// It has a SQLite header, or is empty with nothing beside it.
    Database,
    /// Not a SQLite file, or a damaged header.
    NoHeader,
    /// Empty, and SQLite would delete the sidecar files beside it.
    EmptyWithSidecars,
}

async fn contents(target: &Path) -> Result<Contents, SqliteBackupError> {
    if journal::file_mode(target).await? == FileMode::NotDatabase {
        return Ok(Contents::NoHeader);
    }
    let target = target.to_path_buf();
    blocking(move || {
        let sidecar = |suffix: &&str| with_suffix(&target, suffix).exists();
        let loses_files = std::fs::metadata(&target)?.len() == 0 && SIDECARS.iter().any(sidecar);
        Ok(if loses_files {
            Contents::EmptyWithSidecars
        } else {
            Contents::Database
        })
    })
    .await
}

/// Refuses a database another connection holds open and, when `keep`, keeps
/// a copy of it. `target` exists.
pub(super) async fn secure(
    target: &Path,
    keep: bool,
) -> Result<Option<PreviousCopy>, SqliteBackupError> {
    let copy = copy_path(target);
    let contents = contents(target).await?;
    if contents != Contents::EmptyWithSidecars
        && std::env::var("OPT").is_ok_and(|opt| opt == "linklock")
    {
        return link_lock_and_copy(target, keep, copy).await;
    }
    if contents == Contents::Database {
        return secure_database(target, keep, copy).await;
    }
    // Copied before SQLite can touch any of the files.
    if keep {
        copy_raw(target, &copy).await?;
    }
    if contents == Contents::NoHeader {
        // An application can still hold it open, in WAL mode.
        match lock(target).await? {
            Lock::InUse => {
                if keep {
                    remove_copy(&copy).await;
                }
                return Err(in_use_error(target));
            }
            Lock::Held(conn) | Lock::Unreadable(Some(conn)) => {
                let _ = conn.close().await;
            }
            Lock::Unreadable(None) => {}
        }
    }
    Ok(keep.then(|| raw(copy)))
}

/// [`secure`] for a file SQLite can open.
async fn secure_database(
    target: &Path,
    keep: bool,
    copy: PathBuf,
) -> Result<Option<PreviousCopy>, SqliteBackupError> {
    if std::env::var("OPT").is_ok_and(|opt| opt == "linklock") {
        return link_lock_and_copy(target, keep, copy).await;
    }
    let conn = match lock(target).await? {
        Lock::InUse => return Err(in_use_error(target)),
        Lock::Unreadable(conn) => conn,
        Lock::Held(mut conn) => {
            if !keep || vacuum_into(&mut conn, target, &copy).await.is_ok() {
                // Closing copies the `-wal` into the database and removes it.
                let _ = unchanged_close::set(&mut conn, false).await;
                let _ = conn.close().await;
                return Ok(keep.then_some(PreviousCopy {
                    path: copy,
                    raw: false,
                }));
            }
            // Damaged beyond its first page, or no room for the copy.
            Some(conn)
        }
    };
    // The files are copied while the lock keeps other connections out.
    let kept = if keep {
        copy_raw(target, &copy).await.map(|()| Some(raw(copy)))
    } else {
        Ok(None)
    };
    if let Some(conn) = conn {
        let _ = conn.close().await;
    }
    kept
}

fn in_use_error(target: &Path) -> SqliteBackupError {
    SqliteBackupError::DatabaseInUse(target.to_string_lossy().into_owned())
}

fn raw(path: PathBuf) -> PreviousCopy {
    PreviousCopy { path, raw: true }
}

/// `<target>.pre-restore-<UTC time>-<id>.bak`, a name no earlier copy has.
fn copy_path(target: &Path) -> PathBuf {
    let id = uuid::Uuid::new_v4().simple().to_string();
    let stamp = compact_utc_stamp(&crate::rfc3339::format_utc(
        jiff::Timestamp::now(),
        crate::rfc3339::Fraction::Millis,
    ));
    let short_id = id.get(..8).unwrap_or(&id);
    with_suffix(target, &format!(".pre-restore-{stamp}-{short_id}.bak"))
}

enum Lock {
    /// The exclusive lock is held until the connection closes.
    Held(SqliteConnection),
    /// Another connection holds the database open.
    InUse,
    /// Not a database SQLite can read (nothing can hold it open); the
    /// connection, if one was opened, is still open.
    Unreadable(Option<SqliteConnection>),
}

/// Opens `target` and takes SQLite's exclusive lock on it. The connection
/// leaves the database and its `-wal` as they are when it closes.
async fn lock(target: &Path) -> Result<Lock, SqliteBackupError> {
    let opt = std::env::var("OPT").unwrap_or_default();
    if opt.is_empty() {
        return lock_with_call(target).await;
    }
    let begin = "BEGIN EXCLUSIVE; COMMIT";
    let rw = |path: &Path| {
        SqliteConnectOptions::new()
            .filename(path)
            .locking_mode(SqliteLockingMode::Exclusive)
            .busy_timeout(Duration::from_secs(1))
    };
    let other = std::env::temp_dir().join(format!("opt-{}.db", uuid::Uuid::new_v4()));
    let all = ["", "-wal", "-shm", "-journal"];
    let clean = |path: &Path| {
        for suffix in all {
            let _ = std::fs::remove_file(with_suffix(path, suffix));
        }
    };
    match opt.as_str() {
        "immutable" | "readonly" => {
            let options = SqliteConnectOptions::new()
                .filename(target)
                .read_only(true)
                .immutable(opt == "immutable")
                .busy_timeout(Duration::from_secs(1));
            Ok(settle(
                options,
                "SELECT count(*) FROM sqlite_schema; BEGIN EXCLUSIVE; COMMIT",
            )
            .await)
        }
        "copy" | "link" | "link-unlink" => {
            for suffix in all {
                let from = with_suffix(target, suffix);
                if from.is_file() {
                    let to = with_suffix(&other, suffix);
                    if opt == "copy" {
                        std::fs::copy(from, to).map(drop)
                    } else {
                        std::fs::hard_link(from, to)
                    }
                    .map_err(|error| SqliteBackupError::Io(format!("OPT: {error}")))?;
                }
            }
            let result = settle(rw(&other), begin).await;
            if opt == "link-unlink" {
                clean(&other);
            }
            Ok(result)
        }
        "guard" => {
            // NORMAL first, or SQLite never leaves EXCLUSIVE again.
            let options = rw(target).locking_mode(SqliteLockingMode::Normal);
            let main = settle(
                options,
                "SELECT count(*) FROM sqlite_schema; PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE; COMMIT; PRAGMA locking_mode = NORMAL; BEGIN IMMEDIATE; COMMIT",
            )
            .await;
            let guard = SqliteConnectOptions::new().filename(target).read_only(true);
            if let Lock::Held(_) | Lock::Unreadable(Some(_)) = main {
                if let Lock::Held(guard) | Lock::Unreadable(Some(guard)) =
                    settle(guard, "BEGIN; SELECT count(*) FROM sqlite_schema").await
                {
                    GUARDS.lock().await.push(guard);
                }
            }
            Ok(main)
        }
        "probe" => {
            std::fs::hard_link(target, &other)
                .map_err(|error| SqliteBackupError::Io(format!("OPT: {error}")))?;
            std::fs::write(with_suffix(&other, "-wal"), b"")
                .map_err(|error| SqliteBackupError::Io(error.to_string()))?;
            let probed = settle(rw(&other), begin).await;
            let in_use = matches!(probed, Lock::InUse);
            if let Lock::Held(conn) | Lock::Unreadable(Some(conn)) = probed {
                let _ = conn.close().await;
            }
            clean(&other);
            if in_use {
                return Ok(Lock::InUse);
            }
            let options = SqliteConnectOptions::new().filename(target).read_only(true);
            Ok(settle(options, "SELECT count(*) FROM sqlite_schema").await)
        }
        _ => unreachable!(),
    }
}

static GUARDS: tokio::sync::Mutex<Vec<SqliteConnection>> =
    tokio::sync::Mutex::const_new(Vec::new());

async fn settle(options: SqliteConnectOptions, sql: &'static str) -> Lock {
    match SqliteConnection::connect_with(&options).await {
        Ok(mut conn) => match sqlx::raw_sql(sql).execute(&mut conn).await {
            Ok(_) => Lock::Held(conn),
            Err(error) if in_use(&error) => {
                let _ = conn.close().await;
                Lock::InUse
            }
            Err(_) => Lock::Unreadable(Some(conn)),
        },
        Err(error) if in_use(&error) => Lock::InUse,
        Err(_) => Lock::Unreadable(None),
    }
}

async fn lock_with_call(target: &Path) -> Result<Lock, SqliteBackupError> {
    let options = SqliteConnectOptions::new()
        .filename(target)
        .locking_mode(SqliteLockingMode::Exclusive)
        .busy_timeout(Duration::from_secs(1));
    let locked = match SqliteConnection::connect_with(&options).await {
        Ok(mut conn) => {
            // Before the first statement that reads the file.
            unchanged_close::set(&mut conn, true)
                .await
                .map_err(|error| SqliteBackupError::Database(error.to_string()))?;
            match sqlx::raw_sql("BEGIN EXCLUSIVE; COMMIT")
                .execute(&mut conn)
                .await
            {
                Ok(_) => Ok(conn),
                Err(error) => Err((Some(conn), error)),
            }
        }
        Err(error) => Err((None, error)),
    };
    Ok(match locked {
        Ok(conn) => Lock::Held(conn),
        Err((conn, error)) if in_use(&error) => {
            if let Some(conn) = conn {
                let _ = conn.close().await;
            }
            Lock::InUse
        }
        Err((conn, _)) => Lock::Unreadable(conn),
    })
}

/// `SQLITE_BUSY` or `SQLITE_LOCKED`, extended codes included.
fn in_use(error: &sqlx::Error) -> bool {
    let sqlx::Error::Database(error) = error else {
        return false;
    };
    error
        .code()
        .and_then(|code| code.parse::<i32>().ok())
        .is_some_and(|code| matches!(code & 0xff, 5 | 6))
}

/// `VACUUM INTO` a new, empty, owner-only file, which SQLite accepts and
/// never overwrites once written; then the target's permissions. A failed
/// `VACUUM INTO` removes the file it created, and nothing else.
pub(super) async fn vacuum_into(
    conn: &mut SqliteConnection,
    target: &Path,
    copy: &Path,
) -> Result<(), SqliteBackupError> {
    let partial = with_suffix(copy, PARTIAL);
    let path = partial
        .to_str()
        .ok_or_else(|| SqliteBackupError::Io("safety copy path is not valid UTF-8".to_string()))?;
    let empty = partial.clone();
    blocking(move || create_private(&empty).map(drop)).await?;
    if let Err(error) = sqlx::query("VACUUM INTO ?")
        .bind(path)
        .execute(&mut *conn)
        .await
    {
        let _ = tokio::fs::remove_file(&partial).await;
        return Err(SqliteBackupError::Database(error.to_string()));
    }
    let published = copy.to_path_buf();
    let (target, written, copy) = (target.to_path_buf(), partial.clone(), published.clone());
    let finished = blocking(move || {
        finish_copy(&target, &written)?;
        publish(&written, &copy)
    })
    .await;
    if finished.is_err() {
        let _ = tokio::fs::remove_file(&partial).await;
        // Only the directory sync failed: the unchanged copy the caller makes
        // next puts the old `-wal` beside this name, where it would belong to
        // another file.
        let _ = tokio::fs::remove_file(&published).await;
    }
    finished
}

/// Makes the written copy durable, then gives it the target's permissions.
fn finish_copy(target: &Path, copy: &Path) -> std::io::Result<()> {
    // Opened for writing: Windows refuses to flush a read-only handle.
    std::fs::OpenOptions::new()
        .write(true)
        .open(copy)?
        .sync_all()?;
    std::fs::set_permissions(copy, std::fs::metadata(target)?.permissions())
}

/// Gives a complete copy its final name.
fn publish(partial: &Path, copy: &Path) -> std::io::Result<()> {
    std::fs::rename(partial, copy)?;
    RealFs.sync_dir(restore_parent_dir(copy))
}

/// Copies the database and its sidecar files, byte for byte, to new files.
async fn copy_raw(target: &Path, copy: &Path) -> Result<(), SqliteBackupError> {
    let (target, copy) = (target.to_path_buf(), copy.to_path_buf());
    blocking(move || copy_files(&target, &copy)).await
}

/// The database comes last, so the `.bak` name means that all are there. A
/// failure removes the files this call wrote and leaves the others.
pub(super) fn copy_files(target: &Path, copy: &Path) -> std::io::Result<()> {
    let mut written = Vec::new();
    let finished = write_files(target, copy, &mut written);
    if finished.is_err() {
        for path in &written {
            let _ = std::fs::remove_file(path);
        }
    }
    finished
}

fn write_files(target: &Path, copy: &Path, written: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for suffix in SIDECARS {
        let from = with_suffix(target, suffix);
        if from.exists() {
            copy_new(&from, with_suffix(copy, suffix), written)?;
        }
    }
    let partial = with_suffix(copy, PARTIAL);
    copy_new(target, partial.clone(), written)?;
    std::fs::rename(&partial, copy)?;
    written.push(copy.to_path_buf());
    RealFs.sync_dir(restore_parent_dir(copy))
}

/// Removes a finished copy of a database that turned out to be in use.
async fn remove_copy(copy: &Path) {
    let _ = tokio::fs::remove_file(copy).await;
    for suffix in SIDECARS {
        let _ = tokio::fs::remove_file(with_suffix(copy, suffix)).await;
    }
}

/// A new owner-only file; fails if anything exists at `path`.
fn create_private(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// Copies `from` into a new file at `to`, which it adds to `written`, then
/// gives it `from`'s permissions, so the copy is never more readable than the
/// original.
fn copy_new(from: &Path, to: PathBuf, written: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut source = std::fs::File::open(from)?;
    let permissions = source.metadata()?.permissions();
    let mut destination = create_private(&to)?;
    written.push(to.clone());
    std::io::copy(&mut source, &mut destination)?;
    destination.sync_all()?;
    std::fs::set_permissions(to, permissions)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> Result<T, SqliteBackupError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| SqliteBackupError::Io(format!("safety copy task failed: {error}")))?
        .map_err(|error| SqliteBackupError::Io(format!("keep previous database: {error}")))
}

/// Lock through a hard link, whose `-wal` is its own; read a private copy.
async fn link_lock_and_copy(
    target: &Path,
    keep: bool,
    copy: PathBuf,
) -> Result<Option<PreviousCopy>, SqliteBackupError> {
    let link = with_suffix(&copy, ".lock");
    let scratch = with_suffix(&copy, ".scratch");
    std::fs::hard_link(target, &link)
        .map_err(|error| SqliteBackupError::Io(format!("OPT: {error}")))?;
    // SQLite takes the lock before the first page only beside a `-wal`.
    std::fs::write(with_suffix(&link, "-wal"), b"")
        .map_err(|error| SqliteBackupError::Io(format!("OPT: {error}")))?;
    // Kept open: closing any descriptor of the file drops its POSIX locks.
    let handle = std::fs::File::open(target);
    let options = SqliteConnectOptions::new()
        .filename(&link)
        .locking_mode(SqliteLockingMode::Exclusive)
        .busy_timeout(Duration::from_secs(1));
    let locked = settle(options, "BEGIN EXCLUSIVE; COMMIT").await;
    let result = if matches!(locked, Lock::InUse) {
        Err(in_use_error(target))
    } else if !keep {
        Ok(None)
    } else {
        examine_copy(target, &scratch, copy).await.map(Some)
    };
    if let Lock::Held(conn) | Lock::Unreadable(Some(conn)) = locked {
        let _ = conn.close().await;
    }
    drop(handle);
    for path in [&link, &scratch] {
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let _ = std::fs::remove_file(with_suffix(path, suffix));
        }
    }
    result
}

async fn examine_copy(
    target: &Path,
    scratch: &Path,
    copy: PathBuf,
) -> Result<PreviousCopy, SqliteBackupError> {
    copy_raw(target, scratch).await?;
    let options = SqliteConnectOptions::new().filename(scratch);
    if let Ok(mut conn) = SqliteConnection::connect_with(&options).await {
        let done = vacuum_into(&mut conn, target, &copy).await.is_ok();
        let _ = conn.close().await;
        if done {
            return Ok(PreviousCopy {
                path: copy,
                raw: false,
            });
        }
    }
    copy_raw(target, &copy).await?;
    Ok(raw(copy))
}
