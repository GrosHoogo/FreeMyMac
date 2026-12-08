//! Fichiers en double (lecture seule). Trois passes, de la moins chère à la plus sûre :
//! 1. regroupement par taille exacte ;
//! 2. empreinte du début et de la fin de chaque fichier ;
//! 3. comparaison complète, octet par octet : deux fichiers ne sont « en double »
//!    que s'ils sont strictement identiques.
//! La copie la plus récente de chaque groupe est gardée ; les autres sont proposées.

use crate::i18n::tr;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::hash::{Hash, Hasher};
use std::io::{Read, Seek, SeekFrom};
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::model::{CleanupCategory, CleanupGroup, CleanupIcon, CleanupItem};
use crate::scan::cleanup::{category, item, name, MB, PACKAGES};
use crate::scan::{mtime, par_map};

/// Taille minimale d'un fichier pris en compte.
const MIN_SIZE: u64 = MB;
/// Fichier dont le contenu est dans le cloud (iCloud…) : le lire le téléchargerait.
const SF_DATALESS: u32 = 0x4000_0000;
/// Au-delà de ce volume comparé, on s'arrête (durée de l'analyse).
const MAX_COMPARED: u64 = 40_000_000_000;
const CHUNK: usize = 64 * 1024;
/// Dossiers de dépendances : leurs copies identiques sont normales (et recréables).
const SKIP_DIRS: &[&str] = &["node_modules", "bower_components", "Pods", "venv", "site-packages", "__pycache__", "DerivedData"];

fn skipped_dir(p: &Path) -> bool {
    let n = name(p);
    SKIP_DIRS.contains(&n.as_str())
        || p.extension().is_some_and(|x| PACKAGES.iter().any(|k| x.eq_ignore_ascii_case(k)))
        // Dossier `target` de Cargo.
        || (n == "target" && p.join("CACHEDIR.TAG").is_file())
}

/// Fichiers candidats : taille ≥ `min`, ni cachés, ni liens, ni dans le cloud,
/// un seul chemin par fichier physique (liens physiques).
fn candidates(roots: &[PathBuf], min: u64) -> Vec<(PathBuf, u64)> {
    let mut out = Vec::new();
    let mut inodes = HashSet::new();
    let mut visited = 0usize;
    for root in roots {
        let mut stack = vec![root.clone()];
        while let Some(d) = stack.pop() {
            visited += 1;
            if visited > 200_000 {
                return out; // garde-fou de durée
            }
            let Ok(rd) = fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_symlink() || name(&p).starts_with('.') {
                    continue;
                }
                if ft.is_dir() {
                    if !skipped_dir(&p) {
                        stack.push(p);
                    }
                    continue;
                }
                let Ok(md) = e.metadata() else { continue };
                if md.len() < min || md.st_flags() & SF_DATALESS != 0 || !inodes.insert((md.dev(), md.ino())) {
                    continue;
                }
                out.push((p, md.len()));
            }
        }
    }
    out
}

/// Empreinte rapide : taille, début et fin du fichier.
fn quick_hash(path: &Path, size: u64) -> Option<u64> {
    let mut f = File::open(path).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    size.hash(&mut h);
    let mut buf = vec![0u8; CHUNK];
    let n = f.read(&mut buf).ok()?;
    buf[..n].hash(&mut h);
    if size > (2 * CHUNK) as u64 {
        f.seek(SeekFrom::End(-(CHUNK as i64))).ok()?;
        let n = f.read(&mut buf).ok()?;
        buf[..n].hash(&mut h);
    }
    Some(h.finish())
}

/// Vrai si les deux fichiers ont exactement le même contenu.
fn same_content(a: &Path, b: &Path) -> bool {
    let (Ok(mut fa), Ok(mut fb)) = (File::open(a), File::open(b)) else { return false };
    let (mut ba, mut bb) = (vec![0u8; 1 << 20], vec![0u8; 1 << 20]);
    loop {
        let (Ok(na), Ok(nb)) = (read_full(&mut fa, &mut ba), read_full(&mut fb, &mut bb)) else { return false };
        if na != nb || ba[..na] != bb[..nb] {
            return false;
        }
        if na == 0 {
            return true;
        }
    }
}

