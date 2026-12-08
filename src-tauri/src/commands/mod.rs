//! Commandes appelées par le frontend. Couche fine : validation + délégation.
//! Les analyses longues tournent hors du fil principal et envoient
//! l'événement `scan-progress`.

use std::collections::HashMap;
use std::path::Path;

use tauri::{AppHandle, Emitter, Manager, State};

use crate::model::{
    ActionPlan, AppInfo, BackendInfo, CleanupCategory, DiskUsage, ExecutionReport, JournalEntry, Leftover,
    Settings, StartupItem, SystemStatus,
};
use crate::safety::executor::{self, Exec};
use crate::safety::settings;
use crate::AppState;

pub mod actions;
pub mod disk;

pub(crate) type CmdResult<T> = Result<T, String>;

/// Vrai si toucher `path` demande les droits administrateur : dossier parent non
/// modifiable, ou dossier lui-même non modifiable (un dossier déplacé met à jour « .. »).
pub(crate) fn needs_admin(path: &Path) -> bool {
    let writable = |p: &Path| {
        std::ffi::CString::new(p.as_os_str().as_encoded_bytes())
            .is_ok_and(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 })
    };
    let Some(parent) = path.parent() else { return true };
    !writable(parent) || (path.symlink_metadata().is_ok_and(|m| m.is_dir()) && !writable(path))
}

/// Durée de validité d'un aperçu : au-delà, le disque a pu changer, il faut le refaire.
pub(crate) const PLAN_TTL: chrono::TimeDelta = chrono::TimeDelta::minutes(30);

/// Vrai si un aperçu préparé à `created` est encore utilisable.
pub(crate) fn fresh(created: chrono::DateTime<chrono::Utc>) -> bool {
    chrono::Utc::now() - created < PLAN_TTL
}

/// Exécute un plan avec le mode simulation en vigueur. Seul chemin vers l'executor.
pub(crate) fn run_plan(st: &AppState, plan: &ActionPlan) -> ExecutionReport {
    let dry_run = st.settings.lock().unwrap().dry_run;
    let trash = st.home.join(".Trash");
    let ctx = Exec { platform: st.platform.as_ref(), guard: &st.guard, journal: &st.journal, backup: &st.backup, trash_dir: &trash };
    executor::execute(&ctx, plan, dry_run)
}

