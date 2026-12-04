//! Disque complet : analyse en arrière-plan, exploration de l'arbre, et
//! préparation d'une mise à la Corbeille. Rien n'est supprimé ici : la
//! suppression passe par `execute_plan` (garde-fou, simulation, journal).

use crate::i18n::{tr, trf};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use tauri::{AppHandle, Emitter, Manager, State};

use super::{CmdResult, blocking, needs_admin};
use crate::AppState;
use crate::model::{
    ActionKind, ActionPlan, DiskEntry, DiskEntryKind, DiskScanProgress, DiskSummary, PlannedAction, RefusedPath,
    TrashPreview,
};
use crate::safety::guard::Guard;
use crate::scan::disktree::{Node, Scanner, categories, relative};

/// Au-delà, les plus petits éléments d'un dossier sont regroupés dans l'explorateur.
const MAX_LISTED: usize = 400;

#[derive(Default)]
pub struct DiskState {
    pub root: PathBuf,
    pub tree: Option<Node>,
    pub summary: Option<DiskSummary>,
    /// Présent pendant une analyse.
    pub scanner: Option<Arc<Scanner>>,
}

fn timestamp(secs: Option<i64>) -> Option<DateTime<Utc>> {
    secs.and_then(|s| DateTime::from_timestamp(s, 0))
}

fn entry(node: &Node, path: &Path, guard: &Guard) -> DiskEntry {
    let others = node.kind == DiskEntryKind::Others;
    DiskEntry {
        path: if others { format!("{}#petits", path.parent().unwrap_or(path).display()) } else { path.display().to_string() },
        name: node.name.clone(),
        kind: node.kind,
        size_bytes: node.size,
        items: node.items,
        modified_at: timestamp(node.modified),
        has_children: !node.children.is_empty(),
        unreadable: node.unreadable,
        protection: if others {
            Some("regroupement de petits fichiers : ouvrez le dossier dans le Finder pour les trier".into())
        } else {
            guard.check_path(path).err().map(|r| r.0)
        },
    }
}

fn summarize(st: &AppState, root: &Path, tree: &Node, files: u64, unreadable: u64, ms: u64, cancelled: bool) -> DiskSummary {
    let disk = st.platform.disk_usage().ok();
    let total = disk.as_ref().map_or(0, |d| d.total_bytes);
    let used = disk.map_or(0, |d| d.total_bytes - d.free_bytes);
    DiskSummary {
        root: root.display().to_string(),
        total_bytes: total,
        used_bytes: used,
        scanned_bytes: tree.size,
        files,
        unreadable_dirs: unreadable,
        duration_ms: ms,
        finished_at: Utc::now(),
        cancelled,
        categories: categories(tree, root, &st.home, used, if root == Path::new("/") { st.platform.hidden_system_volumes() } else { 0 }),
    }
}

/// Lance l'analyse en arrière-plan. Progression : `disk-scan-progress` ;
/// fin : `disk-scan-done` (résumé).
#[tauri::command]
pub fn disk_scan_start(app: AppHandle, state: State<'_, AppState>, root: Option<String>) -> CmdResult<()> {
    if state.platform.name() == "mock" {
        return Err(tr("analyse du disque indisponible en mode démonstration").into());
    }
    let root = PathBuf::from(root.unwrap_or_else(|| "/".into()));
    if !root.is_absolute() || !root.is_dir() {
        return Err("dossier introuvable".into());
    }
    let fda = state.platform.system_status().full_disk_access;
    let scanner = Arc::new(Scanner::new(&root, &state.home, fda));
    {
        let mut d = state.disk.lock().unwrap();
        if d.scanner.is_some() {
            return Err(tr("une analyse est déjà en cours").into());
        }
        d.scanner = Some(scanner.clone());
    }

    let done = Arc::new(AtomicBool::new(false));
    // Progression toutes les 250 ms.
    {
        let (app, scanner, done) = (app.clone(), scanner.clone(), done.clone());
        std::thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                let _ = app.emit("disk-scan-progress", scanner.progress());
                std::thread::sleep(Duration::from_millis(250));
            }
        });
    }
    std::thread::spawn(move || {
        let started = Instant::now();
        let tree = scanner.scan(&root);
        done.store(true, Ordering::Relaxed);
        let st = app.state::<AppState>();
        let summary = summarize(
            &st,
            &root,
            &tree,
            scanner.files(),
            scanner.unreadable_dirs(),
            started.elapsed().as_millis() as u64,
            scanner.cancelled(),
        );
        let shown_root = root.display().to_string();
        let _ = st.journal.record(
            st.settings.lock().unwrap().dry_run,
            "scan.disk",
            Some(&shown_root),
            if summary.cancelled { "cancelled" } else { "ok" },
            Some(format!(
                "{} fichiers, {:.1} Go mesurés en {:.0} s, {} dossiers illisibles (lecture seule, accès complet : {})",
                summary.files,
                summary.scanned_bytes as f64 / 1e9,
                summary.duration_ms as f64 / 1000.0,
                summary.unreadable_dirs,
                if fda { "oui" } else { "non" },
            )),
        );
        {
            let mut d = st.disk.lock().unwrap();
            d.scanner = None;
            // Une analyse annulée ne remplace pas un arbre complet existant.
            if !summary.cancelled || d.tree.is_none() {
                d.root = root;
                d.tree = Some(tree);
                d.summary = Some(summary.clone());
            }
        }
        let _ = app.emit("disk-scan-done", summary);
    });
    Ok(())
}

