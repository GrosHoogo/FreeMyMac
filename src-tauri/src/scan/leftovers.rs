//! Recherche des fichiers laissés par une app (lecture seule).
//! Confiance haute : le nom correspond exactement à l'identifiant de l'app.
//! Confiance moyenne : le nom correspond au nom de l'app.
//! Un élément qui correspond aussi à une AUTRE app installée n'est jamais proposé.

use crate::i18n::trf;
use std::fs;
use std::path::{Path, PathBuf};

use crate::model::{AppInfo, Confidence, Leftover, LeftoverKind};
use crate::scan::{allocated_size, normalize};

struct Place {
    dir: PathBuf,
    kind: LeftoverKind,
    admin: bool,
}

fn places(home: &Path, full_disk_access: bool) -> Vec<Place> {
    let l = home.join("Library");
    let mut v = vec![
        Place { dir: l.join("Application Support"), kind: LeftoverKind::ApplicationSupport, admin: false },
        Place { dir: l.join("Caches"), kind: LeftoverKind::Caches, admin: false },
        Place { dir: l.join("Preferences"), kind: LeftoverKind::Preferences, admin: false },
        Place { dir: l.join("Logs"), kind: LeftoverKind::Logs, admin: false },
        Place { dir: l.join("Saved Application State"), kind: LeftoverKind::SavedState, admin: false },
        Place { dir: l.join("HTTPStorages"), kind: LeftoverKind::Caches, admin: false },
        Place { dir: l.join("WebKit"), kind: LeftoverKind::Caches, admin: false },
        Place { dir: l.join("LaunchAgents"), kind: LeftoverKind::LaunchAgent, admin: false },
        Place { dir: "/Library/Application Support".into(), kind: LeftoverKind::ApplicationSupport, admin: true },
        Place { dir: "/Library/Caches".into(), kind: LeftoverKind::Caches, admin: true },
        Place { dir: "/Library/Preferences".into(), kind: LeftoverKind::Preferences, admin: true },
        Place { dir: "/Library/Logs".into(), kind: LeftoverKind::Logs, admin: true },
        Place { dir: "/Library/LaunchAgents".into(), kind: LeftoverKind::LaunchAgent, admin: true },
        Place { dir: "/Library/LaunchDaemons".into(), kind: LeftoverKind::LaunchAgent, admin: true },
        Place { dir: "/Library/PrivilegedHelperTools".into(), kind: LeftoverKind::Helper, admin: true },
    ];
    // Sans accès complet, lire les conteneurs déclencherait une demande macOS.
    if full_disk_access {
        v.push(Place { dir: l.join("Containers"), kind: LeftoverKind::Containers, admin: false });
    }
    v
}

/// Nom sans extension connue (.plist, .savedState…).
fn stem(name: &str) -> String {
    let n = name.to_lowercase();
    for ext in [".plist", ".savedstate", ".binarycookies", ".helper"] {
        if let Some(s) = n.strip_suffix(ext) {
            return s.to_string();
        }
    }
    n
}

fn matches_id(entry: &str, id: &str) -> bool {
    let e = stem(entry);
    let id = id.to_lowercase();
    e == id || e.strip_prefix(&id).is_some_and(|r| r.starts_with('.'))
}

/// Restes de `target`, en excluant ce qui appartient aussi à une autre app de `installed`.
pub fn find(target: &AppInfo, installed: &[AppInfo], home: &Path, full_disk_access: bool) -> Vec<Leftover> {
    let name_key = normalize(&target.name);
    let others: Vec<&AppInfo> = installed.iter().filter(|a| a.id != target.id).collect();
    let mut out = Vec::new();
    for place in places(home, full_disk_access) {
        let Ok(rd) = fs::read_dir(&place.dir) else { continue };
        for e in rd.flatten() {
            let fname = e.file_name().to_string_lossy().into_owned();
            let path = e.path();
            if path.to_string_lossy() == target.path {
                continue;
            }
            let (confidence, reason) = match &target.bundle_id {
                Some(id) if matches_id(&fname, id) => (Confidence::High, trf("Correspond exactement à l'identifiant {id}", &[("id", &id)])),
                _ if name_key.len() >= 4 && normalize(&stem(&fname)) == name_key => {
                    (Confidence::Medium, trf("Porte le nom de l'app « {name} »", &[("name", &target.name)]))
                }
                _ => continue,
            };
            // Partagé avec une autre app installée ? On ne le propose pas.
            let shared = others.iter().any(|o| {
                o.bundle_id.as_deref().is_some_and(|id| matches_id(&fname, id))
                    || (normalize(&o.name) == normalize(&stem(&fname)))
            });
            if shared {
                continue;
            }
            out.push(Leftover {
                id: path.to_string_lossy().into_owned(),
                app_id: target.id.clone(),
                path: path.to_string_lossy().into_owned(),
                kind: place.kind,
                size_bytes: allocated_size(&path),
                confidence,
                reason,
                needs_admin: place.admin,
            });
        }
    }
    out.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AppCategory, AppSource};

    fn app(name: &str, bid: &str) -> AppInfo {
        AppInfo {
            id: format!("/Applications/{name}.app"),
            name: name.into(),
            bundle_id: Some(bid.into()),
            publisher: None,
            version: None,
            path: format!("/Applications/{name}.app"),
            size_bytes: None,
            size_is_estimate: false,
            installed_at: None,
            last_used_at: None,
            last_used_source: None,
            source: AppSource::Manual,
            category: AppCategory::Other,
            icon: None,
            accent_color: None,
            protection: None,
        }
    }

    #[test]
    fn finds_by_identifier_and_name_but_not_shared_items() {
        let t = tempfile::tempdir().unwrap();
        let l = t.path().join("Library");
        for d in ["Caches/com.figma.Desktop", "Application Support/Figma", "Application Support/Figma Agent", "Caches/com.figma.agent", "Saved Application State/com.figma.Desktop.savedState"] {
            fs::create_dir_all(l.join(d)).unwrap();
        }
        fs::create_dir_all(l.join("Preferences")).unwrap();
        fs::write(l.join("Preferences/com.figma.Desktop.plist"), "x").unwrap();
        fs::write(l.join("Preferences/com.figma.DesktopOther.plist"), "x").unwrap();

        let figma = app("Figma", "com.figma.Desktop");
        let agent = app("Figma Agent", "com.figma.agent");
        let found = find(&figma, &[figma.clone(), agent], t.path(), false);
        let names: Vec<String> = found
            .iter()
            .map(|l| Path::new(&l.path).file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(names.contains(&"com.figma.Desktop".to_string()));
        assert!(names.contains(&"com.figma.Desktop.plist".to_string()));
        assert!(names.contains(&"com.figma.Desktop.savedState".to_string()));
        assert!(names.contains(&"Figma".to_string()));
        // Ni l'agent (autre app installée), ni un identifiant qui commence pareil.
        assert!(!names.contains(&"Figma Agent".to_string()));
        assert!(!names.contains(&"com.figma.agent".to_string()));
        assert!(!names.contains(&"com.figma.DesktopOther.plist".to_string()));
        let by_name = found.iter().find(|l| l.path.ends_with("/Figma")).unwrap();
        assert_eq!(by_name.confidence, Confidence::Medium);
    }
}
