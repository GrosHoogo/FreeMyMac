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
use crate::safety::{executor, settings};
use crate::AppState;

pub mod disk;

pub(crate) type CmdResult<T> = Result<T, String>;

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
pub async fn scan_cleanup(app: AppHandle) -> CmdResult<Vec<CleanupCategory>> {
    blocking(&app, |_, st| {
        let mut cats = st.platform.scan_cleanup();
        for c in &mut cats {
            // Vider la Corbeille est une action à part (pas une mise à la Corbeille).
            if !c.permanent {
                c.items.retain(|i| st.guard.check_path(Path::new(&i.path)).is_ok());
            }
        }
        cats.retain(|c| !c.items.is_empty());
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
    state.plans.lock().unwrap().get(&plan_id).cloned().ok_or_else(|| "plan introuvable ou déjà exécuté".into())
}

/// Exécute un plan préparé par le backend. Le frontend ne peut pas fabriquer
/// de plan : il ne transmet qu'un identifiant. Un plan ne s'exécute qu'une fois.
#[tauri::command]
pub fn execute_plan(state: State<'_, AppState>, plan_id: String) -> CmdResult<ExecutionReport> {
    let plan = state.plans.lock().unwrap().remove(&plan_id).ok_or("plan introuvable ou déjà exécuté")?;
    let dry_run = state.settings.lock().unwrap().dry_run;
    Ok(executor::execute(state.platform.as_ref(), &state.guard, &state.journal, &plan, dry_run))
}
