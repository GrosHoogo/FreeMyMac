//! Dates d'ajout et de dernière utilisation.
//! Sources, par ordre de préférence : Spotlight, puis l'activité des fichiers
//! que l'app écrit elle-même. Aucune date n'est inventée.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};

use crate::scan::{mtime, run};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SpotlightDates {
    pub added: Option<DateTime<Utc>>,
    pub last_used: Option<DateTime<Utc>>,
}

fn parse_md_date(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_str(s.trim(), "%Y-%m-%d %H:%M:%S %z").ok().map(|d| d.with_timezone(&Utc))
}

/// Analyse la sortie de `mdls -raw` pour 2 attributs (ordre alphabétique :
/// kMDItemDateAdded puis kMDItemLastUsedDate), valeurs séparées par NUL.
pub fn parse_mdls(raw: &str, count: usize) -> Option<Vec<SpotlightDates>> {
    let parts: Vec<&str> = raw.split('\0').collect();
    if parts.len() < count * 2 {
        return None;
    }
    Some(
        (0..count)
            .map(|i| SpotlightDates { added: parse_md_date(parts[i * 2]), last_used: parse_md_date(parts[i * 2 + 1]) })
            .collect(),
    )
}

/// Interroge Spotlight par lots. En cas de sortie incohérente, renvoie des dates vides
/// plutôt que de risquer de mélanger les apps.
pub fn spotlight(paths: &[PathBuf]) -> Vec<SpotlightDates> {
    let mut out = Vec::with_capacity(paths.len());
    for chunk in paths.chunks(80) {
        let mut args: Vec<String> = ["-raw", "-name", "kMDItemDateAdded", "-name", "kMDItemLastUsedDate"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        args.extend(chunk.iter().map(|p| p.to_string_lossy().into_owned()));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let parsed = run("/usr/bin/mdls", &refs).and_then(|raw| parse_mdls(&raw, chunk.len()));
        out.extend(parsed.unwrap_or_else(|| vec![SpotlightDates::default(); chunk.len()]));
    }
    out
}

/// Plus récente modification parmi un chemin et ses enfants directs.
fn shallow_latest(p: &Path) -> Option<DateTime<Utc>> {
    let mut best = mtime(p)?;
    if let Ok(rd) = fs::read_dir(p) {
        for e in rd.flatten().take(500) {
            if let Some(t) = mtime(&e.path()) {
                best = best.max(t);
            }
        }
    }
    Some(best)
}

/// Dernière activité d'une app d'après les fichiers qu'elle écrit dans ~/Library.
/// Les conteneurs sandbox ne sont lus qu'avec l'accès complet au disque
/// (sinon macOS afficherait une demande d'autorisation).
pub fn files_activity(home: &Path, bundle_id: Option<&str>, name: &str, full_disk_access: bool) -> Option<DateTime<Utc>> {
    let lib = home.join("Library");
    let mut candidates = vec![lib.join("Application Support").join(name)];
    if let Some(id) = bundle_id {
        candidates.extend([
            lib.join("Preferences").join(format!("{id}.plist")),
            lib.join("Caches").join(id),
            lib.join("Application Support").join(id),
            lib.join("Saved Application State").join(format!("{id}.savedState")),
            lib.join("HTTPStorages").join(id),
            lib.join("WebKit").join(id),
        ]);
        if full_disk_access {
            candidates.push(lib.join("Containers").join(id).join("Data/Library/Preferences"));
        }
    }
    let now = Utc::now();
    candidates.iter().filter_map(|p| shallow_latest(p)).filter(|t| *t <= now).max()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mdls_raw_output() {
        let raw = "2026-10-01 00:10:20 +0000\0(null)\0(null)\02026-11-02 08:00:00 +0100";
        let v = parse_mdls(raw, 2).unwrap();
        assert!(v[0].added.is_some() && v[0].last_used.is_none());
        assert!(v[1].added.is_none());
        assert_eq!(v[1].last_used.unwrap().to_rfc3339(), "2026-11-02T07:00:00+00:00");
        assert!(parse_mdls("x\0y", 2).is_none(), "sortie incomplète acceptée");
    }

    #[test]
    fn activity_from_app_files() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path();
        assert!(files_activity(home, Some("com.x.app"), "X", false).is_none());
        fs::create_dir_all(home.join("Library/Preferences")).unwrap();
        fs::write(home.join("Library/Preferences/com.x.app.plist"), "x").unwrap();
        assert!(files_activity(home, Some("com.x.app"), "X", false).is_some());
    }
}
