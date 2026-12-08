//! Désinstallation, nettoyage et démarrage : le backend prépare chaque plan à partir
//! de ses propres analyses ; le frontend ne transmet que des identifiants, et ne
//! peut que retirer des éléments d'un plan, jamais en ajouter.

use crate::i18n::{tr, trf};
use std::path::Path;

use tauri::AppHandle;

use super::{CmdResult, blocking, needs_admin, run_plan};
use crate::model::{
    ActionKind, ActionOutcome, ActionPlan, AppInfo, AppSource, ExecutionReport, OutcomeStatus, PlannedAction, RefusedApp,
    StartupChange, StartupKind, StartupScope, UninstallMethod, UninstallPreview, UninstallTarget,
};

fn action(kind: ActionKind, target: &str, size: Option<u64>, reason: &str, admin: bool) -> PlannedAction {
    PlannedAction {
        id: uuid::Uuid::new_v4().to_string(),
        kind,
        target: target.into(),
        bundle_id: None,
        size_bytes: size,
        reason: reason.into(),
        needs_admin: admin,
        argument: None,
    }
}

/// Comment désinstaller `app` : Corbeille, Homebrew, ou à laisser à son lanceur.
pub fn method_for(app: &AppInfo, cask: Option<String>) -> UninstallMethod {
    match app.source {
        AppSource::Steam => UninstallMethod::Launcher { label: "Steam".into() },
        AppSource::Epic => UninstallMethod::Launcher { label: "Epic Games Launcher".into() },
        AppSource::Homebrew => match cask {
            Some(token) => UninstallMethod::Brew { command: format!("brew uninstall --cask {token}") },
            None => UninstallMethod::Trash,
        },
        _ if app.publisher.as_deref() == Some("Adobe") && app.source == AppSource::Pkg => {
            UninstallMethod::Vendor { label: tr("Désinstalleur Adobe Creative Cloud").into() }
        }
        _ => UninstallMethod::Trash,
    }
}

/// Aperçu : méthode, restes trouvés (déjà filtrés par le garde-fou) et refus.
#[tauri::command]
pub async fn prepare_uninstall(app: AppHandle, app_ids: Vec<String>) -> CmdResult<UninstallPreview> {
    blocking(&app, move |_, st| {
        let installed = st.apps_cache.lock().unwrap().clone().unwrap_or_default();
        let chosen: Vec<&AppInfo> = installed.iter().filter(|a| app_ids.contains(&a.id)).collect();
        let mut refused = Vec::new();
        let mut allowed = Vec::new();
        for a in chosen {
            let launcher = matches!(a.source, AppSource::Steam | AppSource::Epic);
            let why = a.protection.clone().or_else(|| {
                // Les jeux ne sont pas désinstallés ici : leur dossier est géré par le lanceur.
                (!launcher).then(|| st.guard.check_path(Path::new(&a.path)).err().map(|r| r.0)).flatten()
            });
            match why {
                Some(reason) => refused.push(RefusedApp { app: a.clone(), reason }),
                None => allowed.push(a.clone()),
            }
        }
        let ids: Vec<String> = allowed.iter().map(|a| a.id.clone()).collect();
        let mut found = st.platform.scan_leftovers(&installed, &ids);
        let targets = allowed
            .into_iter()
            .map(|a| {
                let mut leftovers = found.remove(&a.id).unwrap_or_default();
                leftovers.retain(|l| st.guard.check_path(Path::new(&l.path)).is_ok());
                let cask = if a.source == AppSource::Homebrew { st.platform.brew_cask_for(Path::new(&a.path)) } else { None };
                UninstallTarget { method: method_for(&a, cask), leftovers, app: a }
            })
            .collect();
        let preview = UninstallPreview { plan_id: uuid::Uuid::new_v4().to_string(), targets, refused };
        let mut pending = st.uninstalls.lock().unwrap();
        pending.retain(|_, (at, _)| super::fresh(*at));
        pending.insert(preview.plan_id.clone(), (chrono::Utc::now(), preview.clone()));
        preview
    })
    .await
}

