//! Programmes lancés automatiquement (lecture seule) : LaunchAgents et LaunchDaemons.
//! Les « éléments d'ouverture » de macOS 13+ ne sont pas lisibles sans
//! autorisation d'automatisation : ils seront traités à l'étape 4.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::model::{AppInfo, StartupItem, StartupKind, StartupScope};
use crate::scan::{hash_color, run};

/// Sortie de `launchctl print-disabled` → label → désactivé ?
pub fn parse_disabled(text: &str) -> HashMap<String, bool> {
    text.lines()
        .filter_map(|l| {
            let (k, v) = l.trim().split_once("=>")?;
            let k = k.trim().trim_matches('"').to_string();
            let v = v.trim();
            Some((k, v == "disabled" || v == "true"))
        })
        .collect()
}

fn program_of(d: &plist::Dictionary) -> Option<String> {
    d.get("Program").and_then(|v| v.as_string()).map(String::from).or_else(|| {
        d.get("ProgramArguments")?.as_array()?.first()?.as_string().map(String::from)
    })
}

/// L'app (installée) qui contient l'exécutable lancé, si on la trouve.
fn owner<'a>(program: Option<&str>, label: &str, apps: &'a [AppInfo]) -> Option<&'a AppInfo> {
    if let Some(p) = program {
        if let Some(a) = apps.iter().find(|a| p.starts_with(&format!("{}/", a.path))) {
            return Some(a);
        }
    }
    let l = label.to_lowercase();
    let with_id = || apps.iter().filter_map(|a| a.bundle_id.as_ref().map(|b| (a, b.to_lowercase())));
    // 1. Le label commence par l'identifiant d'une app (com.spotify.client.helper).
    if let Some((a, _)) = with_id().filter(|(_, b)| l.starts_with(b.as_str())).max_by_key(|(_, b)| b.len()) {
        return Some(a);
    }
    // 2. Même éditeur (deux premiers segments), si une seule app correspond.
    let vendor = |s: &str| s.split('.').take(2).collect::<Vec<_>>().join(".");
    let v = vendor(&l);
    if v.split('.').count() < 2 || v == "com.apple" {
        return None;
    }
    let same: Vec<&AppInfo> = with_id().filter(|(_, b)| vendor(b) == v).map(|(a, _)| a).collect();
    (same.len() == 1).then(|| same[0])
}

pub fn list(home: &Path, apps: &[AppInfo]) -> Vec<StartupItem> {
    let uid = unsafe { libc::getuid() };
    let user_disabled = run("/bin/launchctl", &["print-disabled", &format!("gui/{uid}")]).map(|t| parse_disabled(&t)).unwrap_or_default();
    let sys_disabled = run("/bin/launchctl", &["print-disabled", "system"]).map(|t| parse_disabled(&t)).unwrap_or_default();

    let dirs: [(PathBuf, StartupKind, StartupScope); 3] = [
        (home.join("Library/LaunchAgents"), StartupKind::LaunchAgent, StartupScope::User),
        ("/Library/LaunchAgents".into(), StartupKind::LaunchAgent, StartupScope::System),
        ("/Library/LaunchDaemons".into(), StartupKind::LaunchDaemon, StartupScope::System),
    ];
    let mut out = Vec::new();
    for (dir, kind, scope) in dirs {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "plist") {
                continue;
            }
            let Ok(v) = plist::Value::from_file(&p) else { continue };
            let Some(d) = v.as_dictionary() else { continue };
            let label = d
                .get("Label")
                .and_then(|v| v.as_string())
                .map(String::from)
                .unwrap_or_else(|| p.file_stem().unwrap_or_default().to_string_lossy().into_owned());
            let plist_disabled = d.get("Disabled").and_then(|v| v.as_boolean()).unwrap_or(false);
            let overrides = if kind == StartupKind::LaunchDaemon { &sys_disabled } else { &user_disabled };
            let enabled = !overrides.get(&label).copied().unwrap_or(plist_disabled);
            let app = owner(program_of(d).as_deref(), &label, apps);
            out.push(StartupItem {
                id: p.to_string_lossy().into_owned(),
                name: app.map(|a| a.name.clone()).unwrap_or_else(|| label.clone()),
                publisher: app.and_then(|a| a.publisher.clone()),
                kind,
                path: p.to_string_lossy().into_owned(),
                enabled,
                scope,
                accent_color: app.and_then(|a| a.accent_color.clone()).unwrap_or_else(|| hash_color(&label)),
            });
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_launchctl_overrides() {
        let m = parse_disabled("disabled services = {\n\t\"com.a\" => disabled\n\t\"com.b\" => enabled\n\t\"com.c\" => true\n}");
        assert_eq!(m.get("com.a"), Some(&true));
        assert_eq!(m.get("com.b"), Some(&false));
        assert_eq!(m.get("com.c"), Some(&true));
    }

    #[test]
    fn lists_user_agents() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("Library/LaunchAgents");
        fs::create_dir_all(&d).unwrap();
        fs::write(
            d.join("com.example.updater.plist"),
            r#"<?xml version="1.0"?><plist version="1.0"><dict>
            <key>Label</key><string>com.example.updater</string>
            <key>ProgramArguments</key><array><string>/Applications/Example.app/Contents/MacOS/updater</string></array>
            <key>Disabled</key><true/></dict></plist>"#,
        )
        .unwrap();
        let items = list(t.path(), &[]);
        let it = items.iter().find(|i| i.name == "com.example.updater").unwrap();
        assert!(!it.enabled);
        assert_eq!(it.scope, StartupScope::User);
    }
}
