//! Réglages persistés. Le dry run est actif par défaut et ne se désactive
//! qu'avec une phrase de confirmation explicite.

use std::fs;
use std::io;
use std::path::Path;

use crate::model::Settings;

/// Phrase à taper pour désactiver le mode simulation.
pub const DISABLE_DRY_RUN_PHRASE: &str = "JE COMPRENDS";

pub fn load(path: &Path) -> Settings {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(settings).map_err(io::Error::other)?)?;
    fs::rename(tmp, path)
}

/// Vérifie qu'un changement de dry run est autorisé.
pub fn validate_dry_run_change(enable: bool, confirmation: Option<&str>) -> Result<(), String> {
    if enable {
        return Ok(()); // Réactiver la simulation est toujours permis.
    }
    match confirmation {
        Some(c) if c.trim() == DISABLE_DRY_RUN_PHRASE => Ok(()),
        _ => Err(format!(
            "Pour désactiver la simulation, tapez « {DISABLE_DRY_RUN_PHRASE} »."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dry_run_is_on_by_default() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(load(&tmp.path().join("absent.json")).dry_run);
        fs::write(tmp.path().join("bad.json"), "pas du json").unwrap();
        assert!(load(&tmp.path().join("bad.json")).dry_run);
    }

    #[test]
    fn save_and_reload() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("settings.json");
        save(&p, &Settings { dry_run: false }).unwrap();
        assert!(!load(&p).dry_run);
    }

    #[test]
    fn disabling_dry_run_requires_phrase() {
        assert!(validate_dry_run_change(true, None).is_ok());
        assert!(validate_dry_run_change(false, None).is_err());
        assert!(validate_dry_run_change(false, Some("oui")).is_err());
        assert!(validate_dry_run_change(false, Some("JE COMPRENDS")).is_ok());
    }
}
