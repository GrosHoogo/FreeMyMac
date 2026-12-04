//! D'où vient une app : Homebrew, paquet .pkg, Mac App Store. Éditeur via la signature.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, TimeZone, Utc};

use crate::scan::{par_map, run};

/// Apps installées par Homebrew : chemin de l'app → (nom du cask, date d'installation).
pub fn brew_casks(caskrooms: &[PathBuf]) -> HashMap<PathBuf, (String, Option<DateTime<Utc>>)> {
    let mut out = HashMap::new();
    for room in caskrooms {
        let Ok(tokens) = fs::read_dir(room) else { continue };
        for t in tokens.flatten() {
            let token = t.file_name().to_string_lossy().into_owned();
            let time = fs::read_to_string(t.path().join(".metadata/INSTALL_RECEIPT.json"))
                .ok()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                .and_then(|v| v.get("time")?.as_i64())
                .and_then(|ts| Utc.timestamp_opt(ts, 0).single());
            let Ok(versions) = fs::read_dir(t.path()) else { continue };
            for v in versions.flatten() {
                if v.file_name().to_string_lossy().starts_with('.') {
                    continue;
                }
                let Ok(items) = fs::read_dir(v.path()) else { continue };
                for i in items.flatten() {
                    if let Ok(target) = fs::read_link(i.path()) {
                        if target.extension().is_some_and(|e| e == "app") {
                            out.insert(target, (token.clone(), time));
                        }
                    }
                }
            }
        }
    }
    out
}

/// Apps installées par un paquet .pkg (hors Apple) : chemin → (identifiant du paquet, date).
pub fn pkg_apps(receipts_dir: &Path) -> HashMap<PathBuf, (String, Option<DateTime<Utc>>)> {
    let Ok(rd) = fs::read_dir(receipts_dir) else { return HashMap::new() };
    let receipts: Vec<(String, PathBuf, Option<DateTime<Utc>>)> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "plist"))
        .filter_map(|e| {
            let v = plist::Value::from_file(e.path()).ok()?;
            let d = v.as_dictionary()?;
            let id = d.get("PackageIdentifier")?.as_string()?.to_string();
            if id.to_lowercase().starts_with("com.apple.") {
                return None;
            }
            let prefix = d.get("InstallPrefixPath").and_then(|v| v.as_string()).unwrap_or("/").to_string();
            let date = d.get("InstallDate").and_then(|v| v.as_date()).map(|d| DateTime::<Utc>::from(std::time::SystemTime::from(d)));
            Some((id, PathBuf::from("/").join(prefix), date))
        })
        .collect();

    let lists = par_map(&receipts, |(id, _, _)| run("/usr/sbin/pkgutil", &["--only-dirs", "--files", id]));
    let mut out = HashMap::new();
    for ((id, prefix, date), files) in receipts.iter().zip(lists) {
        for line in files.unwrap_or_default().lines() {
            // Une app est un dossier « *.app » qui n'est pas dans une autre app.
            if line.ends_with(".app") && line.matches(".app/").count() == 0 {
                out.insert(prefix.join(line), (id.clone(), *date));
            }
        }
    }
    out
}

pub fn is_app_store(app: &Path) -> bool {
    app.join("Contents/_MASReceipt/receipt").exists()
}

/// Éditeur d'après la signature de code. `None` pour les apps du Mac App Store
/// (signées par Apple au nom de l'éditeur) ou non signées.
pub fn publisher_from_signature(app: &Path) -> Option<String> {
    let out = std::process::Command::new("/usr/bin/codesign")
        .args(["-dv", "--verbose=2"])
        .arg(app)
        .output()
        .ok()?;
    parse_codesign(&String::from_utf8_lossy(&out.stderr))
}

pub fn parse_codesign(text: &str) -> Option<String> {
    let authority = text.lines().find_map(|l| l.strip_prefix("Authority="))?;
    if authority == "Software Signing" {
        return Some("Apple".into());
    }
    for prefix in ["Developer ID Application: ", "Apple Development: ", "Apple Distribution: "] {
        if let Some(rest) = authority.strip_prefix(prefix) {
            let name = rest.rsplit_once(" (").map(|(n, _)| n).unwrap_or(rest);
            return Some(name.trim().to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codesign_authorities() {
        let s = "Executable=/x\nAuthority=Developer ID Application: Spotify (2FNC3A47ZF)\nAuthority=Apple Root CA";
        assert_eq!(parse_codesign(s).as_deref(), Some("Spotify"));
        assert_eq!(parse_codesign("Authority=Software Signing").as_deref(), Some("Apple"));
        assert_eq!(parse_codesign("Authority=Apple Mac OS Application Signing"), None);
        assert_eq!(parse_codesign("code object is not signed at all"), None);
    }

    #[test]
    fn brew_symlinks_are_mapped() {
        let t = tempfile::tempdir().unwrap();
        let room = t.path().join("Caskroom");
        let ver = room.join("pearcleaner/5.4.3");
        fs::create_dir_all(&ver).unwrap();
        fs::create_dir_all(room.join("pearcleaner/.metadata")).unwrap();
        fs::write(room.join("pearcleaner/.metadata/INSTALL_RECEIPT.json"), r#"{"time": 1786468135}"#).unwrap();
        std::os::unix::fs::symlink("/Applications/Pearcleaner.app", ver.join("Pearcleaner.app")).unwrap();
        let m = brew_casks(&[room]);
        let (token, time) = &m[Path::new("/Applications/Pearcleaner.app")];
        assert_eq!(token, "pearcleaner");
        assert!(time.is_some());
    }
}
