use std::{str::FromStr, time::Duration};

use sqlx::{
    Sqlite, Transaction,
    migrate::MigrateError,
    sqlite::{
        SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteSynchronous,
    },
};

use crate::{error::BoxError, safety_lists};

/// Opens the pool, creates the schema (`migrations/0001_schema.sql`) in a
/// new database and stores the bundled safety lists the database does not
/// have yet. Before 1.0 there is no upgrade path: a database made from
/// another version of the schema is refused, never changed or deleted.
pub async fn connect(url: &str) -> Result<SqlitePool, BoxError> {
    let options = SqliteConnectOptions::from_str(url)?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));
    let file = options.get_filename().display().to_string();
    let mut pool = SqlitePoolOptions::new();
    if url == "sqlite::memory:" {
        // For tests. Several connections would share a cache, whose locks
        // fail instead of waiting.
        pool = pool.max_connections(1);
    }
    let pool = pool.connect_with(options).await?;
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
    Ok(pool)
}

/// A transaction for writing what depends on what it reads: it takes the
/// write lock at its start, so nobody changes a row between the two.
pub async fn begin_write(db: &SqlitePool) -> Result<Transaction<'static, Sqlite>, sqlx::Error> {
    db.begin_with("BEGIN IMMEDIATE").await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDb;

    async fn edit(url: &str, sql: &'static str) {
        let db = SqlitePool::connect(url).await.unwrap();
        sqlx::query(sql).execute(&db).await.unwrap();
        db.close().await;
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
