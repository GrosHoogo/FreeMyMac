//! Analyse de ce qui peut être nettoyé (lecture seule : tailles et dates uniquement).

use crate::i18n::{tr, trf};
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{Duration, Utc};

use crate::model::{AppInfo, CleanupCategory, CleanupGroup, CleanupIcon, CleanupItem};
use crate::inventory::usage::spotlight;
use crate::scan::{allocated_size, mtime, par_map};

pub(crate) const MB: u64 = 1_000_000;
pub(crate) const GB: u64 = 1_000_000_000;

pub(crate) fn item(path: &Path, label: String, size: u64, preselected: bool) -> CleanupItem {
    CleanupItem {
        id: path.to_string_lossy().into_owned(),
        label,
        path: path.to_string_lossy().into_owned(),
        size_bytes: size,
        modified_at: mtime(path),
        preselected,
        detail: None,
        keep: None,
        opened_at: None,
        manual: None,
    }
}

pub(crate) fn children(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default()
}

pub(crate) fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Sous-dossiers d'un dossier, mesurés en parallèle, au-dessus d'un seuil.
pub(crate) fn sized_children(dir: &Path, min: u64, skip: &[&str]) -> Vec<(PathBuf, u64)> {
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

#[allow(clippy::too_many_arguments)]
pub(crate) fn category(
    group: CleanupGroup,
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
        group,
        permanent,
        needs_admin: false,
        items,
    })
}

/// Paquets macOS qu'on ne traverse pas pour chercher les gros fichiers.
pub(crate) const PACKAGES: &[&str] = &["app", "photoslibrary", "musiclibrary", "tvlibrary", "fcpbundle", "logicx", "imovielibrary"];

/// Taille minimale d'un « gros fichier ».
const LARGE: u64 = 100 * MB;

/// Dossiers de documents analysés (gros fichiers, doublons). Ceux que macOS protège
/// demandent l'accès complet au disque, sans quoi chacun déclencherait une demande.
pub(crate) fn file_roots(home: &Path, full_disk_access: bool) -> Vec<PathBuf> {
    let mut roots = vec![home.join("Downloads"), home.join("Movies")];
    if full_disk_access {
        roots.extend([home.join("Desktop"), home.join("Documents"), home.join("Pictures"), home.join("Music")]);
    }
    roots
}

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
    out.truncate(300);
    out
}

/// `installed` : inventaire des apps, nécessaire pour les restes d'apps supprimées
/// (sans lui, rien n'est proposé : on ne sait pas ce qui est encore installé).
pub fn scan(home: &Path, full_disk_access: bool, installed: Option<&[AppInfo]>) -> Vec<CleanupCategory> {
    let lib = home.join("Library");
    let mut cats = Vec::new();

    // Caches des apps (Homebrew à part).
    // Les caches des outils de développement ont leur propre catégorie.
    let caches = sized_children(&lib.join("Caches"), 20 * MB, super::dev::DEV_CACHE_DIRS);
    cats.extend(category(
        CleanupGroup::System,
        "caches",
        tr("Caches des applications"),
        tr("Fichiers temporaires que les apps recréent au besoin."),
        "#3B82F6",
        CleanupIcon::Caches,
        false,
        caches.iter().map(|(p, s)| item(p, name(p), *s, true)).collect(),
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
        CleanupGroup::System,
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
        CleanupGroup::System,
        "logs",
        tr("Journaux"),
        tr("Fichiers de logs des apps et rapports de plantage."),
        "#8B5CF6",
        CleanupIcon::Logs,
        false,
        logs.iter().map(|(p, s)| item(p, name(p), *s, true)).collect(),
    ));

    // Corbeille : lisible seulement avec l'accès complet au disque.
    let trash = home.join(".Trash");
    if let Ok(rd) = fs::read_dir(&trash) {
        let n = rd.count();
        let s = allocated_size(&trash);
        if n > 0 {
            cats.extend(category(
        CleanupGroup::System,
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

    // Gros fichiers : Bureau, Documents et Musique seulement avec l'accès complet
    // (sinon macOS demanderait une autorisation pour chacun).
    let roots = file_roots(home, full_disk_access);
    let found = large_files(&roots, LARGE);
    let opened = spotlight(&found.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>());
    let mut big: Vec<CleanupItem> = found
        .iter()
        .zip(opened)
        .map(|((p, s), d)| CleanupItem { opened_at: d.last_used, ..item(p, name(p), *s, false) })
        .collect();
    let backups = lib.join("Application Support/MobileSync/Backup");
    if full_disk_access && backups.is_dir() {
        for (p, s) in sized_children(&backups, GB, &[]) {
            big.push(item(&p, trf("Sauvegarde d'appareil iOS {id}", &[("id", &&name(&p)[..8.min(name(&p).len())])]), s, false));
        }
    }
    cats.extend(category(
        CleanupGroup::Files,
        "large",
        tr("Gros fichiers"),
        tr("Fichiers de plus de 100 Mo, à filtrer par taille, ancienneté ou dossier. Jamais cochés d'office."),
        "#14B8A6",
        CleanupIcon::Large,
        false,
        big,
    ));
    cats.extend(super::duplicates::scan(&roots));
    if let Some(installed) = installed {
        cats.extend(super::orphans::scan(home, installed, full_disk_access));
    }
    cats.extend(super::dev::scan(home, full_disk_access));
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

        let cats = scan(h, false, None);
        let caches = cats.iter().find(|c| c.id == "caches").unwrap();
        assert_eq!(caches.items.len(), 1, "cache Apple proposé");
        assert!(caches.items[0].preselected);
        // Un installeur récent n'est pas proposé.
        assert!(cats.iter().all(|c| c.id != "downloads"));
        // Rien n'a été modifié.
        assert!(big_cache.join("data").exists() && fresh.exists());
    }
}
