//! Le SEUL endroit qui exécute des actions destructrices.
//! Ordre pour chaque action : garde-fou → existence → dry run ? → action → journal.

use std::path::Path;

use chrono::Utc;

use super::guard::Guard;
use super::journal::Journal;
use crate::model::{
    ActionKind, ActionOutcome, ActionPlan, ExecutionReport, JournalEntry, OutcomeStatus,
};
use crate::platform::Platform;

pub fn execute(
    platform: &dyn Platform,
    guard: &Guard,
    journal: &Journal,
    plan: &ActionPlan,
    dry_run: bool,
) -> ExecutionReport {
    let entry = |action: &str, target: Option<&str>, status: &str, message: Option<String>| {
        JournalEntry {
            at: Utc::now(),
            dry_run,
            plan_id: Some(plan.id.clone()),
            action: action.into(),
            target: target.map(Into::into),
            status: status.into(),
            message,
        }
    };

    let mut outcomes = Vec::with_capacity(plan.actions.len());
    let mut freed_bytes = 0u64;

    // Pas de journal = pas d'action.
    let mut journal_ok = journal
        .append(&entry(
            "plan.start",
            None,
            "started",
            Some(format!("{} ({} actions)", plan.title, plan.actions.len())),
        ))
        .map_err(|e| e.to_string());

    for action in &plan.actions {
        let (status, message) = if let Err(e) = &journal_ok {
            (OutcomeStatus::Refused, Some(format!("journal indisponible : {e}")))
        } else if let Err(r) = guard.check_action(action) {
            (OutcomeStatus::Refused, Some(r.0))
        } else if !platform.exists(Path::new(&action.target)) {
            (OutcomeStatus::Failed, Some("élément introuvable".into()))
        } else if dry_run {
            (OutcomeStatus::Simulated, Some("simulation : rien n'a été modifié".into()))
        } else if action.needs_admin {
            (
                OutcomeStatus::Refused,
                Some("droits administrateur pas encore pris en charge".into()),
            )
        } else {
            match action.kind {
                ActionKind::MoveToTrash => {
                    match platform.move_to_trash(Path::new(&action.target)) {
                        Ok(()) => {
                            freed_bytes += action.size_bytes.unwrap_or(0);
                            (OutcomeStatus::Done, Some("placé dans la Corbeille".into()))
                        }
                        Err(e) => (OutcomeStatus::Failed, Some(e.to_string())),
                    }
                }
            }
        };

        let status_str = serde_json::to_value(status)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default();
        if journal_ok.is_ok() {
            journal_ok = journal
                .append(&entry(
                    &format!("{:?}", action.kind),
                    Some(&action.target),
                    &status_str,
                    message.clone(),
                ))
                .map_err(|e| e.to_string());
        }

        outcomes.push(ActionOutcome {
            action_id: action.id.clone(),
            target: action.target.clone(),
            status,
            message,
        });
    }

    let _ = journal.append(&entry("plan.end", None, "finished", None));
    ExecutionReport { plan_id: plan.id.clone(), dry_run, outcomes, freed_bytes }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AppInfo, CleanupCategory, DiskUsage, Leftover, PlannedAction, StartupItem, SystemStatus};
    use crate::platform::Progress;
    use std::collections::HashMap;
    use crate::platform::PlatformError;
    use std::fs;
    use std::path::PathBuf;

    /// Plateforme de test sur un vrai dossier temporaire :
    /// la « corbeille » est un dossier à part.
    struct FsPlatform {
        trash: PathBuf,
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
        fn scan_cleanup(&self) -> Vec<CleanupCategory> {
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
    }

    struct Env {
        _tmp: tempfile::TempDir,
        home: PathBuf,
        platform: FsPlatform,
        guard: Guard,
        journal: Journal,
    }

    fn env() -> Env {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let data = home.join("Library/Application Support/app.broommymac");
        fs::create_dir_all(home.join("Library/Caches/com.figma.Desktop")).unwrap();
        fs::write(home.join("Library/Caches/com.figma.Desktop/cache.db"), vec![0u8; 2048]).unwrap();
        fs::create_dir_all(home.join("Documents")).unwrap();
        fs::write(home.join("Documents/thesis.pdf"), b"important").unwrap();
        Env {
            platform: FsPlatform { trash: tmp.path().join("trash") },
            guard: Guard::new(&home, &data),
            journal: Journal::new(data.join("journal.jsonl")),
            home,
            _tmp: tmp,
        }
    }

    fn trash(target: &Path, size: u64) -> PlannedAction {
        PlannedAction {
            id: uuid::Uuid::new_v4().to_string(),
            kind: ActionKind::MoveToTrash,
            target: target.to_string_lossy().into(),
            bundle_id: None,
            size_bytes: Some(size),
            reason: "test".into(),
            needs_admin: false,
        }
    }

    #[test]
    fn dry_run_touches_nothing() {
        let e = env();
        let cache = e.home.join("Library/Caches/com.figma.Desktop");
        let plan = ActionPlan::new("test", vec![trash(&cache, 2048)]);
        let r = execute(&e.platform, &e.guard, &e.journal, &plan, true);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Simulated);
        assert_eq!(r.freed_bytes, 0);
        assert!(cache.join("cache.db").exists(), "le dry run ne doit rien supprimer");
        assert!(!e.platform.trash.exists());
        // Tout est journalisé, marqué dry run.
        let j = e.journal.read_recent(10).unwrap();
        assert_eq!(j.len(), 3);
        assert!(j.iter().all(|x| x.dry_run));
    }

    #[test]
    fn real_run_moves_to_trash_and_logs() {
        let e = env();
        let cache = e.home.join("Library/Caches/com.figma.Desktop");
        let plan = ActionPlan::new("test", vec![trash(&cache, 2048)]);
        let r = execute(&e.platform, &e.guard, &e.journal, &plan, false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Done);
        assert_eq!(r.freed_bytes, 2048);
        assert!(!cache.exists());
        assert!(e.platform.trash.join("com.figma.Desktop/cache.db").exists());
        let j = e.journal.read_recent(10).unwrap();
        assert!(j.iter().any(|x| x.status == "done" && !x.dry_run));
    }

    #[test]
    fn guard_blocks_even_in_real_mode() {
        let e = env();
        let docs = e.home.join("Documents");
        let plan = ActionPlan::new("piège", vec![trash(&docs, 0)]);
        let r = execute(&e.platform, &e.guard, &e.journal, &plan, false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Refused);
        assert!(docs.join("thesis.pdf").exists());
    }

    #[test]
    fn one_refusal_does_not_stop_valid_actions() {
        let e = env();
        let cache = e.home.join("Library/Caches/com.figma.Desktop");
        let plan = ActionPlan::new(
            "mixte",
            vec![trash(&e.home.join("Documents"), 0), trash(&cache, 2048)],
        );
        let r = execute(&e.platform, &e.guard, &e.journal, &plan, false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Refused);
        assert_eq!(r.outcomes[1].status, OutcomeStatus::Done);
    }

    #[test]
    fn missing_target_fails_cleanly() {
        let e = env();
        let ghost = e.home.join("Library/Caches/com.ghost.app");
        let plan = ActionPlan::new("t", vec![trash(&ghost, 10)]);
        let r = execute(&e.platform, &e.guard, &e.journal, &plan, false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Failed);
    }

    #[test]
    fn admin_actions_are_refused_for_now() {
        let e = env();
        let cache = e.home.join("Library/Caches/com.figma.Desktop");
        let mut a = trash(&cache, 1);
        a.needs_admin = true;
        let r = execute(&e.platform, &e.guard, &e.journal, &ActionPlan::new("t", vec![a]), false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Refused);
        assert!(cache.exists());
    }

    #[test]
    fn no_journal_means_no_action() {
        let e = env();
        // Le journal pointe vers un fichier dont le « dossier » parent est un fichier.
        let blocker = e.home.join("Library/Caches/blocker");
        fs::write(&blocker, b"x").unwrap();
        let broken = Journal::new(blocker.join("journal.jsonl"));
        let cache = e.home.join("Library/Caches/com.figma.Desktop");
        let plan = ActionPlan::new("t", vec![trash(&cache, 1)]);
        let r = execute(&e.platform, &e.guard, &broken, &plan, false);
        assert_eq!(r.outcomes[0].status, OutcomeStatus::Refused);
        assert!(cache.exists());
    }
}
