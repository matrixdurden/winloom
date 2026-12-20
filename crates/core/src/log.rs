//! Günlük: `<veri>/winloom.log`. Bir megabaytı geçince eskisi `winloom.old.log` olur.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

struct Log {
    path: PathBuf,
    file: Option<File>,
    size: u64,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);
const LIMIT: u64 = 1_000_000;

pub fn init(dir: &Path) {
    let path = dir.join("winloom.log");
    let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let file = OpenOptions::new().create(true).append(true).open(&path).ok();
    *LOG.lock().unwrap() = Some(Log { path, file, size });
}

pub fn write(text: &str) {
    let mut guard = LOG.lock().unwrap_or_else(|e| e.into_inner());
    let Some(log) = guard.as_mut() else {
        eprintln!("{text}");
        return;
    };
    if log.size > LIMIT {
        log.file = None;
        let _ = fs::rename(&log.path, log.path.with_file_name("winloom.old.log"));
        log.file = OpenOptions::new().create(true).append(true).open(&log.path).ok();
        log.size = 0;
    }
    let line = format!("{} {text}\n", crate::time::Local::now().stamp());
    if let Some(f) = log.file.as_mut() {
        let _ = f.write_all(line.as_bytes());
        log.size += line.len() as u64;
    }
}

/// Son `n` satır.
pub fn tail(n: usize) -> Vec<String> {
    let path = LOG.lock().unwrap().as_ref().map(|l| l.path.clone());
    let text = path.and_then(|p| fs::read(p).ok()).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].iter().map(|l| l.to_string()).collect()
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => { $crate::log::write(&format!($($arg)*)) };
}
