//! Le SEUL endroit qui exécute des actions destructrices.
//! Ordre pour chaque action : journal → garde-fou → contrôles propres à l'action →
//! existence → dry run ? → sauvegarde des .plist → action → journal.
//! Les actions qui demandent les droits administrateur sont regroupées en une seule
//! demande de mot de passe, après les autres.

use crate::i18n::{tr, trf};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use chrono::Utc;

use super::backup::{Backup, is_plist};
use super::guard::Guard;
use super::journal::Journal;
use crate::model::{ActionKind, ActionOutcome, ActionPlan, ExecutionReport, JournalEntry, OutcomeStatus, PlannedAction};
use crate::platform::{Platform, PrivilegedOp};

/// Tout ce dont l'exécution a besoin.
pub struct Exec<'a> {
    pub platform: &'a dyn Platform,
    pub guard: &'a Guard,
    pub journal: &'a Journal,
    pub backup: &'a Backup,
    /// La Corbeille de l'utilisateur (`~/.Trash`).
    pub trash_dir: &'a Path,
}

type Verdict = (OutcomeStatus, Option<String>);

fn refused(msg: impl Into<String>) -> Verdict {
    (OutcomeStatus::Refused, Some(msg.into()))
}

/// Nom de cask Homebrew : rien qui puisse être pris pour une option ou un chemin.
fn valid_cask(token: &str) -> bool {
    !token.is_empty()
        && !token.starts_with(['-', '.'])
        && token.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "@._+-".contains(c))
}

/// Label de service launchd.
fn valid_label(label: &str) -> bool {
    !label.is_empty() && !label.starts_with(['-', '.']) && label.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// Contrôles propres au type d'action, en plus du garde-fou.
fn check_kind(ctx: &Exec, a: &PlannedAction) -> Result<(), String> {
    let target = Path::new(&a.target);
    match a.kind {
        // Vider la Corbeille : uniquement la Corbeille de l'utilisateur, rien d'autre.
        // (Le garde-fou protège `~/.Trash` contre une mise à la Corbeille.)
        ActionKind::EmptyTrash => {
            return if target == ctx.trash_dir && !a.needs_admin {
                Ok(())
            } else {
                Err(tr("seule la Corbeille de l'utilisateur peut être vidée").into())
            };
        }
        ActionKind::BrewUninstallCask => {
            if !a.argument.as_deref().is_some_and(valid_cask) {
                return Err(tr("nom de cask Homebrew invalide").into());
            }
            if a.needs_admin {
                return Err(tr("Homebrew ne doit pas être lancé en administrateur").into());
            }
        }
        ActionKind::DisableStartup | ActionKind::EnableStartup => {
            if !a.argument.as_deref().is_some_and(valid_label) {
                return Err(tr("nom de service invalide").into());
            }
            if target.extension().is_none_or(|e| e != "plist") {
                return Err(tr("un service se règle par son fichier .plist").into());
            }
        }
        // En administrateur, seulement sous les dossiers système prévus (liste blanche).
        ActionKind::MoveToTrash if a.needs_admin => ctx.guard.check_admin_target(target).map_err(|r| r.0)?,
        ActionKind::MoveToTrash => {}
    }
    ctx.guard.check_action(a).map_err(|r| r.0)
}

/// Nom libre dans la Corbeille (les déplacements administrateur n'ont pas l'aide du Finder).
fn trash_dest(trash: &Path, target: &Path, taken: &mut HashSet<PathBuf>) -> PathBuf {
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "élément".into());
    let mut dest = trash.join(&name);
    let stamp = Utc::now().format("%Y-%m-%d %H.%M.%S");
    let mut n = 1;
    while dest.symlink_metadata().is_ok() || taken.contains(&dest) {
        dest = trash.join(format!("{name} {stamp}{}", if n > 1 { format!(" {n}") } else { String::new() }));
        n += 1;
    }
    taken.insert(dest.clone());
    dest
}

