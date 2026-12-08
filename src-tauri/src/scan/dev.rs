//! Espace développeur (lecture seule) : Xcode, simulateurs, dépendances des projets
//! et caches des gestionnaires de paquets. Tout ce qui est proposé se recrée tout
//! seul ; Docker, qui garde aussi des données, est seulement signalé.

use crate::i18n::{tr, trf};
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{Duration, Utc};

use crate::model::{CleanupCategory, CleanupGroup, CleanupIcon, CleanupItem};
use crate::scan::cleanup::{category, item, name, MB, PACKAGES};
use crate::scan::{allocated_size, mtime, par_map, run};

/// Caches de ~/Library/Caches rangés ici plutôt que dans « Caches des applications ».
pub const DEV_CACHE_DIRS: &[&str] = &["Homebrew", "Yarn", "pip", "go-build", "CocoaPods", "pnpm", "node-gyp"];

/// Un projet est « inactif » s'il n'a pas bougé depuis ce nombre de jours.
const IDLE_DAYS: i64 = 30;

pub fn scan(home: &Path, full_disk_access: bool) -> Vec<CleanupCategory> {
    let mut cats = Vec::new();
    cats.extend(xcode(home));
    cats.extend(simulators(home));
    cats.extend(projects(home, full_disk_access));
    cats.extend(package_caches(home));
    if full_disk_access {
        cats.extend(docker(home));
    }
    cats
}

fn sized(p: &Path, label: String, min: u64, preselected: bool) -> Option<CleanupItem> {
    if !p.is_dir() {
        return None;
    }
    let s = allocated_size(p);
    (s >= min).then(|| item(p, label, s, preselected))
}

/// Builds intermédiaires et symboles d'appareils ; archives jamais cochées.
fn xcode(home: &Path) -> Option<CleanupCategory> {
    let dev = home.join("Library/Developer");
    let items = [
        ("Xcode/DerivedData", "DerivedData (builds intermédiaires)", true),
        ("Xcode/iOS DeviceSupport", "Symboles des appareils iOS", true),
        ("CoreSimulator/Caches", "Caches des simulateurs", true),
        ("Xcode/Archives", "Archives d'apps", false),
    ]
    .into_iter()
    .filter_map(|(rel, label, pre)| sized(&dev.join(rel), tr(label).into(), 10 * MB, pre))
    .collect();
    category(
        CleanupGroup::Developer,
        "xcode",
        "Xcode",
        tr("Recréés au prochain build : builds intermédiaires, symboles et caches de simulateurs. Les archives ne sont pas cochées."),
        "#1C7CF4",
        CleanupIcon::Xcode,
        false,
        items,
    )
}

#[derive(serde::Deserialize)]
struct SimList {
    devices: std::collections::HashMap<String, Vec<SimDevice>>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SimDevice {
    name: String,
    #[serde(default)]
    is_available: bool,
    #[serde(default)]
    data_path: Option<String>,
}

/// Nom lisible d'un runtime : « com.apple.CoreSimulator.SimRuntime.iOS-17-0 » → « iOS 17.0 ».
fn runtime_name(id: &str) -> String {
    let last = id.rsplit('.').next().unwrap_or(id);
    match last.split_once('-') {
        Some((os, v)) => format!("{os} {}", v.replace('-', ".")),
        None => last.to_string(),
    }
}

/// Simulateurs dont la version d'iOS n'est plus installée (ils ne démarrent plus).
fn unavailable_simulators(raw: &str, devices_dir: &Path) -> Vec<(PathBuf, String)> {
    let Ok(list) = serde_json::from_str::<SimList>(raw) else { return Vec::new() };
    let mut out = Vec::new();
    for (runtime, devices) in list.devices {
        for d in devices.into_iter().filter(|d| !d.is_available) {
            // Le dossier du simulateur est le parent de `dataPath` ; il doit être
            // un enfant direct du dossier des simulateurs, rien d'autre.
            let Some(dir) = d.data_path.as_deref().map(Path::new).and_then(Path::parent) else { continue };
            if dir.parent() == Some(devices_dir) {
                out.push((dir.to_path_buf(), format!("{} ({})", d.name, runtime_name(&runtime))));
            }
        }
    }
    out
}

fn simulators(home: &Path) -> Option<CleanupCategory> {
    let devices_dir = home.join("Library/Developer/CoreSimulator/Devices");
    // Sans Xcode, `xcrun` ouvrirait une fenêtre d'installation : on ne l'appelle pas.
    let xcode = run("/usr/bin/xcode-select", &["-p"]).is_some_and(|p| Path::new(p.trim()).join("usr/bin/simctl").exists());
    if !devices_dir.is_dir() || !xcode {
        return None;
    }
    let raw = run("/usr/bin/xcrun", &["simctl", "list", "devices", "unavailable", "-j"])?;
    let found = unavailable_simulators(&raw, &devices_dir);
    let sizes = par_map(&found, |(p, _)| allocated_size(p));
    let items = found.into_iter().zip(sizes).map(|((p, label), s)| item(&p, label, s, true)).collect();
    category(
        CleanupGroup::Developer,
        "simulators",
        tr("Anciens simulateurs"),
        tr("Simulateurs dont la version d'iOS n'est plus installée : ils ne peuvent plus démarrer."),
        "#6366F1",
        CleanupIcon::Simulator,
        false,
        items,
    )
}

/// Dossiers de dépendances ou de compilation d'un projet, recréés par l'outil du projet.
fn build_dir_kind(dir: &Path) -> Option<&'static str> {
    let parent = dir.parent()?;
    match name(dir).as_str() {
        "node_modules" if parent.join("package.json").is_file() => Some("npm install"),
        // Cargo pose CACHEDIR.TAG dans chaque dossier `target` qu'il crée.
        "target" if parent.join("Cargo.toml").is_file() && dir.join("CACHEDIR.TAG").is_file() => Some("cargo build"),
        _ => None,
    }
}

