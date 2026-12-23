//! What the real program prints when it starts, at a `LOG_LEVEL` that hides
//! everything else.

#[cfg(test)]
mod printed {
    use std::{
        fs::{self, File},
        os::unix::fs::symlink,
        path::{Path, PathBuf},
        process::Command,
        thread::sleep,
        time::{Duration, Instant},
    };

    /// An empty folder of the test's own.
    fn folder(name: &str) -> PathBuf {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// What a server with these settings prints until `last` is in it, or
    /// until it ends by itself.
    fn printed(folder: &Path, database: &str, level: &str, last: &str) -> String {
        let log = folder.join("log");
        let mut server = Command::new(env!("CARGO_BIN_EXE_fpt"))
            .env_clear()
            .env("PORT", "0")
            .env("DATABASE_URL", format!("sqlite://{database}"))
            .env("LOG_LEVEL", level)
            .env("LOG_FORMAT", "json")
            .env("SAFETY_LIST_REFRESH_DAYS", "0")
            .stderr(File::create(&log).unwrap())
            .spawn()
            .unwrap();
        let started = Instant::now();
        loop {
            let ended = server.try_wait().unwrap().is_some();
            let text = fs::read_to_string(&log).unwrap();
            if ended || text.contains(last) || started.elapsed() > Duration::from_secs(60) {
                let _ = server.kill();
                server.wait().unwrap();
                return text;
            }
            sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn the_setup_code_and_the_lock_warning_with_the_log_off() {
        let folder = folder("log-off");
        let database = folder.join("fpt.db");
        let database = database.to_str().unwrap();
        // A lock file that cannot be opened.
        symlink("/nowhere/lock", format!("{database}.lock")).unwrap();
        let text = printed(&folder, database, "off", "setup_code");
        assert!(text.contains("setup_code"), "{text}");
        assert!(text.contains("cannot lock the database"), "{text}");
    }

    #[test]
    fn why_the_server_ends_with_the_log_off() {
        let text = printed(&folder("ends"), "/nowhere/fpt.db", "off", "no such line");
        assert!(text.contains("exiting"), "{text}");
        assert!(text.contains("/nowhere/fpt.db"), "{text}");
    }

    #[test]
    fn a_level_that_is_not_understood() {
        let text = printed(&folder("level"), "/nowhere/fpt.db", "loud", "no such line");
        assert!(text.contains("LOG_LEVEL not understood"), "{text}");
        assert!(text.contains("loud"), "{text}");
    }
}
