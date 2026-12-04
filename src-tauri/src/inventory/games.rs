//! Jeux Steam et Epic Games.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, TimeZone, Utc};

use crate::scan::vdf::{self, Vdf};

#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub install_path: PathBuf,
    /// Taille annoncée par le lanceur (si le dossier n'est pas mesurable).
    pub declared_size: Option<u64>,
    pub last_played: Option<DateTime<Utc>>,
    pub installed_at: Option<DateTime<Utc>>,
    pub launcher: Launcher,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launcher {
    Steam,
    Epic,
}

fn read_vdf(p: &Path) -> Option<Vdf> {
    fs::read_to_string(p).ok().map(|s| vdf::parse(&s))
}

fn ts(s: Option<&str>) -> Option<DateTime<Utc>> {
    let n: i64 = s?.parse().ok()?;
    (n > 0).then(|| Utc.timestamp_opt(n, 0).single()).flatten()
}

/// Derniers lancements enregistrés par Steam, tous comptes locaux confondus.
fn steam_last_played(steam: &Path) -> HashMap<String, DateTime<Utc>> {
    let mut out: HashMap<String, DateTime<Utc>> = HashMap::new();
    let Ok(users) = fs::read_dir(steam.join("userdata")) else { return out };
    for u in users.flatten() {
        let Some(v) = read_vdf(&u.path().join("config/localconfig.vdf")) else { continue };
        let Some(apps) = v.path(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"]) else { continue };
        for (id, a) in apps.entries() {
            if let Some(t) = ts(a.get("LastPlayed").and_then(Vdf::str)) {
                let e = out.entry(id.clone()).or_insert(t);
                *e = (*e).max(t);
            }
        }
    }
    out
}

/// Jeux Steam installés. `shortcuts` : appid → raccourci .app créé par Steam,
/// pour retrouver un jeu dont le manifeste a disparu (dossier orphelin).
pub fn steam_games(home: &Path, shortcuts: &HashMap<String, (String, PathBuf)>) -> Vec<Game> {
    let steam = home.join("Library/Application Support/Steam");
    let mut libs = vec![steam.clone()];
    if let Some(v) = read_vdf(&steam.join("steamapps/libraryfolders.vdf")) {
        if let Some(root) = v.get("libraryfolders") {
            for (_, lib) in root.entries() {
                if let Some(p) = lib.get("path").and_then(Vdf::str) {
                    let p = PathBuf::from(p);
                    if !libs.contains(&p) {
                        libs.push(p);
                    }
                }
            }
        }
    }
    let played = steam_last_played(&steam);
    let mut games = Vec::new();
    for lib in &libs {
        let apps = lib.join("steamapps");
        let Ok(rd) = fs::read_dir(&apps) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let Some(v) = read_vdf(&e.path()) else { continue };
            let Some(st) = v.get("AppState") else { continue };
            let (Some(id), Some(title), Some(dir)) = (
                st.get("appid").and_then(Vdf::str),
                st.get("name").and_then(Vdf::str),
                st.get("installdir").and_then(Vdf::str),
            ) else {
                continue;
            };
            let last = ts(st.get("LastPlayed").and_then(Vdf::str)).into_iter().chain(played.get(id).copied()).max();
            games.push(Game {
                id: format!("steam:{id}"),
                name: title.to_string(),
                install_path: apps.join("common").join(dir),
                declared_size: st.get("SizeOnDisk").and_then(Vdf::str).and_then(|s| s.parse().ok()),
                last_played: last,
                installed_at: None,
                launcher: Launcher::Steam,
            });
        }
    }
    // Raccourcis sans manifeste : le dossier du jeu existe peut-être encore.
    for (appid, (name, _)) in shortcuts {
        let id = format!("steam:{appid}");
        if games.iter().any(|g| g.id == id) {
            continue;
        }
        if let Some(dir) = libs.iter().map(|l| l.join("steamapps/common").join(name)).find(|p| p.is_dir()) {
            games.push(Game {
                id,
                name: name.clone(),
                install_path: dir,
                declared_size: None,
                last_played: played.get(appid).copied(),
                installed_at: None,
                launcher: Launcher::Steam,
            });
        }
    }
    games
}

pub fn epic_games(home: &Path) -> Vec<Game> {
    let dir = home.join("Library/Application Support/Epic/EpicGamesLauncher/Data/Manifests");
    let Ok(rd) = fs::read_dir(dir) else { return Vec::new() };
    rd.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "item"))
        .filter_map(|e| {
            let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(e.path()).ok()?).ok()?;
            let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
            Some(Game {
                id: format!("epic:{}", s("AppName")?),
                name: s("DisplayName")?,
                install_path: PathBuf::from(s("InstallLocation")?),
                declared_size: v.get("InstallSize").and_then(|x| x.as_u64()),
                last_played: None,
                installed_at: None,
                launcher: Launcher::Epic,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_steam_manifests_and_orphans() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path();
        let apps = home.join("Library/Application Support/Steam/steamapps");
        fs::create_dir_all(apps.join("common/Hades")).unwrap();
        fs::create_dir_all(apps.join("common/Orphan Game")).unwrap();
        fs::write(
            apps.join("appmanifest_1145360.acf"),
            r#""AppState" { "appid" "1145360" "name" "Hades" "installdir" "Hades" "SizeOnDisk" "15000000000" "LastPlayed" "1760000000" }"#,
        )
        .unwrap();
        let mut shortcuts = HashMap::new();
        shortcuts.insert("42".to_string(), ("Orphan Game".to_string(), PathBuf::from("/x.app")));
        let g = steam_games(home, &shortcuts);
        assert_eq!(g.len(), 2);
        let hades = g.iter().find(|x| x.name == "Hades").unwrap();
        assert_eq!(hades.declared_size, Some(15_000_000_000));
        assert!(hades.last_played.is_some());
        assert!(g.iter().any(|x| x.id == "steam:42" && x.last_played.is_none()));
    }

    #[test]
    fn reads_epic_manifests() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("Library/Application Support/Epic/EpicGamesLauncher/Data/Manifests");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("a.item"), r#"{"AppName":"Fortnite","DisplayName":"Fortnite","InstallLocation":"/Users/Shared/Epic Games/Fortnite","InstallSize":30000}"#).unwrap();
        let g = epic_games(t.path());
        assert_eq!(g[0].id, "epic:Fortnite");
        assert_eq!(g[0].declared_size, Some(30000));
    }
}