#[tauri::command]
pub fn disk_scan_cancel(state: State<'_, AppState>) {
    if let Some(s) = &state.disk.lock().unwrap().scanner {
        s.cancel();
    }
}

/// Progression si une analyse est en cours (pour retrouver l'écran après navigation).
#[tauri::command]
pub fn disk_scan_progress(state: State<'_, AppState>) -> Option<DiskScanProgress> {
    state.disk.lock().unwrap().scanner.as_ref().map(|s| s.progress())
}

#[tauri::command]
pub fn disk_summary(state: State<'_, AppState>) -> Option<DiskSummary> {
    state.disk.lock().unwrap().summary.clone()
}

/// Contenu d'un dossier de l'arbre, du plus gros au plus petit.
#[tauri::command]
pub fn disk_children(state: State<'_, AppState>, path: String) -> CmdResult<Vec<DiskEntry>> {
    let d = state.disk.lock().unwrap();
    let tree = d.tree.as_ref().ok_or("aucune analyse du disque")?;
    let path = PathBuf::from(path);
    let rel = relative(&d.root, &path).ok_or("chemin hors de l'analyse")?;
    let node = tree.find(&rel).ok_or(tr("élément introuvable dans l'analyse"))?;
    let mut out: Vec<DiskEntry> = node
        .children
        .iter()
        .take(MAX_LISTED)
        .map(|c| entry(c, &path.join(&c.name), &state.guard))
        .collect();
    if node.children.len() > MAX_LISTED {
        let rest = &node.children[MAX_LISTED..];
        out.push(DiskEntry {
            path: format!("{}#reste", path.display()),
            name: trf("{n} autres éléments", &[("n", &rest.len())]),
            kind: DiskEntryKind::Others,
            size_bytes: rest.iter().map(|c| c.size).sum(),
            items: rest.iter().map(|c| c.items).sum(),
            modified_at: None,
            has_children: false,
            unreadable: false,
            protection: Some(tr("trop d'éléments pour être listés un par un : ouvrez le dossier dans le Finder").into()),
        });
    }
    Ok(out)
}

/// Retire les chemins déjà couverts par un dossier parent choisi.
pub fn without_nested(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.sort();
    paths.dedup();
    let mut out: Vec<PathBuf> = Vec::new();
    for p in paths {
        if !out.iter().any(|kept| p.starts_with(kept)) {
            out.push(p);
        }
    }
    out
}

/// Prépare (sans rien exécuter) la mise à la Corbeille des éléments choisis.
/// Le plan est gardé côté backend : le frontend n'en transmet que l'identifiant.
#[tauri::command]
pub fn disk_plan_trash(state: State<'_, AppState>, paths: Vec<String>) -> CmdResult<TrashPreview> {
    let d = state.disk.lock().unwrap();
    let tree = d.tree.as_ref().ok_or("aucune analyse du disque")?;
    let mut actions = Vec::new();
    let mut refused = Vec::new();
    for path in without_nested(paths.into_iter().map(PathBuf::from).collect()) {
        let shown = path.display().to_string();
        let size = relative(&d.root, &path).and_then(|r| tree.find(&r)).map(|n| n.size);
        // Une app choisie ici garde la protection des apps (Safari, Xcode CLT…).
        let bundle_id = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("app"))
            .then(|| crate::inventory::bundles::read_bundle(&path).and_then(|b| b.bundle_id))
            .flatten();
        let action = PlannedAction {
            id: uuid::Uuid::new_v4().to_string(),
            kind: ActionKind::MoveToTrash,
            target: shown.clone(),
            bundle_id,
            size_bytes: size,
            reason: "choisi dans l'explorateur du disque".into(),
            needs_admin: needs_admin(&path),
            argument: None,
        };
        let verdict = state.guard.check_action(&action).and_then(|()| {
            if action.needs_admin { state.guard.check_admin_target(&path) } else { Ok(()) }
        });
        if let Err(r) = verdict {
            refused.push(RefusedPath { path: shown, reason: r.0 });
            continue;
        }
        if size.is_none() || !state.platform.exists(&path) {
            refused.push(RefusedPath { path: shown, reason: tr("introuvable (déjà supprimé ?)").into() });
            continue;
        }
        actions.push(action);
    }
    drop(d);
    let total_bytes = actions.iter().filter_map(|a| a.size_bytes).sum();
    let plan = ActionPlan::new("Mise à la Corbeille depuis le disque", actions.clone());
    let plan_id = plan.id.clone();
    let mut plans = state.plans.lock().unwrap();
    plans.retain(|_, p| super::fresh(p.created_at));
    plans.insert(plan_id.clone(), plan);
    Ok(TrashPreview { plan_id, actions, refused, total_bytes })
}

