//! Analyse de ce qui peut être nettoyé (lecture seule : tailles et dates uniquement).

use crate::i18n::{tr, trf};
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{Duration, Utc};

use crate::model::{CleanupCategory, CleanupIcon, CleanupItem};
use crate::scan::{allocated_size, mtime, par_map};

const MB: u64 = 1_000_000;
const GB: u64 = 1_000_000_000;

fn item(path: &Path, label: String, size: u64, preselected: bool) -> CleanupItem {
    CleanupItem {
        id: path.to_string_lossy().into_owned(),
        label,
        path: path.to_string_lossy().into_owned(),
        size_bytes: size,
        modified_at: mtime(path),
        preselected,
    }
}

fn children(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default()
}

fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Sous-dossiers d'un dossier, mesurés en parallèle, au-dessus d'un seuil.
fn sized_children(dir: &Path, min: u64, skip: &[&str]) -> Vec<(PathBuf, u64)> {
    let kids: Vec<PathBuf> = children(dir)
        .into_iter()
        .filter(|p| !skip.iter().any(|s| name(p).eq_ignore_ascii_case(s)))
        .filter(|p| !name(p).to_lowercase().starts_with("com.apple."))
        .collect();
    let sizes = par_map(&kids, |p| allocated_size(p));
    let mut v: Vec<(PathBuf, u64)> = kids.into_iter().zip(sizes).filter(|(_, s)| *s >= min).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v
}

fn category(
    id: &str,
    title: &str,
    description: &str,
    color: &str,
    icon: CleanupIcon,
    permanent: bool,
    items: Vec<CleanupItem>,
) -> Option<CleanupCategory> {
    (!items.is_empty()).then(|| CleanupCategory {
        id: id.into(),
        title: title.into(),
        description: description.into(),
        accent_color: color.into(),
        icon,
        permanent,
        needs_admin: false,
        items,
    })
}

/// Paquets macOS qu'on ne traverse pas pour chercher les gros fichiers.
const PACKAGES: &[&str] = &["app", "photoslibrary", "musiclibrary", "tvlibrary", "fcpbundle", "logicx", "imovielibrary"];