pub fn execute(ctx: &Exec, plan: &ActionPlan, dry_run: bool) -> ExecutionReport {
    let entry = |action: &str, target: Option<&str>, status: &str, message: Option<String>| JournalEntry {
        at: Utc::now(),
        dry_run,
        plan_id: Some(plan.id.clone()),
        action: action.into(),
        target: target.map(Into::into),
        status: status.into(),
        message,
    };

    // Pas de journal = pas d'action.
    let mut journal_ok = ctx
        .journal
        .append(&entry("plan.start", None, "started", Some(format!("{} ({} actions)", plan.title, plan.actions.len()))))
        .map_err(|e| e.to_string());

    let mut verdicts: Vec<Option<Verdict>> = Vec::with_capacity(plan.actions.len());
    let mut backups: Vec<Option<PathBuf>> = vec![None; plan.actions.len()];
    let mut admin: Vec<(usize, PrivilegedOp)> = Vec::new();
    let mut taken = HashSet::new();

    for (i, a) in plan.actions.iter().enumerate() {
        let target = Path::new(&a.target);
        let verdict = if let Err(e) = &journal_ok {
            Some(refused(trf("journal indisponible : {e}", &[("e", &e)])))
        } else if let Err(why) = check_kind(ctx, a) {
            Some(refused(why))
        } else if !ctx.platform.exists(target) {
            Some((OutcomeStatus::Failed, Some(tr("élément introuvable").into())))
        } else if dry_run {
            Some((OutcomeStatus::Simulated, Some(tr("simulation : rien n'a été modifié").into())))
        } else {
            // Sauvegarde des réglages avant d'y toucher ; sans sauvegarde, on ne touche pas.
            let wants_backup = matches!(a.kind, ActionKind::DisableStartup | ActionKind::EnableStartup)
                || (a.kind == ActionKind::MoveToTrash && is_plist(target));
            let saved = if wants_backup {
                ctx.backup.save(&plan.id, target).map(Some).map_err(|e| trf("sauvegarde impossible : {e}", &[("e", &e)]))
            } else {
                Ok(None)
            };
            match saved {
                Err(e) => Some((OutcomeStatus::Failed, Some(e))),
                Ok(saved) => {
                    backups[i] = saved;
                    if a.needs_admin {
                        match a.kind {
                            ActionKind::MoveToTrash => {
                                let dest = trash_dest(ctx.trash_dir, target, &mut taken);
                                admin.push((i, PrivilegedOp::MoveToTrash { path: target.to_path_buf(), dest }));
                                None
                            }
                            ActionKind::DisableStartup | ActionKind::EnableStartup => {
                                admin.push((
                                    i,
                                    PrivilegedOp::SystemService {
                                        plist: target.to_path_buf(),
                                        label: a.argument.clone().unwrap_or_default(),
                                        enabled: a.kind == ActionKind::EnableStartup,
                                    },
                                ));
                                None
                            }
                            _ => Some(refused(tr("action impossible en administrateur"))),
                        }
                    } else {
                        let done = |msg: &'static str| (OutcomeStatus::Done, Some(tr(msg).to_string()));
                        let r = match a.kind {
                            ActionKind::MoveToTrash => ctx.platform.move_to_trash(target).map(|_| done("placé dans la Corbeille")),
                            ActionKind::EmptyTrash => ctx.platform.empty_trash(target).map(|_| done("Corbeille vidée")),
                            ActionKind::BrewUninstallCask => ctx
                                .platform
                                .brew_uninstall_cask(a.argument.as_deref().unwrap_or_default())
                                .map(|_| done("désinstallé par Homebrew")),
                            ActionKind::DisableStartup | ActionKind::EnableStartup => {
                                let on = a.kind == ActionKind::EnableStartup;
                                ctx.platform
                                    .set_user_service_enabled(target, a.argument.as_deref().unwrap_or_default(), on)
                                    .map(|_| done(if on { "réactivé" } else { "désactivé" }))
                            }
                        };
                        Some(r.unwrap_or_else(|e| (OutcomeStatus::Failed, Some(e.to_string()))))
                    }
                }
            }
        };
        verdicts.push(verdict);
    }

    // Une seule demande de mot de passe pour tout ce qui en a besoin.
    if !admin.is_empty() {
        let ops: Vec<PrivilegedOp> = admin.iter().map(|(_, op)| op.clone()).collect();
        match ctx.platform.run_privileged(&ops) {
            Ok(results) => {
                for ((i, op), r) in admin.iter().zip(results) {
                    verdicts[*i] = Some(match (r, op) {
                        (Ok(()), PrivilegedOp::MoveToTrash { .. }) => (OutcomeStatus::Done, Some(tr("placé dans la Corbeille (administrateur)").into())),
                        (Ok(()), PrivilegedOp::SystemService { enabled, .. }) => {
                            (OutcomeStatus::Done, Some(if *enabled { tr("réactivé (administrateur)") } else { tr("désactivé (administrateur)") }.into()))
                        }
                        (Err(e), _) => (OutcomeStatus::Failed, Some(e)),
                    });
                }
            }
            Err(e) => {
                for (i, _) in &admin {
                    verdicts[*i] = Some((OutcomeStatus::Failed, Some(e.to_string())));
                }
            }
        }
    }

    let mut outcomes = Vec::with_capacity(plan.actions.len());
    let (mut freed_bytes, mut planned_bytes) = (0u64, 0u64);
    for ((a, verdict), saved) in plan.actions.iter().zip(verdicts).zip(backups) {
        let (status, mut message) = verdict.unwrap_or_else(|| (OutcomeStatus::Failed, Some(tr("non exécuté").into())));
        let size = a.size_bytes.unwrap_or(0);
        match status {
            OutcomeStatus::Done => {
                freed_bytes += size;
                planned_bytes += size;
            }
            OutcomeStatus::Simulated => planned_bytes += size,
            _ => {}
        }
        if let Some(b) = &saved {
            message = Some(trf("{msg} · sauvegarde : {path}", &[("msg", &message.unwrap_or_default()), ("path", &b.display())]));
        }
        let status_str = serde_json::to_value(status).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        if journal_ok.is_ok() {
            journal_ok = ctx
                .journal
                .append(&entry(&format!("{:?}", a.kind), Some(&a.target), &status_str, message.clone()))
                .map_err(|e| e.to_string());
        }
        outcomes.push(ActionOutcome { action_id: a.id.clone(), target: a.target.clone(), status, message });
    }

    let _ = ctx.journal.append(&entry("plan.end", None, "finished", None));
    ExecutionReport { plan_id: plan.id.clone(), dry_run, outcomes, freed_bytes, planned_bytes }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AppInfo, CleanupCategory, DiskUsage, Leftover, StartupItem, SystemStatus};
    use crate::platform::{PlatformError, Progress};
    use std::collections::HashMap;
    use std::fs;
    use std::sync::Mutex;

    /// Plateforme de test sur un vrai dossier temporaire : la « corbeille » est un
    /// dossier à part ; les commandes externes sont seulement enregistrées.
    struct FsPlatform {
        trash: PathBuf,
        calls: Mutex<Vec<String>>,
        /// Réponse de la demande administrateur (None = mot de passe refusé).
        admin_ok: bool,
    }

    impl Platform for FsPlatform {
        fn name(&self) -> &'static str {
            "test"
        }
        fn list_apps(&self, _p: &Progress) -> Result<Vec<AppInfo>, PlatformError> {
            Ok(vec![])
        }
        fn system_status(&self) -> SystemStatus {
            SystemStatus { full_disk_access: false }
        }
        fn scan_leftovers(&self, _i: &[AppInfo], _t: &[String]) -> HashMap<String, Vec<Leftover>> {
            HashMap::new()
        }
        fn scan_cleanup(&self, _installed: Option<&[AppInfo]>) -> Vec<CleanupCategory> {
            vec![]
        }
        fn list_startup(&self, _i: &[AppInfo]) -> Vec<StartupItem> {
            vec![]
        }
        fn disk_usage(&self) -> Result<DiskUsage, PlatformError> {
            Ok(DiskUsage { total_bytes: 1, free_bytes: 1 })
        }
        fn exists(&self, path: &Path) -> bool {
            path.symlink_metadata().is_ok()
        }
        fn move_to_trash(&self, path: &Path) -> Result<(), PlatformError> {
            fs::create_dir_all(&self.trash)?;
            fs::rename(path, self.trash.join(path.file_name().unwrap()))?;
            Ok(())
        }
        fn empty_trash(&self, trash: &Path) -> Result<(), PlatformError> {
            for e in fs::read_dir(trash)?.flatten() {
                fs::remove_dir_all(e.path()).or_else(|_| fs::remove_file(e.path()))?;
            }
            Ok(())
        }
        fn brew_uninstall_cask(&self, token: &str) -> Result<(), PlatformError> {
            self.calls.lock().unwrap().push(format!("brew {token}"));
            Ok(())
        }
        fn set_user_service_enabled(&self, _p: &Path, label: &str, enabled: bool) -> Result<(), PlatformError> {
            self.calls.lock().unwrap().push(format!("user {label} {enabled}"));
            Ok(())
        }
        fn run_privileged(&self, ops: &[PrivilegedOp]) -> Result<Vec<Result<(), String>>, PlatformError> {
            self.calls.lock().unwrap().push(format!("admin x{}", ops.len()));
            if !self.admin_ok {
                return Err(PlatformError::Other("mot de passe administrateur refusé ou annulé".into()));
            }
            Ok(ops.iter().map(|_| Ok(())).collect())
        }
    }

    struct Env {
        _tmp: tempfile::TempDir,
        home: PathBuf,
        data: PathBuf,
        platform: FsPlatform,
        guard: Guard,
        journal: Journal,
        backup: Backup,
        user_trash: PathBuf,
    }

    impl Env {
        fn run(&self, plan: &ActionPlan, dry_run: bool) -> ExecutionReport {
            let ctx = Exec {
                platform: &self.platform,
                guard: &self.guard,
                journal: &self.journal,
                backup: &self.backup,
                trash_dir: &self.user_trash,
            };
            execute(&ctx, plan, dry_run)
        }
    }

    fn env() -> Env {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let data = home.join("Library/Application Support/app.freemymac");
        fs::create_dir_all(home.join("Library/Caches/com.figma.Desktop")).unwrap();
        fs::write(home.join("Library/Caches/com.figma.Desktop/cache.db"), vec![0u8; 2048]).unwrap();
        fs::create_dir_all(home.join("Library/Preferences")).unwrap();
        fs::write(home.join("Library/Preferences/com.figma.Desktop.plist"), b"<plist/>").unwrap();
        fs::create_dir_all(home.join("Library/LaunchAgents")).unwrap();
        fs::write(home.join("Library/LaunchAgents/com.figma.agent.plist"), b"<plist/>").unwrap();
        fs::create_dir_all(home.join("Documents")).unwrap();
        fs::write(home.join("Documents/thesis.pdf"), b"important").unwrap();
        fs::create_dir_all(home.join(".Trash/old")).unwrap();
        fs::write(home.join(".Trash/old/a.bin"), b"x").unwrap();
        fs::create_dir_all(tmp.path().join("Applications/Figma.app")).unwrap();
        Env {
            platform: FsPlatform { trash: tmp.path().join("trash"), calls: Mutex::new(vec![]), admin_ok: true },
            guard: Guard::new(&home, &data),
            journal: Journal::new(data.join("journal.jsonl")),
            backup: Backup::new(&data),
            user_trash: home.join(".Trash"),
            data,
            home,
            _tmp: tmp,
        }
    }

    fn act(kind: ActionKind, target: &Path, size: u64, argument: Option<&str>) -> PlannedAction {
        PlannedAction {
            id: uuid::Uuid::new_v4().to_string(),
            kind,
            target: target.to_string_lossy().into(),
            bundle_id: None,
            size_bytes: Some(size),
            reason: "test".into(),
            needs_admin: false,
            argument: argument.map(String::from),
        }
    }

    fn trash(target: &Path, size: u64) -> PlannedAction {
        act(ActionKind::MoveToTrash, target, size, None)
    }

    #[test]
    fn dry_run_touches_nothing() {
        let e = env();
        let cache = e.home.join("Library/Caches/com.figma.Desktop");
        let agent = e.home.join("Library/LaunchAgents/com.figma.agent.plist");
        let plan = ActionPlan::new(
            "test",
            vec![
                trash(&cache, 2048),
                act(ActionKind::EmptyTrash, &e.user_trash, 1, None),
                act(ActionKind::DisableStartup, &agent, 0, Some("com.figma.agent")),
            ],
        );
        let r = e.run(&plan, true);
        assert!(r.outcomes.iter().all(|o| o.status == OutcomeStatus::Simulated), "{:?}", r.outcomes);
        assert_eq!(r.freed_bytes, 0);
        assert_eq!(r.planned_bytes, 2049);
        assert!(cache.join("cache.db").exists(), "le dry run ne doit rien supprimer");
        assert!(e.user_trash.join("old/a.bin").exists());
        assert!(e.platform.calls.lock().unwrap().is_empty());
        assert!(!e.data.join("backups").exists(), "pas de sauvegarde en simulation");
        let j = e.journal.read_recent(10).unwrap();
        assert_eq!(j.len(), 5);
        assert!(j.iter().all(|x| x.dry_run));
    }

    #[test]
    fn real_run_moves_to_trash_and_logs() {
        let e = env();
        let cache = e.home.join("Library/Caches/com.figma.Desktop");
        let r = e.run(&ActionPlan::new("test", vec![trash(&cache, 2048)]), false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Done);
        assert_eq!(r.freed_bytes, 2048);
        assert!(!cache.exists());
        assert!(e.platform.trash.join("com.figma.Desktop/cache.db").exists());
        let j = e.journal.read_recent(10).unwrap();
        assert!(j.iter().any(|x| x.status == "done" && !x.dry_run));
    }

    #[test]
    fn plists_are_backed_up_before_trash() {
        let e = env();
        let pref = e.home.join("Library/Preferences/com.figma.Desktop.plist");
        let plan = ActionPlan::new("t", vec![trash(&pref, 8)]);
        let r = e.run(&plan, false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Done);
        let copy = e.data.join("backups").join(&plan.id).join(pref.strip_prefix("/").unwrap());
        assert_eq!(fs::read(&copy).unwrap(), b"<plist/>");
        assert!(r.outcomes[0].message.as_deref().unwrap().contains("sauvegarde"));
    }

    #[test]
    fn guard_blocks_even_in_real_mode() {
        let e = env();
        let docs = e.home.join("Documents");
        let r = e.run(&ActionPlan::new("piège", vec![trash(&docs, 0)]), false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Refused);
        assert!(docs.join("thesis.pdf").exists());
    }

    #[test]
    fn one_refusal_does_not_stop_valid_actions() {
        let e = env();
        let cache = e.home.join("Library/Caches/com.figma.Desktop");
        let plan = ActionPlan::new("mixte", vec![trash(&e.home.join("Documents"), 0), trash(&cache, 2048)]);
        let r = e.run(&plan, false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Refused);
        assert_eq!(r.outcomes[1].status, OutcomeStatus::Done);
    }

    #[test]
    fn missing_target_fails_cleanly() {
        let e = env();
        let ghost = e.home.join("Library/Caches/com.ghost.app");
        let r = e.run(&ActionPlan::new("t", vec![trash(&ghost, 10)]), false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Failed);
    }

    #[test]
    fn empty_trash_only_targets_the_user_trash() {
        let e = env();
        let r = e.run(&ActionPlan::new("t", vec![act(ActionKind::EmptyTrash, &e.user_trash, 1, None)]), false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Done);
        assert!(e.user_trash.exists() && fs::read_dir(&e.user_trash).unwrap().next().is_none());

        // Détourner « vider » vers un autre dossier est refusé.
        let docs = e.home.join("Documents");
        let r = e.run(&ActionPlan::new("piège", vec![act(ActionKind::EmptyTrash, &docs, 0, None)]), false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Refused);
        assert!(docs.join("thesis.pdf").exists());
    }

    #[test]
    fn brew_needs_a_clean_cask_name() {
        let e = env();
        let app = e._tmp.path().join("Applications/Figma.app");
        let plan = ActionPlan::new(
            "t",
            vec![
                act(ActionKind::BrewUninstallCask, &app, 5, Some("figma")),
                act(ActionKind::BrewUninstallCask, &app, 5, Some("--force")),
                act(ActionKind::BrewUninstallCask, &app, 5, Some("figma; rm -rf ~")),
            ],
        );
        let r = e.run(&plan, false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Done);
        assert_eq!(r.outcomes[1].status, OutcomeStatus::Refused);
        assert_eq!(r.outcomes[2].status, OutcomeStatus::Refused);
        assert_eq!(*e.platform.calls.lock().unwrap(), vec!["brew figma".to_string()]);
    }

    #[test]
    fn startup_change_backs_up_and_calls_launchctl() {
        let e = env();
        let agent = e.home.join("Library/LaunchAgents/com.figma.agent.plist");
        let plan = ActionPlan::new("t", vec![act(ActionKind::DisableStartup, &agent, 0, Some("com.figma.agent"))]);
        let r = e.run(&plan, false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Done, "{:?}", r.outcomes[0]);
        assert!(agent.exists(), "désactiver ne supprime rien");
        assert!(e.data.join("backups").join(&plan.id).join(agent.strip_prefix("/").unwrap()).exists());
        assert_eq!(*e.platform.calls.lock().unwrap(), vec!["user com.figma.agent false".to_string()]);

        let bad = ActionPlan::new("t", vec![act(ActionKind::DisableStartup, &agent, 0, Some("x y"))]);
        assert_eq!(e.run(&bad, false).outcomes[0].status, OutcomeStatus::Refused);
    }

    #[test]
    fn admin_actions_share_one_password_prompt() {
        let mut e = env();
        e.guard.allow_admin_root(&e.home);
        let cache = e.home.join("Library/Caches/com.figma.Desktop");
        let agent = e.home.join("Library/LaunchAgents/com.figma.agent.plist");
        let mut a = trash(&cache, 7);
        a.needs_admin = true;
        let mut b = act(ActionKind::DisableStartup, &agent, 0, Some("com.figma.agent"));
        b.needs_admin = true;
        let plain = trash(&e.home.join("Library/Preferences/com.figma.Desktop.plist"), 1);
        let r = e.run(&ActionPlan::new("t", vec![a, plain, b]), false);
        assert!(r.outcomes.iter().all(|o| o.status == OutcomeStatus::Done), "{:?}", r.outcomes);
        assert_eq!(r.freed_bytes, 8);
        assert_eq!(*e.platform.calls.lock().unwrap(), vec!["admin x2".to_string()]);
    }

    #[test]
    fn cancelled_password_fails_only_admin_actions() {
        let mut e = env();
        e.platform.admin_ok = false;
        e.guard.allow_admin_root(&e.home);
        let cache = e.home.join("Library/Caches/com.figma.Desktop");
        let mut a = trash(&cache, 7);
        a.needs_admin = true;
        let plain = trash(&e.home.join("Library/Preferences/com.figma.Desktop.plist"), 1);
        let r = e.run(&ActionPlan::new("t", vec![a, plain]), false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Failed);
        assert!(r.outcomes[0].message.as_deref().unwrap().contains("annulé"));
        assert_eq!(r.outcomes[1].status, OutcomeStatus::Done);
        assert!(cache.exists());
    }

    #[test]
    fn homebrew_and_trash_emptying_never_run_as_admin() {
        let e = env();
        let app = e._tmp.path().join("Applications/Figma.app");
        let mut a = act(ActionKind::BrewUninstallCask, &app, 5, Some("figma"));
        a.needs_admin = true;
        let mut b = act(ActionKind::EmptyTrash, &e.user_trash, 1, None);
        b.needs_admin = true;
        let r = e.run(&ActionPlan::new("t", vec![a, b]), false);
        assert!(r.outcomes.iter().all(|o| o.status == OutcomeStatus::Refused));
        assert!(e.platform.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn admin_trash_outside_known_system_folders_is_refused() {
        let e = env();
        let cache = e.home.join("Library/Caches/com.figma.Desktop");
        let mut a = trash(&cache, 7);
        a.needs_admin = true;
        let r = e.run(&ActionPlan::new("t", vec![a]), false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Refused);
        assert!(cache.exists());
        assert!(e.platform.calls.lock().unwrap().is_empty(), "aucune demande de mot de passe");
    }

    #[test]
    fn admin_trash_names_never_collide() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("a.plist"), b"x").unwrap();
        let mut taken = HashSet::new();
        let d1 = trash_dest(tmp.path(), Path::new("/Library/X/a.plist"), &mut taken);
        let d2 = trash_dest(tmp.path(), Path::new("/Library/Y/a.plist"), &mut taken);
        assert_ne!(d1, tmp.path().join("a.plist"));
        assert_ne!(d1, d2);
    }

    #[test]
    fn no_journal_means_no_action() {
        let e = env();
        let blocker = e.home.join("Library/Caches/blocker");
        fs::write(&blocker, b"x").unwrap();
        let broken = Journal::new(blocker.join("journal.jsonl"));
        let cache = e.home.join("Library/Caches/com.figma.Desktop");
        let ctx = Exec { platform: &e.platform, guard: &e.guard, journal: &broken, backup: &e.backup, trash_dir: &e.user_trash };
        let r = execute(&ctx, &ActionPlan::new("t", vec![trash(&cache, 1)]), false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Refused);
        assert!(cache.exists());
    }
}