/// Exécute `f` sur un fil dédié avec accès à l'état de l'app.
pub(crate) async fn blocking<T: Send + 'static>(
    app: &AppHandle,
    f: impl FnOnce(&AppHandle, &AppState) -> T + Send + 'static,
) -> CmdResult<T> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<AppState>();
        f(&app, &st)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn backend_info(state: State<'_, AppState>) -> BackendInfo {
    BackendInfo {
        platform: state.platform.name().into(),
        version: env!("CARGO_PKG_VERSION").into(),
        data_dir: state.data_dir.to_string_lossy().into(),
        bundled: std::env::current_exe()
            .is_ok_and(|exe| exe.ancestors().any(|p| p.extension().is_some_and(|e| e == "app"))),
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
pub fn set_dry_run(state: State<'_, AppState>, enabled: bool, confirmation: Option<String>) -> CmdResult<Settings> {
    settings::validate_dry_run_change(enabled, confirmation.as_deref())?;
    let mut s = state.settings.lock().unwrap();
    s.dry_run = enabled;
    settings::save(&state.settings_path, &s).map_err(|e| e.to_string())?;
    state
        .journal
        .record(enabled, "settings.dryRun", None, if enabled { "enabled" } else { "disabled" }, None)
        .map_err(|e| e.to_string())?;
    Ok(s.clone())
}

/// Note que la demande d'accès complet au disque a été montrée (une seule fois).
#[tauri::command]
pub fn mark_access_prompted(state: State<'_, AppState>) -> CmdResult<Settings> {
    let mut s = state.settings.lock().unwrap();
    if !s.access_prompted {
        s.access_prompted = true;
        settings::save(&state.settings_path, &s).map_err(|e| e.to_string())?;
    }
    Ok(s.clone())
}

/// Change la langue des textes produits par le backend. Les résultats déjà en
/// mémoire sont refaits pour suivre la nouvelle langue.
#[tauri::command]
pub fn set_language(state: State<'_, AppState>, language: String) -> CmdResult<Settings> {
    if language != "en" && language != "fr" {
        return Err(format!("unsupported language: {language}"));
    }
    crate::i18n::set_language(&language);
    let s = {
        let mut s = state.settings.lock().unwrap();
        if s.language == language {
            return Ok(s.clone());
        }
        s.language = language;
        settings::save(&state.settings_path, &s).map_err(|e| e.to_string())?;
        s.clone()
    };
    // Rien n'est réanalysé : on retraduit ce qui est déjà en mémoire.
    let fr = crate::i18n::is_french();
    let re = |s: &mut String| *s = crate::i18n::retranslate(s, fr);
    if let Some(apps) = state.apps_cache.lock().unwrap().as_mut() {
        apps.iter_mut().filter_map(|a| a.protection.as_mut()).for_each(re);
    }
    for c in state.cleanup_cache.lock().unwrap().iter_mut() {
        re(&mut c.title);
        re(&mut c.description);
        for i in &mut c.items {
            // Un nom de fichier reste tel quel ; seuls les libellés fabriqués se traduisent.
            let file_name = Path::new(&i.path).file_name().map(|n| n.to_string_lossy() == i.label.as_str());
            if file_name != Some(true) {
                re(&mut i.label);
            }
        }
    }
    disk::relocalize(&state);
    Ok(s)
}

/// Inventaire des apps. Gardé en mémoire ; `refresh` relance l'analyse.
#[tauri::command]
pub async fn list_apps(app: AppHandle, refresh: Option<bool>) -> CmdResult<Vec<AppInfo>> {
    blocking(&app, move |handle, st| {
        if !refresh.unwrap_or(false) {
            if let Some(cached) = st.apps_cache.lock().unwrap().clone() {
                return Ok(cached);
            }
        }
        let started = std::time::Instant::now();
        let emitter = handle.clone();
        let apps = st
            .platform
            .list_apps(&move |p| {
                let _ = emitter.emit("scan-progress", p);
            })
            .map_err(|e| e.to_string())?;
        let _ = st.journal.record(
            st.settings.lock().unwrap().dry_run,
            "scan.apps",
            None,
            "ok",
            Some(format!("{} apps en {:.1} s (lecture seule)", apps.len(), started.elapsed().as_secs_f32())),
        );
        *st.apps_cache.lock().unwrap() = Some(apps.clone());
        Ok(apps)
    })
    .await?
}

#[tauri::command]
pub fn disk_usage(state: State<'_, AppState>) -> CmdResult<DiskUsage> {
    state.platform.disk_usage().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn system_status(state: State<'_, AppState>) -> SystemStatus {
    state.platform.system_status()
}

/// Restes des apps demandées. Tout ce que le garde-fou refuserait est retiré :
/// on ne propose jamais ce qu'on ne pourrait pas supprimer.
#[tauri::command]
pub async fn scan_leftovers(app: AppHandle, app_ids: Vec<String>) -> CmdResult<HashMap<String, Vec<Leftover>>> {
    blocking(&app, move |_, st| {
        let installed = st.apps_cache.lock().unwrap().clone().unwrap_or_default();
        let mut found = st.platform.scan_leftovers(&installed, &app_ids);
        for list in found.values_mut() {
            list.retain(|l| st.guard.check_path(Path::new(&l.path)).is_ok());
        }
        found
    })
    .await
}

#[tauri::command]
pub async fn scan_cleanup(app: AppHandle, refresh: Option<bool>) -> CmdResult<Vec<CleanupCategory>> {
    blocking(&app, move |_, st| {
        // Sans `refresh`, la dernière analyse sert (ex. rechargement après un changement de langue).
        if !refresh.unwrap_or(true) {
            let cached = st.cleanup_cache.lock().unwrap().clone();
            if !cached.is_empty() {
                return cached;
            }
        }
        let installed = st.apps_cache.lock().unwrap().clone();
        let mut cats = st.platform.scan_cleanup(installed.as_deref());
        for c in &mut cats {
            // Vider la Corbeille est une action à part (pas une mise à la Corbeille),
            // et un élément « à faire soi-même » n'est jamais touché.
            if !c.permanent {
                c.items.retain(|i| i.manual.is_some() || st.guard.check_path(Path::new(&i.path)).is_ok());
            }
        }
        cats.retain(|c| !c.items.is_empty());
        // Le nettoyage ne pourra porter que sur ces éléments-là.
        *st.cleanup_cache.lock().unwrap() = cats.clone();
        cats
    })
    .await
}

#[tauri::command]
pub async fn list_startup(app: AppHandle) -> CmdResult<Vec<StartupItem>> {
    blocking(&app, |_, st| {
        let installed = st.apps_cache.lock().unwrap().clone().unwrap_or_default();
        st.platform.list_startup(&installed)
    })
    .await
}

#[tauri::command]
pub fn read_journal(state: State<'_, AppState>, limit: Option<usize>) -> CmdResult<Vec<JournalEntry>> {
    state.journal.read_recent(limit.unwrap_or(200)).map_err(|e| e.to_string())
}

/// Renvoie un plan préparé par le backend pour l'afficher avant confirmation.
#[tauri::command]
pub fn get_plan(state: State<'_, AppState>, plan_id: String) -> CmdResult<ActionPlan> {
    state.plans.lock().unwrap().get(&plan_id).cloned().ok_or_else(|| crate::i18n::tr("plan introuvable ou déjà exécuté").into())
}

/// Exécute un plan préparé par le backend. Le frontend ne peut pas fabriquer
/// de plan : il ne transmet qu'un identifiant. Un plan ne s'exécute qu'une fois.
#[tauri::command]
pub fn execute_plan(state: State<'_, AppState>, plan_id: String) -> CmdResult<ExecutionReport> {
    let plan = state.plans.lock().unwrap().remove(&plan_id).ok_or(crate::i18n::tr("plan introuvable ou déjà exécuté"))?;
    if !fresh(plan.created_at) {
        return Err(crate::i18n::tr("aperçu expiré : préparez-le de nouveau").into());
    }
    Ok(run_plan(&state, &plan))
}
