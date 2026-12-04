//! Inventaire réel des applications macOS (lecture seule).
//! Seule écriture : le cache d'icônes dans le dossier de données de FreeMyMac.

use crate::i18n::tr;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::model::{AppCategory, AppInfo, AppSource, ScanProgress, UsageSource};
use crate::safety::protected::protection_for_bundle;
use crate::scan::{allocated_size, hash_color, normalize, par_map};

pub mod bundles;
pub mod games;
pub mod icons;

/// Cache des icônes (dossier de données). « icons2 » : l'ancien cache « icons »,
/// rempli avant le contrôle du chemin des icônes, est supprimé au démarrage.
pub const ICON_CACHE: &str = "icons2";
pub mod sources;
pub mod usage;

pub type Progress<'a> = dyn Fn(ScanProgress) + Sync + 'a;

pub struct Ctx<'a> {
    pub home: &'a Path,
    pub data_dir: &'a Path,
    pub full_disk_access: bool,
}

fn progress(cb: &Progress, phase: &str, done: u32, total: u32, current: Option<&str>) {
    cb(ScanProgress { phase: phase.into(), done, total, current: current.map(String::from) });
}

pub fn scan(ctx: &Ctx, cb: &Progress) -> Vec<AppInfo> {
    progress(cb, tr("Recherche des applications"), 0, 0, None);
    let mut paths = bundles::find_bundles(Path::new("/Applications"), 3);
    paths.extend(bundles::find_bundles(&ctx.home.join("Applications"), 2));
    let all: Vec<bundles::Bundle> = paths.iter().filter_map(|p| bundles::read_bundle(p)).collect();

    // Les raccourcis Steam ne sont pas des apps : ils servent à retrouver les jeux.
    let mut shortcuts: HashMap<String, (String, PathBuf)> = HashMap::new();
    let mut apps_b = Vec::new();
    for b in all {
        match bundles::steam_shortcut_appid(&b) {
            Some(id) => {
                shortcuts.insert(id, (b.name.clone(), b.path.clone()));
            }
            None => apps_b.push(b),
        }
    }

    progress(cb, tr("Origine des applications"), 0, 0, None);
    let brew = sources::brew_casks(&[PathBuf::from("/opt/homebrew/Caskroom"), PathBuf::from("/usr/local/Caskroom")]);
    let pkgs = sources::pkg_apps(Path::new("/var/db/receipts"));
    let spot = usage::spotlight(&apps_b.iter().map(|b| b.path.clone()).collect::<Vec<_>>());

    let total = apps_b.len() as u32;
    let done = AtomicU32::new(0);
    let icon_cache = ctx.data_dir.join(ICON_CACHE);
    let items: Vec<(&bundles::Bundle, &usage::SpotlightDates)> = apps_b.iter().zip(spot.iter()).collect();

    let mut apps: Vec<AppInfo> = par_map(&items, |(b, sd)| {
        let size = allocated_size(&b.path);
        let mas = sources::is_app_store(&b.path);
        let publisher = sources::publisher_from_signature(&b.path)
            .or_else(|| b.copyright.as_deref().and_then(bundles::publisher_from_copyright));
        let (icon, accent) = icons::icon_for(&b.path, b.icon_file.as_deref(), &icon_cache);
        let brew_hit = brew.get(&b.path);
        let pkg_hit = pkgs.get(&b.path);
        let source = if mas {
            AppSource::AppStore
        } else if brew_hit.is_some() {
            AppSource::Homebrew
        } else if pkg_hit.is_some() {
            AppSource::Pkg
        } else {
            AppSource::Manual
        };
        let installed_at = brew_hit.and_then(|h| h.1).or(pkg_hit.and_then(|h| h.1)).or(sd.added);
        let (last_used_at, last_used_source) = match sd.last_used {
            Some(t) => (Some(t), Some(UsageSource::Spotlight)),
            None => match usage::files_activity(ctx.home, b.bundle_id.as_deref(), &b.name, ctx.full_disk_access) {
                Some(t) => (Some(t), Some(UsageSource::AppFiles)),
                None => (None, None),
            },
        };
        let n = done.fetch_add(1, Ordering::Relaxed) + 1;
        progress(cb, tr("Analyse des applications"), n, total, Some(&b.name));
        AppInfo {
            id: b.path.to_string_lossy().into_owned(),
            name: b.name.clone(),
            bundle_id: b.bundle_id.clone(),
            publisher,
            version: b.version.clone(),
            path: b.path.to_string_lossy().into_owned(),
            size_bytes: Some(size),
            size_is_estimate: false,
            installed_at,
            last_used_at,
            last_used_source,
            source,
            category: bundles::category(b.category_type.as_deref()),
            icon: icon.map(|p| p.to_string_lossy().into_owned()),
            accent_color: accent.or_else(|| Some(hash_color(&b.name))),
            protection: b.bundle_id.as_deref().and_then(protection_for_bundle).map(String::from),
        }
    });

    progress(cb, tr("Jeux Steam et Epic"), 0, 0, None);
    let mut games = games::steam_games(ctx.home, &shortcuts);
    games.extend(games::epic_games(ctx.home));
    for g in games {
        let measured = g.install_path.exists().then(|| allocated_size(&g.install_path));
        let shortcut = shortcuts.iter().find(|(id, _)| g.id == format!("steam:{id}")).map(|(_, (_, p))| p.clone());
        let (icon, accent) = shortcut
            .as_ref()
            .and_then(|p| bundles::read_bundle(p))
            .map(|b| icons::icon_for(&b.path, b.icon_file.as_deref(), &icon_cache))
            .unwrap_or((None, None));
        apps.push(AppInfo {
            id: g.id.clone(),
            name: g.name.clone(),
            bundle_id: None,
            publisher: None,
            version: None,
            path: g.install_path.to_string_lossy().into_owned(),
            size_bytes: measured.or(g.declared_size),
            size_is_estimate: measured.is_none() && g.declared_size.is_some(),
            installed_at: g.installed_at,
            last_used_at: g.last_played,
            last_used_source: g.last_played.map(|_| UsageSource::Steam),
            source: match g.launcher {
                games::Launcher::Steam => AppSource::Steam,
                games::Launcher::Epic => AppSource::Epic,
            },
            category: AppCategory::Games,
            icon: icon.map(|p| p.to_string_lossy().into_owned()),
            accent_color: accent.or_else(|| Some(hash_color(&g.name))),
            protection: None,
        });
    }

    let apps = dedupe(apps);
    progress(cb, tr("Terminé"), total, total, None);
    apps
}

