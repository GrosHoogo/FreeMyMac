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
    fn scan_cleanup(&self) -> Vec<CleanupCategory>;
    fn list_startup(&self, installed: &[AppInfo]) -> Vec<StartupItem>;

    // --- Destructif : à n'appeler QUE depuis `safety::executor` ---
    fn move_to_trash(&self, path: &Path) -> Result<(), PlatformError>;
}
