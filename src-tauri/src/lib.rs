pub mod commands;
pub mod i18n;
pub mod inventory;
pub mod model;
pub mod platform;
pub mod safety;
pub mod scan;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::Manager;

use model::{ActionPlan, AppInfo, Settings};
use platform::Platform;
use safety::{guard::Guard, journal::Journal, settings};

pub struct AppState {
    pub platform: Arc<dyn Platform>,
    pub guard: Guard,
    pub journal: Journal,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub data_dir: PathBuf,
    /// Plans préparés et en attente de confirmation, indexés par id.
    pub plans: Mutex<HashMap<String, ActionPlan>>,
    /// Dernier inventaire (évite de tout réanalyser à chaque écran).
    pub apps_cache: Mutex<Option<Vec<AppInfo>>>,
    pub home: PathBuf,
    /// Analyse du disque complet : arbre en mémoire et analyse en cours.
    pub disk: Mutex<commands::disk::DiskState>,
    /// Sauvegarde des .plist avant modification.
    pub backup: safety::backup::Backup,
    /// Dernière analyse de nettoyage : seuls ses éléments peuvent être nettoyés.
    pub cleanup_cache: Mutex<Vec<model::CleanupCategory>>,
    /// Désinstallations préparées, en attente de confirmation.
    pub uninstalls: Mutex<HashMap<String, (chrono::DateTime<chrono::Utc>, model::UninstallPreview)>>,
}

/// L'app s'appelait BroomMyMac (`app.broommymac`) : on reprend son journal,
/// ses réglages et ses sauvegardes une seule fois, en déplaçant le dossier.
fn migrate_old_data_dir(data_dir: &std::path::Path) {
    let Some(old) = data_dir.parent().map(|p| p.join("app.broommymac")) else { return };
    if old.is_dir() && !data_dir.exists() {
        let _ = std::fs::rename(&old, data_dir);
    }
}

/// Le vrai Mac par défaut. `FREEMYMAC_PLATFORM=mock` affiche les données fictives.
fn select_platform(home: &std::path::Path, data_dir: &std::path::Path) -> Arc<dyn Platform> {
    match std::env::var("FREEMYMAC_PLATFORM").as_deref() {
        Ok("mock") => Arc::new(platform::mock::MockPlatform::new()),
        _ => Arc::new(platform::macos::MacPlatform { home: home.to_path_buf(), data_dir: data_dir.to_path_buf() }),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default().level(log::LevelFilter::Info).build(),
                )?;
            }
            let data_dir = app.path().app_data_dir()?;
            migrate_old_data_dir(&data_dir);
            // Ancien cache d'icônes : il a pu recevoir des copies d'images hors des apps.
            let _ = std::fs::remove_dir_all(data_dir.join("icons"));
            std::fs::create_dir_all(&data_dir)?;
            let home = app.path().home_dir()?;
            let settings_path = data_dir.join("settings.json");
            let journal = Journal::new(data_dir.join("journal.jsonl"));
            let s = settings::load(&settings_path);
            i18n::set_language(&s.language);
            let platform = select_platform(&home, &data_dir);
            let guard = Guard::new(&home, &data_dir);
            let _ = journal.record(
                s.dry_run,
                "app.start",
                None,
                "ok",
                Some(format!(
                    "plateforme : {} · accès complet au disque : {}",
                    platform.name(),
                    if platform.system_status().full_disk_access { "oui" } else { "non" }
                )),
            );
            let backup = safety::backup::Backup::new(&data_dir);
            app.manage(AppState {
                platform,
                guard,
                journal,
                settings: Mutex::new(s),
                settings_path,
                data_dir,
                plans: Mutex::new(HashMap::new()),
                apps_cache: Mutex::new(None),
                home,
                disk: Mutex::new(Default::default()),
                backup,
                cleanup_cache: Mutex::new(Vec::new()),
                uninstalls: Mutex::new(HashMap::new()),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::backend_info,
            commands::get_settings,
            commands::set_dry_run,
            commands::list_apps,
            commands::disk_usage,
            commands::system_status,
            commands::scan_leftovers,
            commands::scan_cleanup,
            commands::list_startup,
            commands::read_journal,
            commands::get_plan,
            commands::execute_plan,
            commands::disk::disk_scan_start,
            commands::disk::disk_scan_cancel,
            commands::disk::disk_scan_progress,
            commands::disk::disk_summary,
            commands::set_language,
            commands::disk::disk_children,
            commands::disk::disk_plan_trash,
            commands::disk::disk_forget,
            commands::disk::reveal_in_finder,
            commands::disk::open_full_disk_access_settings,
            commands::disk::reveal_self,
            commands::disk::revoke_full_disk_access,
            commands::disk::open_app_bundle,
            commands::mark_access_prompted,
            commands::actions::prepare_uninstall,
            commands::actions::execute_uninstall,
            commands::actions::execute_cleanup,
            commands::actions::set_startup_enabled,
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de FreeMyMac");
}
