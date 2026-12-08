//! Plateforme simulée : données fictives partagées avec le frontend
//! (`src/mocks/apps.json`). N'écrit jamais sur le disque.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::{Platform, PlatformError, Progress};
use crate::model::{AppInfo, CleanupCategory, DiskUsage, Leftover, StartupItem, SystemStatus};

const MOCK_APPS: &str = include_str!("../../../src/mocks/apps.json");

pub struct MockPlatform {
    apps: Vec<AppInfo>,
    /// Chemins « envoyés à la corbeille » (uniquement en mémoire).
    pub trashed: Mutex<Vec<PathBuf>>,
}

impl MockPlatform {
    pub fn new() -> Self {
        let apps: Vec<AppInfo> =
            serde_json::from_str(MOCK_APPS).expect("src/mocks/apps.json invalide");
        Self { apps, trashed: Mutex::new(Vec::new()) }
    }
}

impl Default for MockPlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl Platform for MockPlatform {
    fn name(&self) -> &'static str {
        "mock"
    }

    fn list_apps(&self, _progress: &Progress) -> Result<Vec<AppInfo>, PlatformError> {
        Ok(self.apps.clone())
    }

    fn system_status(&self) -> SystemStatus {
        SystemStatus { full_disk_access: false }
    }

    // Les données fictives de restes, nettoyage et démarrage vivent côté frontend
    // (src/mocks/system.ts) ; le mock Rust reste vide.
    fn scan_leftovers(&self, _installed: &[AppInfo], _targets: &[String]) -> HashMap<String, Vec<Leftover>> {
        HashMap::new()
    }

    fn scan_cleanup(&self, _installed: Option<&[AppInfo]>) -> Vec<CleanupCategory> {
        Vec::new()
    }

    fn list_startup(&self, _installed: &[AppInfo]) -> Vec<StartupItem> {
        Vec::new()
    }

    fn disk_usage(&self) -> Result<DiskUsage, PlatformError> {
        Ok(DiskUsage { total_bytes: 994_662_584_320, free_bytes: 118_111_600_640 })
    }

    fn exists(&self, path: &Path) -> bool {
        let trashed = self.trashed.lock().unwrap();
        !trashed.iter().any(|p| path.starts_with(p))
            && self.apps.iter().any(|a| path.starts_with(&a.path))
    }

    fn move_to_trash(&self, path: &Path) -> Result<(), PlatformError> {
        self.trashed.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_data_parses() {
        let p = MockPlatform::new();
        let apps = p.list_apps(&|_| {}).unwrap();
        assert!(apps.len() >= 15);
        // Les identifiants doivent être uniques.
        let mut ids: Vec<_> = apps.iter().map(|a| a.id.clone()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), apps.len());
    }
}
