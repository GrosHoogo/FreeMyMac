//! Restes d'apps déjà supprimées (lecture seule) : fichiers de ~/Library nommés
//! d'après un identifiant d'app (com.editeur.app) dont plus aucune app de
//! l'éditeur n'est installée. Prudent par construction :
//! - une app du même éditeur encore présente (même « com.editeur ») suffit à écarter l'élément ;
//! - Spotlight complète l'inventaire avec toutes les apps et extensions du disque ;
//! - un élément modifié récemment est écarté (quelque chose s'en sert encore) ;
//! - rien n'est coché d'office.

use crate::i18n::tr;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{Duration, Utc};

use crate::model::{AppInfo, CleanupCategory, CleanupGroup, CleanupIcon, CleanupItem};
use crate::scan::cleanup::{category, item};
use crate::scan::{allocated_size, mtime, par_map, run};

/// Bibliothèques intégrées à d'autres apps et composants du système (pas des apps) :
/// leurs fichiers ne disent pas quelle app s'en sert.
const SDK_VENDORS: &[&str] = &[
    "org.cups", "com.firebase", "com.breakpad", "com.crashlytics", "org.sparkle-project", "io.sentry",
    "com.github.electron", "com.electron", "com.squirrel", "com.segment", "com.amplitude",
];

/// Un élément modifié depuis moins longtemps est considéré comme encore utilisé.
const RECENT_DAYS: i64 = 30;

fn places(home: &Path, full_disk_access: bool) -> Vec<(PathBuf, &'static str)> {
    let l = home.join("Library");
    let mut v = vec![
        (l.join("Application Support"), "Application Support"),
        (l.join("Caches"), "Caches"),
        (l.join("Preferences"), "Preferences"),
        (l.join("Saved Application State"), "Saved Application State"),
        (l.join("HTTPStorages"), "HTTPStorages"),
        (l.join("WebKit"), "WebKit"),
        (l.join("Logs"), "Logs"),
    ];
    // Sans accès complet, lire les conteneurs déclencherait une demande macOS.
    if full_disk_access {
        v.push((l.join("Containers"), "Containers"));
    }
    v
}

/// Identifiant d'app contenu dans un nom de fichier (« com.spotify.client.plist »
/// → « com.spotify.client »), ou rien si le nom n'en a pas la forme.
fn bundle_id_of(file_name: &str) -> Option<String> {
    let mut n = file_name.to_lowercase();
    for ext in [".plist", ".savedstate", ".binarycookies"] {
        if let Some(s) = n.strip_suffix(ext) {
            n = s.to_string();
        }
    }
    let parts: Vec<&str> = n.split('.').collect();
    let tld = parts.first()?;
    let well_formed = parts.len() >= 3
        && (2..=4).contains(&tld.len())
        && tld.chars().all(|c| c.is_ascii_lowercase())
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    (well_formed && tld != &"group" && !n.starts_with("com.apple.")).then_some(n)
}

/// Éditeur d'un identifiant : ses deux premiers segments (« com.spotify »).
fn vendor(id: &str) -> String {
    id.to_lowercase().split('.').take(2).collect::<Vec<_>>().join(".")
}

/// Identifiants de toutes les apps, extensions et outils que Spotlight connaît.
fn spotlight_bundle_ids() -> Vec<String> {
    let Some(raw) = run("/usr/bin/mdfind", &["-attr", "kMDItemCFBundleIdentifier", "kMDItemCFBundleIdentifier == '*'"]) else {
        return Vec::new();
    };
    raw.lines()
        .filter_map(|l| l.rsplit_once("kMDItemCFBundleIdentifier = ").map(|(_, id)| id.trim().trim_matches('"').to_string()))
        .filter(|id| !id.is_empty() && id != "(null)")
        .collect()
}