/// Dossiers ignorés pendant la recherche de projets.
const SKIP_DIRS: &[&str] = &["Library", "Applications", "Pictures", "Movies", "Music", "Public"];
/// Dossiers que macOS protège : parcourus seulement avec l'accès complet au disque.
const PROTECTED_DIRS: &[&str] = &["Desktop", "Documents", "Downloads"];

/// Cherche les dossiers `node_modules` et `target` des projets du dossier personnel.
fn find_build_dirs(home: &Path, full_disk_access: bool) -> Vec<(PathBuf, &'static str)> {
    let mut out = Vec::new();
    let mut stack: Vec<(PathBuf, usize)> = vec![(home.to_path_buf(), 0)];
    let mut visited = 0usize;
    while let Some((d, depth)) = stack.pop() {
        visited += 1;
        if visited > 100_000 {
            break; // garde-fou de durée
        }
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if !ft.is_dir() || ft.is_symlink() {
                continue;
            }
            let p = e.path();
            let n = name(&p);
            if n.starts_with('.') || p.extension().is_some_and(|x| PACKAGES.iter().any(|k| x.eq_ignore_ascii_case(k))) {
                continue;
            }
            if depth == 0 && (SKIP_DIRS.contains(&n.as_str()) || (!full_disk_access && PROTECTED_DIRS.contains(&n.as_str()))) {
                continue;
            }
            if let Some(tool) = build_dir_kind(&p) {
                out.push((p, tool)); // on ne descend pas dedans
            } else if n != "node_modules" && depth < 8 {
                stack.push((p, depth + 1));
            }
        }
    }
    out
}

/// Dernière modification d'un projet : son dossier et ses fichiers de premier niveau.
fn project_activity(project: &Path) -> Option<chrono::DateTime<Utc>> {
    let mut best = mtime(project)?;
    for e in fs::read_dir(project).into_iter().flatten().flatten() {
        let p = e.path();
        if matches!(name(&p).as_str(), "node_modules" | "target") {
            continue;
        }
        if let Some(t) = mtime(&p) {
            best = best.max(t);
        }
    }
    Some(best)
}

fn projects(home: &Path, full_disk_access: bool) -> Option<CleanupCategory> {
    // Jamais le dossier d'où FreeMyMac tourne (build de développement dans `target`).
    let exe = std::env::current_exe().ok();
    let mut found = find_build_dirs(home, full_disk_access);
    found.retain(|(p, _)| !exe.as_ref().is_some_and(|e| e.starts_with(p)));
    let sizes = par_map(&found, |(p, _)| allocated_size(p));
    let idle = Utc::now() - Duration::days(IDLE_DAYS);
    let mut items: Vec<CleanupItem> = found
        .iter()
        .zip(sizes)
        .filter(|(_, s)| *s >= 20 * MB)
        .map(|((p, tool), s)| {
            let project = p.parent().unwrap_or(p);
            let inactive = project_activity(project).is_some_and(|t| t < idle);
            CleanupItem {
                detail: Some(trf("Recréé par « {tool} »", &[("tool", tool)])),
                ..item(p, format!("{} · {}", name(project), name(p)), s, inactive)
            }
        })
        .collect();
    items.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    category(
        CleanupGroup::Developer,
        "projects",
        tr("Dépendances des projets"),
        tr("Dossiers node_modules et target (Rust), recréés par npm install ou cargo build. Cochés seulement pour les projets inactifs depuis 30 jours."),
        "#22C55E",
        CleanupIcon::Projects,
        false,
        items,
    )
}