/// Une même app peut exister à deux endroits (/Applications et ~/Applications) :
/// on garde la plus grosse copie. Les jeux dont le dossier est aussi vu comme
/// .app ordinaire ne sont comptés qu'une fois.
pub fn dedupe(apps: Vec<AppInfo>) -> Vec<AppInfo> {
    let mut by_key: HashMap<String, AppInfo> = HashMap::new();
    let mut order = Vec::new();
    for a in apps {
        let key = match (&a.bundle_id, a.source) {
            (_, AppSource::Steam | AppSource::Epic) => a.id.clone(),
            (Some(id), _) => format!("bid:{}", id.to_lowercase()),
            (None, _) => format!("name:{}", normalize(&a.name)),
        };
        match by_key.get(&key) {
            Some(prev) if prev.size_bytes.unwrap_or(0) >= a.size_bytes.unwrap_or(0) => {}
            Some(_) => {
                by_key.insert(key, a);
            }
            None => {
                order.push(key.clone());
                by_key.insert(key, a);
            }
        }
    }
    // Un .app situé dans le dossier d'un jeu fait partie du jeu.
    let game_dirs: Vec<String> = by_key
        .values()
        .filter(|a| matches!(a.source, AppSource::Steam | AppSource::Epic))
        .map(|a| format!("{}/", a.path))
        .collect();
    order
        .into_iter()
        .filter_map(|k| by_key.remove(&k))
        .filter(|a| matches!(a.source, AppSource::Steam | AppSource::Epic) || !game_dirs.iter().any(|d| a.path.starts_with(d)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, bid: Option<&str>, size: u64, source: AppSource, path: &str) -> AppInfo {
        AppInfo {
            id: id.into(),
            name: id.into(),
            bundle_id: bid.map(Into::into),
            publisher: None,
            version: None,
            path: path.into(),
            size_bytes: Some(size),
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

    #[test]
    fn dedupe_keeps_biggest_copy_and_game_once() {
        let v = dedupe(vec![
            app("a1", Some("com.x"), 10, AppSource::Manual, "/Applications/X.app"),
            app("a2", Some("COM.X"), 50, AppSource::Manual, "/Users/u/Applications/X.app"),
            app("steam:1", None, 900, AppSource::Steam, "/S/common/Game"),
            app("g", Some("com.game"), 800, AppSource::Manual, "/S/common/Game/Game.app"),
            app("b", Some("com.b"), 5, AppSource::Manual, "/Applications/B.app"),
        ]);
        let ids: Vec<_> = v.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, vec!["a2", "steam:1", "b"]);
    }
}
