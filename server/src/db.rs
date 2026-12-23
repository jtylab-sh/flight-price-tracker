use std::{
    fs::{File, TryLockError},
    path::Path,
    str::FromStr,
    time::Duration,
};

use sqlx::{
    Sqlite, Transaction,
    migrate::MigrateError,
    sqlite::{
        SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteSynchronous,
    },
};

use tracing::{info, warn};

use crate::{error::BoxError, safety_lists, telemetry::ALWAYS};

/// Opens the pool, creates the schema (`migrations/0001_schema.sql`) in a
/// new database and stores the bundled safety lists the database does not
/// have yet. Before 1.0 there is no upgrade path: a database made from
/// another version of the schema is refused, never changed or deleted.
pub async fn connect(url: &str) -> Result<SqlitePool, BoxError> {
    open(url, true).await
}

/// The same for a command that needs what a server stored: a mistyped
/// address is an error, not a new empty database.
pub async fn connect_existing(url: &str) -> Result<SqlitePool, BoxError> {
    open(url, false).await
}

async fn open(url: &str, create: bool) -> Result<SqlitePool, BoxError> {
    // The address of another database is not repeated: it can hold a password.
    let path = url.strip_prefix("sqlite:").unwrap_or(url);
    if path.trim_start_matches('/').is_empty() || path.contains("://") {
        return Err("DATABASE_URL must name a SQLite file, such as sqlite:///data/fpt.db".into());
    }
    let options = SqliteConnectOptions::from_str(url)?
        .create_if_missing(create)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));
    let file = options.get_filename().display().to_string();
    let new = !Path::new(&file).exists();
    let mut pool = SqlitePoolOptions::new();
    if url == "sqlite::memory:" {
        // For tests. Several connections would share a cache, whose locks
        // fail instead of waiting.
        pool = pool.max_connections(1);
    }
    let pool = pool
        .connect_with(options)
        .await
        .map_err(|error| format!("cannot open the database {file}: {error}"))?;
    match sqlx::migrate!().run(&pool).await {
        Err(MigrateError::VersionMissing(_) | MigrateError::VersionMismatch(_)) => {
            return Err(format!(
                "the database {file} was made by another version of the server, and \
                databases are not upgraded before 1.0: delete it (and its -wal and -shm \
                files), start the server again and run scripts/seed.ts"
            )
            .into());
        }
        result => result?,
    }
    safety_lists::seed(&pool).await?;
    if new {
        info!(file, "new database");
    }
    Ok(pool)
}

/// Keeps a second server off the database for as long as the returned file
/// is open: the two would ask the price sources twice and send every alert
/// twice. The system lets go of it when the process ends, however it ends.
/// It is a file beside the database, on which SQLite has locks of its own;
/// none for a database in memory. Only another server's lock is an error:
/// a file that cannot be opened, or a disk without locks, is a warning.
pub fn lock(db: &SqlitePool) -> Result<Option<File>, BoxError> {
    let options = db.connect_options();
    // Through links, as SQLite opens it: one database, one lock.
    let Ok(database) = options.get_filename().canonicalize() else {
        return Ok(None);
    };
    let database = database.display();
    let path = format!("{database}.lock");
    // Read only is enough to lock one that another user made, such as root.
    let locked = File::create(&path)
        .or_else(|_| File::open(&path))
        .map_err(TryLockError::Error)
        .and_then(|file| file.try_lock().map(|()| file));
    match locked {
        Ok(file) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Err(format!(
            "another server is running on the database {database}: stop it first, or give this \
            one a DATABASE_URL of its own"
        )
        .into()),
        Err(TryLockError::Error(error)) => {
            warn!(
                target: ALWAYS,
                path,
                error = %error,
                hint = "if another user made this file, stop every server and delete it",
                "cannot lock the database, run only one server on it"
            );
            Ok(None)
        }
    }
}

/// A transaction for writing what depends on what it reads: it takes the
/// write lock at its start, so nobody changes a row between the two.
pub async fn begin_write(db: &SqlitePool) -> Result<Transaction<'static, Sqlite>, sqlx::Error> {
    db.begin_with("BEGIN IMMEDIATE").await
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::testing::TempDb;

    async fn edit(url: &str, sql: &'static str) {
        let db = SqlitePool::connect(url).await.unwrap();
        sqlx::query(sql).execute(&db).await.unwrap();
        db.close().await;
    }

    #[tokio::test]
    async fn an_address_that_opens_no_database_is_named_and_makes_none() {
        // Built here: an address with a password in the source looks like a leak.
        let elsewhere = format!("postgres://ada:{}@host/fpt", "secret");
        for wrong in ["", "sqlite://", &elsewhere] {
            let error = connect(wrong).await.unwrap_err().to_string();
            assert!(error.contains("DATABASE_URL"), "{error}");
            assert!(!error.contains("secret"), "{error}");
        }
        let folder = connect("sqlite:///no/such/folder/fpt.db").await;
        let error = folder.unwrap_err().to_string();
        assert!(error.contains("/no/such/folder/fpt.db"), "{error}");

        // A command beside the server never makes a database.
        let file = TempDb::new("mistyped");
        let error = connect_existing(&file.url()).await.unwrap_err().to_string();
        assert!(error.contains(&file.0), "{error}");
        assert!(!std::fs::exists(&file.0).unwrap());
        connect(&file.url()).await.unwrap().close().await;
        connect_existing(&file.url()).await.unwrap().close().await;
    }

    #[tokio::test]
    async fn one_server_at_a_time_has_the_database() {
        let file = TempDb::new("lock");
        let db = connect(&file.url()).await.unwrap();
        let held = lock(&db).unwrap();
        assert!(held.is_some());
        // The same database by another name.
        let link = TempDb::new("lock-link");
        std::os::unix::fs::symlink(&file.0, &link.0).unwrap();
        for url in [file.url(), link.url()] {
            let second = connect(&url).await.unwrap();
            let error = lock(&second).unwrap_err().to_string();
            assert!(error.contains(&file.0), "{error}");
        }
        drop(held);
        assert!(lock(&db).unwrap().is_some());

        // A file this user cannot write, such as one a run as root left.
        let path = format!("{}.lock", file.0);
        let read_only = std::fs::Permissions::from_mode(0o444);
        std::fs::set_permissions(&path, read_only).unwrap();
        let held = lock(&db).unwrap();
        assert!(held.is_some());
        assert!(lock(&db).is_err());
        drop(held);
        // And one it cannot even open: the server starts without the lock.
        std::fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink("/nowhere/lock", &path).unwrap();
        assert!(lock(&db).unwrap().is_none());

        let memory = connect("sqlite::memory:").await.unwrap();
        assert!(lock(&memory).unwrap().is_none());
    }

    #[tokio::test]
    async fn a_database_from_another_schema_is_refused_and_kept() {
        let file = TempDb::new("schema");
        let url = file.url();
        connect(&url).await.unwrap().close().await;
        // The schema edited in place, then a database from 0.3.0 or older.
        for sql in [
            "UPDATE _sqlx_migrations SET checksum = x'00'",
            "UPDATE _sqlx_migrations SET version = 20261227120000",
        ] {
            edit(&url, sql).await;
            let error = connect(&url).await.unwrap_err().to_string();
            assert!(error.contains(&file.0), "{error}");
            assert!(error.contains("scripts/seed.ts"), "{error}");
            assert!(std::fs::exists(&file.0).unwrap());
        }
    }
}
