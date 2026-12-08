//! Abstraction de tout ce qui touche au système.
//! `macos` lit le vrai Mac ; `mock` sert aux tests et au mode démonstration.
//! Les services ne parlent qu'à ce trait, jamais directement au système.

use std::collections::HashMap;
use std::path::Path;

use crate::model::{AppInfo, CleanupCategory, DiskUsage, Leftover, StartupItem, SystemStatus};

pub use crate::inventory::Progress;

pub mod macos;
pub mod mock;

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("pas encore disponible : {0}")]
    NotImplemented(&'static str),
    #[error("erreur d'entrée/sortie : {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

pub trait Platform: Send + Sync {
    fn name(&self) -> &'static str;

    // --- Lecture seule ---
    fn list_apps(&self, progress: &Progress) -> Result<Vec<AppInfo>, PlatformError>;
    fn disk_usage(&self) -> Result<DiskUsage, PlatformError>;
    /// Octets pris par les volumes cachés du système (démarrage, secours, mémoire
    /// virtuelle, mises à jour) dans le conteneur du disque principal : comptés dans
    /// « utilisé » mais invisibles depuis `/`.
    fn hidden_system_volumes(&self) -> u64 {
        0
    }
    fn exists(&self, path: &Path) -> bool;
    fn system_status(&self) -> SystemStatus;
    /// Restes des apps `targets` (identifiants), parmi l'inventaire `installed`.
    fn scan_leftovers(&self, installed: &[AppInfo], targets: &[String]) -> HashMap<String, Vec<Leftover>>;
    /// `installed` : inventaire des apps s'il est connu (restes d'apps supprimées).
    fn scan_cleanup(&self, installed: Option<&[AppInfo]>) -> Vec<CleanupCategory>;
    fn list_startup(&self, installed: &[AppInfo]) -> Vec<StartupItem>;
    /// Nom du cask Homebrew qui a installé l'app `app_path`, s'il y en a un.
    fn brew_cask_for(&self, _app_path: &Path) -> Option<String> {
        None
    }

    // --- Destructif : à n'appeler QUE depuis `safety::executor` ---
    fn move_to_trash(&self, path: &Path) -> Result<(), PlatformError>;

    /// Supprime définitivement le contenu de `trash` (la Corbeille de l'utilisateur).
    fn empty_trash(&self, _trash: &Path) -> Result<(), PlatformError> {
        Err(PlatformError::NotImplemented("vider la Corbeille"))
    }

    /// `brew uninstall --cask <token>`.
    fn brew_uninstall_cask(&self, _token: &str) -> Result<(), PlatformError> {
        Err(PlatformError::NotImplemented("Homebrew"))
    }

    /// Active ou désactive un service de l'utilisateur (`launchctl`, domaine gui).
    fn set_user_service_enabled(&self, _plist: &Path, _label: &str, _enabled: bool) -> Result<(), PlatformError> {
        Err(PlatformError::NotImplemented("services au démarrage"))
    }

    /// Exécute des opérations avec les droits administrateur, en UNE demande de mot de
    /// passe (fenêtre de macOS). Un résultat par opération, dans l'ordre.
    fn run_privileged(&self, _ops: &[PrivilegedOp]) -> Result<Vec<Result<(), String>>, PlatformError> {
        Err(PlatformError::NotImplemented("droits administrateur"))
    }
}

/// Opération qui demande les droits administrateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrivilegedOp {
    /// Déplace `path` vers la Corbeille de l'utilisateur (`dest` : nom libre dans ~/.Trash).
    MoveToTrash { path: std::path::PathBuf, dest: std::path::PathBuf },
    /// `launchctl enable|disable system/<label>` (puis démarre ou arrête le service).
    SystemService { plist: std::path::PathBuf, label: String, enabled: bool },
}