fn large_files(roots: &[PathBuf], min: u64) -> Vec<(PathBuf, u64)> {
    let mut out = Vec::new();
    for root in roots {
        let mut stack = vec![root.clone()];
        let mut visited = 0usize;
        while let Some(d) = stack.pop() {
            visited += 1;
            if visited > 200_000 {
                break; // garde-fou de durée
            }
            let Ok(rd) = fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_symlink() || name(&p).starts_with('.') {
                    continue;
                }
                if ft.is_dir() {
                    let is_pkg = p.extension().is_some_and(|x| PACKAGES.iter().any(|k| x.eq_ignore_ascii_case(k)));
                    if !is_pkg {
                        stack.push(p);
                    }
                } else if let Ok(md) = e.metadata() {
                    if md.len() >= min {
                        out.push((p, allocated_size(&e.path())));
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1));
    out.truncate(30);
    out
}

pub fn scan(home: &Path, full_disk_access: bool) -> Vec<CleanupCategory> {
    let lib = home.join("Library");
    let mut cats = Vec::new();

    // Caches des apps (Homebrew à part).
    let caches = sized_children(&lib.join("Caches"), 20 * MB, &["Homebrew"]);
    cats.extend(category(
        "caches",
        tr("Caches des applications"),
        tr("Fichiers temporaires que les apps recréent au besoin."),
        "#3B82F6",
        CleanupIcon::Caches,
        false,
        caches.iter().map(|(p, s)| item(p, name(p), *s, true)).collect(),
    ));

    // Xcode : builds intermédiaires et caches régénérables ; archives jamais cochées.
    let dev = lib.join("Developer");
    let mut xcode = Vec::new();
    for (rel, label, pre) in [
        ("Xcode/DerivedData", "DerivedData (builds intermédiaires)", true),
        ("Xcode/iOS DeviceSupport", "Symboles des appareils iOS", true),
        ("CoreSimulator/Caches", "Caches des simulateurs", true),
        ("Xcode/Archives", "Archives d'apps", false),
    ] {
        let p = dev.join(rel);
        if p.is_dir() {
            let s = allocated_size(&p);
            if s >= 10 * MB {
                xcode.push(item(&p, tr(label).into(), s, pre));
            }
        }
    }
    cats.extend(category(
        "xcode",
        "Xcode",
        tr("Builds intermédiaires, symboles et caches de simulateurs. Les archives ne sont pas cochées."),
        "#1C7CF4",
        CleanupIcon::Xcode,
        false,
        xcode,
    ));

    // Vieux installeurs dans Téléchargements (plus de 30 jours).
    let cutoff = Utc::now() - Duration::days(30);
    let mut dl = Vec::new();
    for p in children(&home.join("Downloads")) {
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let installer = matches!(ext.as_str(), "dmg" | "pkg" | "xip" | "mpkg");
        if !(installer || ext == "zip") {
            continue;
        }
        if mtime(&p).is_some_and(|t| t < cutoff) {
            dl.push(item(&p, name(&p), allocated_size(&p), installer));
        }
    }
    dl.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    cats.extend(category(
        "downloads",
        tr("Vieux installeurs"),
        tr("Fichiers .dmg, .pkg et .xip de plus de 30 jours dans Téléchargements (.zip non cochés)."),
        "#F59E0B",
        CleanupIcon::Downloads,
        false,
        dl,
    ));

    // Journaux.
    let logs = sized_children(&lib.join("Logs"), MB, &[]);
    cats.extend(category(
        "logs",
        tr("Journaux"),
        tr("Fichiers de logs des apps et rapports de plantage."),
        "#8B5CF6",
        CleanupIcon::Logs,
        false,
        logs.iter().map(|(p, s)| item(p, name(p), *s, true)).collect(),
    ));

    // Homebrew.
    let brew = lib.join("Caches/Homebrew");
    let brew_items: Vec<CleanupItem> = brew
        .is_dir()
        .then(|| allocated_size(&brew))
        .filter(|s| *s >= 10 * MB)
        .map(|s| vec![item(&brew, tr("Cache des téléchargements Homebrew").into(), s, true)])
        .unwrap_or_default();
    cats.extend(category(
        "brew",
        "Homebrew",
        tr("Téléchargements gardés en cache par Homebrew."),
        "#FBB040",
        CleanupIcon::Brew,
        false,
        brew_items,
    ));

    // Corbeille : lisible seulement avec l'accès complet au disque.
    let trash = home.join(".Trash");
    if let Ok(rd) = fs::read_dir(&trash) {
        let n = rd.count();
        let s = allocated_size(&trash);
        if n > 0 {
            cats.extend(category(
                "trash",
                tr("Corbeille"),
                tr("Vider la Corbeille est définitif : ces fichiers ne pourront pas être récupérés."),
                "#EF4444",
                CleanupIcon::Trash,
                true,
                vec![item(&trash, trf(if n > 1 { "{n} éléments" } else { "{n} élément" }, &[("n", &n)]), s, false)],
            ));
        }
    }

    // Gros fichiers : Bureau et Documents seulement avec l'accès complet
    // (sinon macOS demanderait une autorisation pour chacun).
    let mut roots = vec![home.join("Downloads"), home.join("Movies")];
    if full_disk_access {
        roots.extend([home.join("Desktop"), home.join("Documents")]);
    }
    let mut big: Vec<CleanupItem> = large_files(&roots, GB).iter().map(|(p, s)| item(p, name(p), *s, false)).collect();
    let backups = lib.join("Application Support/MobileSync/Backup");
    if full_disk_access && backups.is_dir() {
        for (p, s) in sized_children(&backups, GB, &[]) {
            big.push(item(&p, trf("Sauvegarde d'appareil iOS {id}", &[("id", &&name(&p)[..8.min(name(&p).len())])]), s, false));
        }
    }
    cats.extend(category(
        "large",
        tr("Gros fichiers"),
        tr("Fichiers de plus de 1 Go. À vérifier un par un : jamais cochés d'office."),
        "#14B8A6",
        CleanupIcon::Large,
        false,
        big,
    ));
    cats
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_a_fake_home() {
        let t = tempfile::tempdir().unwrap();
        let h = t.path();
        let big_cache = h.join("Library/Caches/com.spotify.client");
        fs::create_dir_all(&big_cache).unwrap();
        fs::write(big_cache.join("data"), vec![1u8; 21_000_000]).unwrap();
        fs::create_dir_all(h.join("Library/Caches/com.apple.Safari")).unwrap();
        fs::write(h.join("Library/Caches/com.apple.Safari/x"), vec![1u8; 30_000_000]).unwrap();
        fs::create_dir_all(h.join("Downloads")).unwrap();
        let fresh = h.join("Downloads/new.dmg");
        fs::write(&fresh, b"x").unwrap();

        let cats = scan(h, false);
        let caches = cats.iter().find(|c| c.id == "caches").unwrap();
        assert_eq!(caches.items.len(), 1, "cache Apple proposé");
        assert!(caches.items[0].preselected);
        // Un installeur récent n'est pas proposé.
        assert!(cats.iter().all(|c| c.id != "downloads"));
        // Rien n'a été modifié.
        assert!(big_cache.join("data").exists() && fresh.exists());
    }
}