/// Identifiants des apps rangées dans le dossier d'une app de l'inventaire qui n'en a
/// pas (jeux Steam ou Epic : `steamapps/common/Jeu/Jeu.app`).
fn nested_bundle_ids(installed: &[AppInfo]) -> Vec<String> {
    let mut out = Vec::new();
    for a in installed.iter().filter(|a| a.bundle_id.is_none()) {
        let mut stack = vec![(PathBuf::from(&a.path), 0)];
        while let Some((d, depth)) = stack.pop() {
            for e in fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = e.path();
                if !e.file_type().is_ok_and(|t| t.is_dir()) {
                    continue;
                }
                if p.extension().is_some_and(|x| x == "app") {
                    let id = plist::Value::from_file(p.join("Contents/Info.plist")).ok().and_then(|v| {
                        v.as_dictionary()?.get("CFBundleIdentifier")?.as_string().map(String::from)
                    });
                    out.extend(id);
                } else if depth < 2 {
                    stack.push((p, depth + 1));
                }
            }
        }
    }
    out
}

/// Éléments orphelins de `home`, `known` contenant les identifiants encore présents.
fn find(home: &Path, known: &[String], full_disk_access: bool) -> Vec<(PathBuf, &'static str)> {
    let vendors: HashSet<String> = known.iter().map(|id| vendor(id)).collect();
    let recent = Utc::now() - Duration::days(RECENT_DAYS);
    let mut out = Vec::new();
    for (dir, place) in places(home, full_disk_access) {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let Some(id) = bundle_id_of(&e.file_name().to_string_lossy()) else { continue };
            if vendors.contains(&vendor(&id)) || SDK_VENDORS.contains(&vendor(&id).as_str()) {
                continue;
            }
            let p = e.path();
            if mtime(&p).is_none_or(|t| t > recent) {
                continue;
            }
            out.push((p, place));
        }
    }
    out
}

pub fn scan(home: &Path, installed: &[AppInfo], full_disk_access: bool) -> Option<CleanupCategory> {
    // Sans inventaire, on ne saurait pas ce qui est encore installé : rien n'est proposé.
    if installed.is_empty() {
        return None;
    }
    let mut known: Vec<String> = installed.iter().filter_map(|a| a.bundle_id.clone()).collect();
    known.extend(nested_bundle_ids(installed));
    known.extend(spotlight_bundle_ids());
    let found = find(home, &known, full_disk_access);
    let sizes = par_map(&found, |(p, _)| allocated_size(p));
    let mut items: Vec<CleanupItem> = found
        .iter()
        .zip(sizes)
        .map(|((p, place), s)| {
            let label = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            CleanupItem { detail: Some((*place).into()), ..item(p, label, s, false) }
        })
        .collect();
    items.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    category(
        CleanupGroup::Files,
        "orphans",
        tr("Restes d'apps supprimées"),
        tr("Fichiers d'apps qui ne sont plus installées, d'aucun éditeur encore présent sur le Mac. À vérifier : rien n'est coché d'office."),
        "#A855F7",
        CleanupIcon::Orphans,
        false,
        items,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_bundle_identifiers() {
        assert_eq!(bundle_id_of("com.spotify.client.plist").as_deref(), Some("com.spotify.client"));
        assert_eq!(bundle_id_of("com.figma.Desktop.savedState").as_deref(), Some("com.figma.desktop"));
        assert_eq!(bundle_id_of("com.apple.Safari"), None);
        assert_eq!(bundle_id_of("group.com.docker"), None);
        assert_eq!(bundle_id_of("Google"), None);
        assert_eq!(bundle_id_of("Visual Studio Code"), None);
        assert_eq!(bundle_id_of("com.figma"), None);
    }

    #[test]
    fn skips_vendors_still_installed_and_recent_items() {
        let t = tempfile::tempdir().unwrap();
        let caches = t.path().join("Library/Caches");
        for d in ["com.spotify.client", "com.google.Keystone", "com.old.app", "com.fresh.app", "com.firebase.FIRInstallations", "Google"] {
            fs::create_dir_all(caches.join(d)).unwrap();
        }
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(90 * 86_400);
        for d in ["com.spotify.client", "com.google.Keystone", "com.old.app", "com.firebase.FIRInstallations", "Google"] {
            fs::File::open(caches.join(d)).unwrap().set_modified(old).unwrap();
        }
        // Chrome est installé : tout ce qui est « com.google » reste.
        let known = vec!["com.google.Chrome".to_string()];
        let found: Vec<String> = find(t.path(), &known, false)
            .into_iter()
            .map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        let mut found = found;
        found.sort();
        assert_eq!(found, vec!["com.old.app", "com.spotify.client"]);
    }
}
