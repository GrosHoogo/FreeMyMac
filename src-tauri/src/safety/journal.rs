//! Journal des actions : un fichier JSONL en ajout seul.

use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;

use crate::model::JournalEntry;

pub struct Journal {
    path: PathBuf,
    lock: Mutex<()>,
}

impl Journal {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into(), lock: Mutex::new(()) }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn append(&self, entry: &JournalEntry) -> io::Result<()> {
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut f = OpenOptions::new().create(true).append(true).open(&self.path)?;
        let line = serde_json::to_string(entry).map_err(io::Error::other)?;
        writeln!(f, "{line}")?;
        f.sync_data()
    }

    /// Raccourci pour une entrée hors plan (réglages, démarrage…).
    pub fn record(
        &self,
        dry_run: bool,
        action: &str,
        target: Option<&str>,
        status: &str,
        message: Option<String>,
    ) -> io::Result<()> {
        self.append(&JournalEntry {
            at: Utc::now(),
            dry_run,
            plan_id: None,
            action: action.into(),
            target: target.map(Into::into),
            status: status.into(),
            message,
        })
    }

    /// Les `limit` dernières entrées, de la plus récente à la plus ancienne.
    /// Les lignes illisibles sont ignorées plutôt que de bloquer la lecture.
    pub fn read_recent(&self, limit: usize) -> io::Result<Vec<JournalEntry>> {
        let f = match fs::File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut all: Vec<JournalEntry> = BufReader::new(f)
            .lines()
            .map_while(Result::ok)
            .filter_map(|l| serde_json::from_str(&l).ok())
            .collect();
        all.reverse();
        all.truncate(limit);
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_then_read_most_recent_first() {
        let tmp = tempfile::tempdir().unwrap();
        let j = Journal::new(tmp.path().join("sub/journal.jsonl"));
        assert!(j.read_recent(10).unwrap().is_empty());
        for i in 0..5 {
            j.record(true, &format!("a{i}"), None, "ok", None).unwrap();
        }
        let r = j.read_recent(3).unwrap();
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].action, "a4");
        assert_eq!(r[2].action, "a2");
    }

    #[test]
    fn skips_corrupted_lines() {
        let tmp = tempfile::tempdir().unwrap();
        let j = Journal::new(tmp.path().join("journal.jsonl"));
        j.record(true, "ok1", None, "ok", None).unwrap();
        fs::OpenOptions::new()
            .append(true)
            .open(j.path())
            .unwrap()
            .write_all(b"{pas du json\n")
            .unwrap();
        j.record(true, "ok2", None, "ok", None).unwrap();
        assert_eq!(j.read_recent(10).unwrap().len(), 2);
    }
}
