//! Sauvegarde des fichiers de réglages (.plist) avant toute modification :
//! l'équivalent macOS de la sauvegarde du registre. Les copies vont dans
//! `<données de BroomMyMac>/backups/<plan>/`, en gardant le chemin d'origine.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub struct Backup {
    root: PathBuf,
}

/// Vrai pour un fichier de réglages à sauvegarder avant de le toucher.
pub fn is_plist(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("plist")) && path.is_file()
}

impl Backup {
    pub fn new(data_dir: &Path) -> Self {
        Self { root: data_dir.join("backups") }
    }

    /// Copie `path` et renvoie l'emplacement de la copie. Le plan sert de dossier.
    pub fn save(&self, plan_id: &str, path: &Path) -> io::Result<PathBuf> {
        if plan_id.is_empty() || plan_id.contains(['/', '.']) {
            return Err(io::Error::other("identifiant de plan invalide"));
        }
        let rel = path.strip_prefix("/").unwrap_or(path);
        let dest = self.root.join(plan_id).join(rel);
        fs::create_dir_all(dest.parent().ok_or_else(|| io::Error::other("chemin sans dossier parent"))?)?;
        fs::copy(path, &dest)?;
        Ok(dest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_with_original_path() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("home/Library/Preferences/com.figma.Desktop.plist");
        fs::create_dir_all(src.parent().unwrap()).unwrap();
        fs::write(&src, b"<plist/>").unwrap();
        let b = Backup::new(&tmp.path().join("data"));
        let dest = b.save("plan-1", &src).unwrap();
        assert!(dest.starts_with(tmp.path().join("data/backups/plan-1")));
        assert!(dest.ends_with("Library/Preferences/com.figma.Desktop.plist"));
        assert_eq!(fs::read(&dest).unwrap(), b"<plist/>");
        assert!(src.exists(), "la sauvegarde ne déplace rien");
    }

    #[test]
    fn refuses_odd_plan_ids() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("a.plist");
        fs::write(&src, b"x").unwrap();
        assert!(Backup::new(tmp.path()).save("../x", &src).is_err());
    }

    #[test]
    fn detects_plists() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("x.PLIST");
        fs::write(&p, b"x").unwrap();
        assert!(is_plist(&p));
        assert!(!is_plist(tmp.path()));
    }
}