/// Caches des gestionnaires de paquets : retéléchargés au besoin.
fn package_caches(home: &Path) -> Option<CleanupCategory> {
    let c = home.join("Library/Caches");
    let places: Vec<(PathBuf, &str)> = vec![
        (c.join("Homebrew"), "Homebrew"),
        (home.join(".npm/_cacache"), "npm"),
        (c.join("Yarn"), "Yarn"),
        (home.join("Library/pnpm/store"), "pnpm"),
        (home.join(".cargo/registry/cache"), "Cargo (paquets téléchargés)"),
        (home.join(".cargo/registry/src"), "Cargo (sources décompressées)"),
        (home.join(".cargo/git/checkouts"), "Cargo (dépôts git)"),
        (c.join("pip"), "pip"),
        (c.join("go-build"), "Go (cache de compilation)"),
        (c.join("CocoaPods"), "CocoaPods"),
        (home.join(".gradle/caches"), "Gradle"),
    ];
    let sizes = par_map(&places, |(p, _)| if p.is_dir() { allocated_size(p) } else { 0 });
    let mut items: Vec<CleanupItem> = places
        .iter()
        .zip(sizes)
        .filter(|(_, s)| *s >= 10 * MB)
        .map(|((p, label), s)| item(p, tr(label).into(), s, true))
        .collect();
    items.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    category(
        CleanupGroup::Developer,
        "packages",
        tr("Caches des gestionnaires de paquets"),
        tr("Homebrew, npm, Yarn, Cargo, pip… Les paquets sont retéléchargés au besoin."),
        "#F97316",
        CleanupIcon::Packages,
        false,
        items,
    )
}

/// Docker garde images, conteneurs et volumes dans un seul disque virtuel :
/// on en montre la taille, et la commande à lancer soi-même.
fn docker(home: &Path) -> Option<CleanupCategory> {
    let raw = home.join("Library/Containers/com.docker.docker/Data/vms/0/data/Docker.raw");
    let s = fs::symlink_metadata(&raw).ok().filter(|m| m.is_file()).map(|_| allocated_size(&raw))?;
    if s < 500 * MB {
        return None;
    }
    let it = CleanupItem {
        manual: Some("docker system prune -a".into()),
        preselected: false,
        ..item(&raw, tr("Disque virtuel de Docker").into(), s, false)
    };
    category(
        CleanupGroup::Developer,
        "docker",
        "Docker",
        tr("Images, conteneurs et volumes. À nettoyer avec Docker lui-même : FreeMyMac ne touche pas à son disque virtuel."),
        "#2496ED",
        CleanupIcon::Docker,
        false,
        vec![it],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_project_build_dirs_only() {
        let t = tempfile::tempdir().unwrap();
        let h = t.path();
        let web = h.join("code/web");
        fs::create_dir_all(web.join("node_modules/react")).unwrap();
        fs::write(web.join("package.json"), "{}").unwrap();
        let rs = h.join("code/tool");
        fs::create_dir_all(rs.join("target/debug")).unwrap();
        fs::write(rs.join("Cargo.toml"), "").unwrap();
        fs::write(rs.join("target/CACHEDIR.TAG"), "").unwrap();
        // Pas un projet : node_modules sans package.json, target sans CACHEDIR.TAG.
        fs::create_dir_all(h.join("misc/node_modules")).unwrap();
        let fake = h.join("notes");
        fs::create_dir_all(fake.join("target")).unwrap();
        fs::write(fake.join("Cargo.toml"), "").unwrap();
        // Ignorés : Bibliothèque, et Documents sans l'accès complet.
        let docs = h.join("Documents/app");
        fs::create_dir_all(docs.join("node_modules")).unwrap();
        fs::write(docs.join("package.json"), "{}").unwrap();

        let mut found: Vec<String> = find_build_dirs(h, false)
            .into_iter()
            .map(|(p, _)| p.strip_prefix(h).unwrap().to_string_lossy().into_owned())
            .collect();
        found.sort();
        assert_eq!(found, vec!["code/tool/target", "code/web/node_modules"]);
        assert_eq!(find_build_dirs(h, true).len(), 3);
    }

    #[test]
    fn keeps_only_unavailable_simulators_inside_the_devices_folder() {
        let devices = Path::new("/Users/u/Library/Developer/CoreSimulator/Devices");
        let raw = r#"{"devices":{
          "com.apple.CoreSimulator.SimRuntime.iOS-16-4":[
            {"name":"iPhone 14","isAvailable":false,"dataPath":"/Users/u/Library/Developer/CoreSimulator/Devices/AAA/data"},
            {"name":"Elsewhere","isAvailable":false,"dataPath":"/tmp/BBB/data"}],
          "com.apple.CoreSimulator.SimRuntime.iOS-18-0":[
            {"name":"iPhone 16","isAvailable":true,"dataPath":"/Users/u/Library/Developer/CoreSimulator/Devices/CCC/data"}]
        }}"#;
        let found = unavailable_simulators(raw, devices);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, devices.join("AAA"));
        assert_eq!(found[0].1, "iPhone 14 (iOS 16.4)");
    }
}