fn read_full(f: &mut File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

/// Groupes de fichiers identiques (au moins deux chemins chacun).
fn find_groups(files: Vec<(PathBuf, u64)>) -> Vec<Vec<PathBuf>> {
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for (p, s) in files {
        by_size.entry(s).or_default().push(p);
    }
    let mut buckets: Vec<(u64, Vec<PathBuf>)> = by_size.into_iter().filter(|(_, v)| v.len() > 1).collect();
    // Les plus gros d'abord : ce sont eux qui libèrent le plus de place.
    buckets.sort_by(|a, b| b.0.cmp(&a.0));

    let mut groups = Vec::new();
    let mut compared = 0u64;
    for (size, paths) in buckets {
        let hashes = par_map(&paths, |p| quick_hash(p, size));
        let mut by_hash: HashMap<u64, Vec<PathBuf>> = HashMap::new();
        for (p, h) in paths.into_iter().zip(hashes) {
            if let Some(h) = h {
                by_hash.entry(h).or_default().push(p);
            }
        }
        for (_, mut rest) in by_hash.into_iter().filter(|(_, v)| v.len() > 1) {
            // Comparaison complète contre une référence ; ce qui diffère forme un nouveau lot.
            while rest.len() > 1 {
                if compared > MAX_COMPARED {
                    return groups;
                }
                let reference = rest.remove(0);
                let same = par_map(&rest, |p| same_content(&reference, p));
                compared += size * (rest.len() as u64 + 1);
                let (equal, differ): (Vec<_>, Vec<_>) = rest.into_iter().zip(same).partition(|(_, s)| *s);
                if !equal.is_empty() {
                    let mut g = vec![reference];
                    g.extend(equal.into_iter().map(|(p, _)| p));
                    groups.push(g);
                }
                rest = differ.into_iter().map(|(p, _)| p).collect();
            }
        }
    }
    groups
}

pub fn scan(roots: &[PathBuf]) -> Option<CleanupCategory> {
    let groups = find_groups(candidates(roots, MIN_SIZE));
    let mut items = Vec::new();
    for mut g in groups {
        // La copie gardée : la plus récente.
        g.sort_by_key(|p| std::cmp::Reverse(mtime(p)));
        let keep = g.remove(0).to_string_lossy().into_owned();
        for p in g {
            let size = fs::symlink_metadata(&p).map(|m| m.blocks() * 512).unwrap_or(0);
            items.push(CleanupItem { keep: Some(keep.clone()), ..item(&p, name(&p), size, true) });
        }
    }
    category(
        CleanupGroup::Files,
        "duplicates",
        tr("Fichiers en double"),
        tr("Copies strictement identiques (comparées octet par octet). La plus récente de chaque groupe est gardée ; les autres sont proposées."),
        "#EC4899",
        CleanupIcon::Duplicates,
        false,
        items,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_only_identical_files_and_keeps_the_newest() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        let a: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let mut b = a.clone();
        b[150_000] ^= 1; // même taille, même début et même fin, contenu différent
        fs::write(d.join("a1.bin"), &a).unwrap();
        fs::create_dir(d.join("sub")).unwrap();
        fs::write(d.join("sub/a2.bin"), &a).unwrap();
        fs::write(d.join("b.bin"), &b).unwrap();
        fs::hard_link(d.join("a1.bin"), d.join("a1-link.bin")).unwrap();
        fs::write(d.join(".hidden.bin"), &a).unwrap();
        fs::create_dir(d.join("node_modules")).unwrap();
        fs::write(d.join("node_modules/a3.bin"), &a).unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
        File::options().write(true).open(d.join("sub/a2.bin")).unwrap().set_modified(old).unwrap();

        let groups = find_groups(candidates(&[d.to_path_buf()], 1));
        assert_eq!(groups.len(), 1, "{groups:?}");
        assert_eq!(groups[0].len(), 2, "lien physique, fichier caché et node_modules exclus");

        assert!(scan(&[d.to_path_buf()]).is_none(), "sous 1 Mo, rien n'est proposé");
        let big: Vec<u8> = (0..2_000_000u32).map(|i| (i % 253) as u8).collect();
        fs::write(d.join("v1.mov"), &big).unwrap();
        fs::write(d.join("v2.mov"), &big).unwrap();
        File::options().write(true).open(d.join("v1.mov")).unwrap().set_modified(old).unwrap();
        let cat = scan(&[d.to_path_buf()]).unwrap();
        assert_eq!(cat.items.len(), 1);
        assert!(cat.items[0].path.ends_with("v1.mov"), "la plus ancienne est proposée");
        assert!(cat.items[0].keep.as_deref().unwrap().ends_with("v2.mov"));
    }
}
