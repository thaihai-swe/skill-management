use chrono::Utc;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

struct LoggerState {
    enabled: bool,
    log_file: Option<PathBuf>,
}

static LOGGER: OnceLock<Mutex<LoggerState>> = OnceLock::new();

/// Initialize optional file-based diagnostic logging (`~/.cache/asm/asm.log`).
pub fn init(cache_dir: &Path, verbose: bool) {
    let env_enabled = std::env::var("ASM_LOG")
        .map(|v| !v.trim().is_empty() && v != "0" && v != "false")
        .unwrap_or(false);
    let enabled = verbose || env_enabled;
    let log_file = if enabled {
        let _ = fs::create_dir_all(cache_dir);
        Some(cache_dir.join("asm.log"))
    } else {
        None
    };

    let _ = LOGGER.set(Mutex::new(LoggerState { enabled, log_file }));
    if enabled {
        info("asm diagnostic logger initialized");
    }
}

pub fn info(msg: &str) {
    write_line("INFO", msg);
}

pub fn warn(msg: &str) {
    write_line("WARN", msg);
}

pub fn error(msg: &str) {
    write_line("ERROR", msg);
}

fn write_line(level: &str, msg: &str) {
    let Some(lock) = LOGGER.get() else {
        return;
    };
    let Ok(guard) = lock.lock() else {
        return;
    };
    if !guard.enabled {
        return;
    }
    let Some(path) = &guard.log_file else {
        return;
    };
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let ts = Utc::now().to_rfc3339();
        let _ = writeln!(f, "[{ts}] {level}: {msg}");
    }
}