/// Construit le plan d'une désinstallation, en ne gardant que les restes cochés.
pub fn uninstall_actions(preview: &UninstallPreview, leftover_ids: &[String]) -> (Vec<PlannedAction>, Vec<ActionOutcome>) {
    let mut actions = Vec::new();
    let mut manual = Vec::new();
    for t in &preview.targets {
        let app = &t.app;
        let mut main = match &t.method {
            UninstallMethod::Trash => Some(action(ActionKind::MoveToTrash, &app.path, app.size_bytes, "app désinstallée", needs_admin(Path::new(&app.path)))),
            UninstallMethod::Brew { command } => {
                let mut a = action(ActionKind::BrewUninstallCask, &app.path, app.size_bytes, "app installée par Homebrew", false);
                a.argument = command.rsplit(' ').next().map(String::from);
                Some(a)
            }
            UninstallMethod::Vendor { label } | UninstallMethod::Launcher { label } => {
                manual.push(ActionOutcome {
                    action_id: uuid::Uuid::new_v4().to_string(),
                    target: app.path.clone(),
                    status: OutcomeStatus::Refused,
                    message: Some(trf("à désinstaller avec {label}", &[("label", label)])),
                });
                None
            }
        };
        if let Some(a) = main.as_mut() {
            a.bundle_id = app.bundle_id.clone();
            actions.push(a.clone());
        }
        for l in t.leftovers.iter().filter(|l| leftover_ids.contains(&l.id)) {
            let mut a = action(ActionKind::MoveToTrash, &l.path, Some(l.size_bytes), &l.reason, l.needs_admin || needs_admin(Path::new(&l.path)));
            a.bundle_id = app.bundle_id.clone();
            actions.push(a);
        }
    }
    (actions, manual)
}

#[tauri::command]
pub async fn execute_uninstall(app: AppHandle, plan_id: String, leftover_ids: Vec<String>) -> CmdResult<ExecutionReport> {
    blocking(&app, move |_, st| {
        let (at, preview) = st.uninstalls.lock().unwrap().remove(&plan_id).ok_or(tr("plan introuvable ou déjà exécuté"))?;
        if !super::fresh(at) {
            return Err(tr("aperçu expiré : préparez-le de nouveau").into());
        }
        let (actions, manual) = uninstall_actions(&preview, &leftover_ids);
        let names: Vec<&str> = preview.targets.iter().map(|t| t.app.name.as_str()).collect();
        let plan = ActionPlan::new(format!("Désinstallation : {}", names.join(", ")), actions);
        let mut report = run_plan(st, &plan);
        report.outcomes.extend(manual);
        // L'inventaire en mémoire ne doit plus montrer ce qui est parti.
        let gone: Vec<&str> = report.outcomes.iter().filter(|o| o.status == OutcomeStatus::Done).map(|o| o.target.as_str()).collect();
        if let Some(apps) = st.apps_cache.lock().unwrap().as_mut() {
            apps.retain(|a| !gone.contains(&a.path.as_str()));
        }
        Ok(report)
    })
    .await?
}

/// Nettoyage : uniquement des éléments de la dernière analyse (`scan_cleanup`).
#[tauri::command]
pub async fn execute_cleanup(app: AppHandle, item_ids: Vec<String>) -> CmdResult<ExecutionReport> {
    blocking(&app, move |_, st| {
        let cats = st.cleanup_cache.lock().unwrap().clone();
        let mut actions = Vec::new();
        for c in &cats {
            // Un élément « à faire soi-même » (Docker) n'est jamais exécuté.
            for i in c.items.iter().filter(|i| i.manual.is_none() && item_ids.contains(&i.id)) {
                actions.push(if c.permanent {
                    action(ActionKind::EmptyTrash, &i.path, Some(i.size_bytes), &c.title, false)
                } else {
                    action(ActionKind::MoveToTrash, &i.path, Some(i.size_bytes), &c.title, c.needs_admin || needs_admin(Path::new(&i.path)))
                });
            }
        }
        if actions.is_empty() {
            return Err(tr("aucun élément de la dernière analyse : relancez-la").to_string());
        }
        let report = run_plan(st, &ActionPlan::new("Nettoyage", actions));
        // Ce qui est parti disparaît de la liste.
        let gone: Vec<&str> = report.outcomes.iter().filter(|o| o.status == OutcomeStatus::Done).map(|o| o.target.as_str()).collect();
        for c in st.cleanup_cache.lock().unwrap().iter_mut() {
            c.items.retain(|i| !gone.contains(&i.path.as_str()));
        }
        Ok(report)
    })
    .await?
}