/// Retire de l'arbre les éléments réellement mis à la Corbeille, et renvoie le
/// résumé recalculé (sans réanalyser le disque).
#[tauri::command]
pub async fn disk_forget(app: AppHandle, paths: Vec<String>) -> CmdResult<Option<DiskSummary>> {
    blocking(&app, move |_, st| {
        let mut d = st.disk.lock().unwrap();
        let root = d.root.clone();
        let Some(tree) = d.tree.as_mut() else { return None };
        for p in &paths {
            if let Some(rel) = relative(&root, Path::new(p)) {
                tree.remove(&rel);
            }
        }
        let tree = d.tree.as_ref()?;
        let old = d.summary.clone()?;
        let s = summarize(st, &root, tree, old.files, old.unreadable_dirs, old.duration_ms, old.cancelled);
        d.summary = Some(s.clone());
        Some(s)
    })
    .await
}

/// Refait le résumé en mémoire (catégories) dans la langue choisie.
pub(crate) fn relocalize(st: &AppState) {
    let mut d = st.disk.lock().unwrap();
    let (Some(tree), Some(old)) = (d.tree.as_ref(), d.summary.clone()) else { return };
    let s = summarize(st, &d.root, tree, old.files, old.unreadable_dirs, old.duration_ms, old.cancelled);
    d.summary = Some(s);
}

/// Montre l'élément dans le Finder (ne modifie rien).
#[tauri::command]
pub fn reveal_in_finder(path: String) -> CmdResult<()> {
    let p = Path::new(&path);
    if !p.is_absolute() || p.symlink_metadata().is_err() {
        return Err(tr("élément introuvable").into());
    }
    std::process::Command::new("/usr/bin/open").arg("-R").arg(p).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Ouvre Réglages Système › Confidentialité et sécurité › Accès complet au disque.
/// FreeMyMac ne peut pas s'accorder l'accès lui-même : c'est à l'utilisateur de cocher.
#[tauri::command]
pub fn open_full_disk_access_settings() -> CmdResult<()> {
    std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// En développement (`npm run tauri dev`), ouvre `FreeMyMac.app` compilée à côté du
/// programme (`target/debug/bundle/macos/`) : c'est elle que macOS autorise.
#[tauri::command]
pub fn open_app_bundle() -> CmdResult<()> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let bundle = exe
        .parent()
        .map(|d| d.join("bundle/macos/FreeMyMac.app"))
        .filter(|b| b.join("Contents/MacOS").is_dir())
        .ok_or_else(|| tr("FreeMyMac.app introuvable : lancez « npm run app ».").to_string())?;
    std::process::Command::new("/usr/bin/open").arg(&bundle).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Retire l'accès complet au disque accordé à FreeMyMac (`tccutil reset`).
/// Ne touche qu'à l'autorisation de FreeMyMac, jamais à celles des autres apps.
/// Renvoie l'état relu ; si macOS refuse, l'utilisateur passe par les Réglages.
#[tauri::command]
pub fn revoke_full_disk_access(app: AppHandle, state: State<'_, AppState>) -> CmdResult<crate::model::SystemStatus> {
    if state.platform.name() == "mock" {
        return Err(tr("indisponible en mode démonstration").into());
    }
    let id = app.config().identifier.clone();
    let out = std::process::Command::new("/usr/bin/tccutil")
        .args(["reset", "SystemPolicyAllFiles", &id])
        .output()
        .map_err(|e| e.to_string())?;
    let ok = out.status.success();
    let _ = state.journal.record(
        state.settings.lock().unwrap().dry_run,
        "access.revoke",
        None,
        if ok { "ok" } else { "failed" },
        (!ok).then(|| String::from_utf8_lossy(&out.stderr).trim().to_string()),
    );
    if !ok {
        return Err(tr("macOS n'a pas pu retirer l'accès : désactivez FreeMyMac dans les Réglages.").into());
    }
    Ok(state.platform.system_status())
}

/// Montre FreeMyMac lui-même dans le Finder, pour le glisser dans la liste
/// « Accès complet au disque » s'il n'y apparaît pas.
#[tauri::command]
pub fn reveal_self() -> CmdResult<()> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let bundle = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).unwrap_or(&exe).to_path_buf();
    reveal_in_finder(bundle.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_selections_are_merged() {
        let p = |s: &str| PathBuf::from(s);
        let r = without_nested(vec![p("/u/a/b"), p("/u/a"), p("/u/c"), p("/u/a/b/c"), p("/u/ab")]);
        assert_eq!(r, vec![p("/u/a"), p("/u/ab"), p("/u/c")]);
    }
}
