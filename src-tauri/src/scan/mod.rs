//! Outils communs aux analyses (lecture seule) : tailles, dates, parallélisme.
//! Rien ici n'écrit sur le disque.

use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::SystemTime;

use chrono::{DateTime, Utc};

pub mod cleanup;
pub mod dev;
pub mod disktree;
pub mod duplicates;
pub mod leftovers;
pub mod orphans;
pub mod startup;
pub mod vdf;

/// Applique `f` à chaque élément en parallèle, en conservant l'ordre.
pub fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    let next = AtomicUsize::new(0);
    let results = std::sync::Mutex::new(Vec::with_capacity(items.len()));
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= items.len() {
                    break;
                }
                let r = f(&items[i]);
                results.lock().unwrap().push((i, r));
            });
        }
    });
    let mut v = results.into_inner().unwrap();
    v.sort_by_key(|(i, _)| *i);
    v.into_iter().map(|(_, r)| r).collect()
}

/// Taille réellement occupée sur le disque (blocs alloués), sans suivre les liens
/// symboliques et sans compter deux fois les liens physiques.
/// Les dossiers illisibles sont ignorés (taille partielle plutôt qu'erreur).
pub fn allocated_size(path: &Path) -> u64 {
    let mut seen: HashSet<(u64, u64)> = HashSet::new();
    let mut total = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(p) = stack.pop() {
        let Ok(md) = fs::symlink_metadata(&p) else { continue };
        if md.nlink() > 1 && !md.is_dir() && !seen.insert((md.dev(), md.ino())) {
            continue;
        }
        total += md.blocks() * 512;
        if md.is_dir() {
            if let Ok(rd) = fs::read_dir(&p) {
                stack.extend(rd.flatten().map(|e| e.path()));
            }
        }
    }
    total
}

pub fn to_utc(t: SystemTime) -> DateTime<Utc> {
    DateTime::<Utc>::from(t)
}

/// Date de dernière modification (sans suivre les liens).
pub fn mtime(path: &Path) -> Option<DateTime<Utc>> {
    fs::symlink_metadata(path).ok()?.modified().ok().map(to_utc)
}

/// Normalise un nom pour comparer « Visual Studio Code » et « visualstudiocode ».
pub fn normalize(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Couleur stable dérivée d'un texte (quand on n'a pas d'icône).
pub fn hash_color(s: &str) -> String {
    const PALETTE: &[&str] = &[
        "#3B82F6", "#8B5CF6", "#EC4899", "#F59E0B", "#10B981", "#14B8A6", "#EF4444", "#6366F1",
    ];
    let h = s.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    PALETTE[h as usize % PALETTE.len()].to_string()
}

/// Lance une commande système en lecture seule et renvoie sa sortie standard.
pub fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(cmd).args(args).output().ok()?;
    if !out.status.success() && out.stdout.is_empty() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn par_map_keeps_order() {
        let v: Vec<u32> = (0..100).collect();
        assert_eq!(par_map(&v, |x| x * 2), v.iter().map(|x| x * 2).collect::<Vec<_>>());
    }

    #[test]
    fn size_counts_hardlinks_once_and_skips_symlink_targets() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("app");
        fs::create_dir(&d).unwrap();
        fs::write(d.join("a"), vec![1u8; 100_000]).unwrap();
        let one = allocated_size(&d);
        fs::hard_link(d.join("a"), d.join("b")).unwrap();
        assert_eq!(allocated_size(&d), one, "lien physique compté deux fois");
        let big = t.path().join("big");
        fs::write(&big, vec![1u8; 1_000_000]).unwrap();
        std::os::unix::fs::symlink(&big, d.join("link")).unwrap();
        assert!(allocated_size(&d) < one + 100_000, "la cible d'un lien a été comptée");
    }

    #[test]
    fn normalize_names() {
        assert_eq!(normalize("Visual Studio Code"), "visualstudiocode");
        assert_eq!(normalize("zoom.us"), "zoomus");
    }
}