/// Label launchd lu dans le .plist (le nom du fichier à défaut).
fn launchd_label(plist: &Path) -> Option<String> {
    let from_file = plist::Value::from_file(plist)
        .ok()
        .and_then(|v| v.as_dictionary().and_then(|d| d.get("Label")).and_then(|l| l.as_string().map(String::from)));
    from_file.or_else(|| plist.file_stem().map(|s| s.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn set_startup_enabled(app: AppHandle, id: String, enabled: bool) -> CmdResult<StartupChange> {
    blocking(&app, move |_, st| {
        let installed = st.apps_cache.lock().unwrap().clone().unwrap_or_default();
        let items = st.platform.list_startup(&installed);
        let item = items.into_iter().find(|i| i.id == id).ok_or(tr("élément introuvable"))?;
        let path = Path::new(&item.path);
        let mut a = action(
            if enabled { ActionKind::EnableStartup } else { ActionKind::DisableStartup },
            &item.path,
            None,
            if enabled { "réactivé au démarrage" } else { "désactivé au démarrage" },
            // Seuls les LaunchDaemons vivent dans le domaine `system` (droits administrateur).
            // Les agents de /Library/LaunchAgents tournent dans la session de l'utilisateur :
            // ils se règlent dans `gui/<uid>`, comme ceux de ~/Library/LaunchAgents.
            item.scope == StartupScope::System && item.kind == StartupKind::LaunchDaemon,
        );
        a.argument = launchd_label(path);
        let report = run_plan(st, &ActionPlan::new(format!("Démarrage : {}", item.name), vec![a]));
        let outcome = report.outcomes.into_iter().next().ok_or(tr("aucun résultat"))?;
        // L'état affiché est celui que macOS rapporte maintenant.
        let item = st.platform.list_startup(&installed).into_iter().find(|i| i.id == id).unwrap_or(item);
        Ok(StartupChange { item, outcome })
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AppCategory, Confidence, Leftover, LeftoverKind};

    fn app(source: AppSource, publisher: Option<&str>) -> AppInfo {
        AppInfo {
            id: "a".into(),
            name: "Figma".into(),
            bundle_id: Some("com.figma.Desktop".into()),
            publisher: publisher.map(String::from),
            version: None,
            path: "/Applications/Figma.app".into(),
            size_bytes: Some(100),
            size_is_estimate: false,
            installed_at: None,
            last_used_at: None,
            last_used_source: None,
            source,
            category: AppCategory::Other,
            icon: None,
            accent_color: None,
            protection: None,
        }
    }

    fn leftover(id: &str) -> Leftover {
        Leftover {
            id: id.into(),
            app_id: "a".into(),
            path: format!("/Users/u/Library/Caches/{id}"),
            kind: LeftoverKind::Caches,
            size_bytes: 10,
            confidence: Confidence::High,
            reason: "cache".into(),
            needs_admin: false,
        }
    }

    #[test]
    fn methods_by_source() {
        assert_eq!(method_for(&app(AppSource::Manual, None), None), UninstallMethod::Trash);
        assert_eq!(
            method_for(&app(AppSource::Homebrew, None), Some("figma".into())),
            UninstallMethod::Brew { command: "brew uninstall --cask figma".into() }
        );
        assert_eq!(method_for(&app(AppSource::Homebrew, None), None), UninstallMethod::Trash);
        assert!(matches!(method_for(&app(AppSource::Steam, None), None), UninstallMethod::Launcher { .. }));
        assert!(matches!(method_for(&app(AppSource::Pkg, Some("Adobe")), None), UninstallMethod::Vendor { .. }));
    }

    #[test]
    fn only_checked_leftovers_from_the_preview_are_planned() {
        let preview = UninstallPreview {
            plan_id: "p".into(),
            targets: vec![UninstallTarget {
                app: app(AppSource::Homebrew, None),
                method: UninstallMethod::Brew { command: "brew uninstall --cask figma".into() },
                leftovers: vec![leftover("x"), leftover("y")],
            }],
            refused: vec![],
        };
        // « z » n'est pas dans l'aperçu : il est ignoré.
        let (actions, manual) = uninstall_actions(&preview, &["y".into(), "z".into()]);
        assert!(manual.is_empty());
        assert_eq!(actions.len(), 2);
        assert_eq!(actions[0].kind, ActionKind::BrewUninstallCask);
        assert_eq!(actions[0].argument.as_deref(), Some("figma"));
        assert_eq!(actions[1].target, "/Users/u/Library/Caches/y");
        assert!(actions.iter().all(|a| a.bundle_id.as_deref() == Some("com.figma.Desktop")));
    }

    #[test]
    fn launcher_games_are_reported_not_deleted() {
        let preview = UninstallPreview {
            plan_id: "p".into(),
            targets: vec![UninstallTarget {
                app: app(AppSource::Steam, None),
                method: UninstallMethod::Launcher { label: "Steam".into() },
                leftovers: vec![],
            }],
            refused: vec![],
        };
        let (actions, manual) = uninstall_actions(&preview, &[]);
        assert!(actions.is_empty());
        assert_eq!(manual[0].status, OutcomeStatus::Refused);
        assert!(manual[0].message.as_deref().unwrap().contains("Steam"));
    }
}
