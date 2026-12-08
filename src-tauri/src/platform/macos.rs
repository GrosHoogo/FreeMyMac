//! Implémentation macOS réelle. Toutes les analyses sont en lecture seule.

use crate::i18n::tr;
use std::collections::HashMap;
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use super::{Platform, PlatformError, PrivilegedOp, Progress};
use crate::inventory::{self, Ctx};
use crate::model::{AppInfo, CleanupCategory, DiskUsage, Leftover, StartupItem, SystemStatus};
use crate::scan::{cleanup, leftovers, startup};

pub struct MacPlatform {
    pub home: PathBuf,
    pub data_dir: PathBuf,
}

impl MacPlatform {
    fn full_disk_access(&self) -> bool {
        has_full_disk_access(&self.home)
    }
}

/// Dossiers réservés à l'accès complet au disque. macOS les refuse sans afficher
/// de demande (contrairement à Documents ou Bureau). Selon la version, certains
/// n'existent pas : sur macOS 27, le dossier TCC de l'utilisateur a disparu.
fn fda_probes(home: &Path) -> Vec<PathBuf> {
    vec![
        home.join("Library/Mail"),
        home.join("Library/Messages"),
        home.join("Library/Safari"),
        home.join("Library/Containers/com.apple.Safari"),
        home.join("Library/Application Support/com.apple.TCC"),
        PathBuf::from("/Library/Application Support/com.apple.TCC"),
    ]
}

/// Vrai si au moins un dossier protégé existant se laisse lire. La tentative suffit
/// aussi à faire apparaître FreeMyMac (décoché) dans la liste des Réglages.
pub fn probe_readable(paths: &[PathBuf]) -> bool {
    paths
        .iter()
        .filter(|p| p.symlink_metadata().is_ok_and(|m| m.is_dir()))
        .any(|p| std::fs::read_dir(p).is_ok())
}

pub fn has_full_disk_access(home: &Path) -> bool {
    probe_readable(&fda_probes(home))
}

impl Platform for MacPlatform {
    fn name(&self) -> &'static str {
        "macos"
    }

    fn list_apps(&self, progress: &Progress) -> Result<Vec<AppInfo>, PlatformError> {
        let ctx = Ctx { home: &self.home, data_dir: &self.data_dir, full_disk_access: self.full_disk_access() };
        Ok(inventory::scan(&ctx, progress))
    }

    fn disk_usage(&self) -> Result<DiskUsage, PlatformError> {
        statvfs_usage(Path::new("/System/Volumes/Data")).or_else(|_| statvfs_usage(Path::new("/")))
    }

    fn hidden_system_volumes(&self) -> u64 {
        let Ok(out) = std::process::Command::new("/usr/sbin/diskutil").args(["apfs", "list", "-plist"]).output() else {
            return 0;
        };
        plist::from_bytes::<plist::Value>(&out.stdout).map_or(0, |v| hidden_volumes_in(&v))
    }

    fn exists(&self, path: &Path) -> bool {
        path.symlink_metadata().is_ok()
    }

    fn system_status(&self) -> SystemStatus {
        SystemStatus { full_disk_access: self.full_disk_access() }
    }

    fn scan_leftovers(&self, installed: &[AppInfo], targets: &[String]) -> HashMap<String, Vec<Leftover>> {
        let fda = self.full_disk_access();
        installed
            .iter()
            .filter(|a| targets.contains(&a.id))
            .map(|a| (a.id.clone(), leftovers::find(a, installed, &self.home, fda)))
            .collect()
    }

    fn scan_cleanup(&self, installed: Option<&[AppInfo]>) -> Vec<CleanupCategory> {
        cleanup::scan(&self.home, self.full_disk_access(), installed)
    }

    fn list_startup(&self, installed: &[AppInfo]) -> Vec<StartupItem> {
        startup::list(&self.home, installed)
    }

    fn move_to_trash(&self, path: &Path) -> Result<(), PlatformError> {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        let mut ctx = trash::TrashContext::default();
        // NSFileManager : pas besoin d'autorisation d'automatisation Finder.
        ctx.set_delete_method(DeleteMethod::NsFileManager);
        ctx.delete(path).map_err(|e| PlatformError::Other(e.to_string()))
    }

    fn brew_cask_for(&self, app_path: &Path) -> Option<String> {
        inventory::sources::brew_casks(&[PathBuf::from("/opt/homebrew/Caskroom"), PathBuf::from("/usr/local/Caskroom")])
            .remove(app_path)
            .map(|(token, _)| token)
    }

    fn empty_trash(&self, trash: &Path) -> Result<(), PlatformError> {
        for e in std::fs::read_dir(trash)?.flatten() {
            let p = e.path();
            // Sans suivre les liens : on supprime le lien, jamais sa cible.
            if p.symlink_metadata()?.is_dir() {
                std::fs::remove_dir_all(&p)?;
            } else {
                std::fs::remove_file(&p)?;
            }
        }
        Ok(())
    }

    fn brew_uninstall_cask(&self, token: &str) -> Result<(), PlatformError> {
        let brew = ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
            .into_iter()
            .find(|b| Path::new(b).exists())
            .ok_or_else(|| PlatformError::Other("Homebrew introuvable".into()))?;
        let out = std::process::Command::new(brew)
            .args(["uninstall", "--cask", token])
            .env("HOMEBREW_NO_AUTO_UPDATE", "1")
            .env("HOMEBREW_NO_INSTALL_CLEANUP", "1")
            .env("NONINTERACTIVE", "1")
            .stdin(std::process::Stdio::null())
            .output()?;
        if out.status.success() {
            return Ok(());
        }
        Err(PlatformError::Other(last_line(&out.stderr).unwrap_or_else(|| tr("échec de brew uninstall").into())))
    }

    fn set_user_service_enabled(&self, plist: &Path, label: &str, enabled: bool) -> Result<(), PlatformError> {
        let uid = unsafe { libc::getuid() };
        let service = format!("gui/{uid}/{label}");
        let out = std::process::Command::new("/bin/launchctl")
            .args([if enabled { "enable" } else { "disable" }, &service])
            .output()?;
        if !out.status.success() {
            return Err(PlatformError::Other(last_line(&out.stderr).unwrap_or_else(|| tr("échec de launchctl").into())));
        }
        // Applique tout de suite (sans attendre la prochaine session) ; un échec ici
        // n'annule pas le réglage, qui vaudra au prochain démarrage.
        let domain = format!("gui/{uid}");
        let _ = if enabled {
            std::process::Command::new("/bin/launchctl").arg("bootstrap").arg(&domain).arg(plist).output()
        } else {
            std::process::Command::new("/bin/launchctl").args(["bootout", &service]).output()
        };
        Ok(())
    }

    fn run_privileged(&self, ops: &[PrivilegedOp]) -> Result<Vec<Result<(), String>>, PlatformError> {
        if ops.is_empty() {
            return Ok(Vec::new());
        }
        let script = privileged_script(ops);
        let apple = format!(
            "do shell script \"{}\" with administrator privileges with prompt \"{}\" without altering line endings",
            applescript_escape(&script),
            applescript_escape(tr("FreeMyMac doit modifier des éléments du système."))
        );
        let out = std::process::Command::new("/usr/bin/osascript").args(["-e", &apple]).output()?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(PlatformError::Other(if err.contains("-128") {
                tr("mot de passe administrateur refusé ou annulé").into()
            } else {
                last_line(&out.stderr).unwrap_or_else(|| tr("échec de l'élévation").into())
            }));
        }
        Ok(parse_privileged_output(&String::from_utf8_lossy(&out.stdout), ops.len()))
    }
}

fn last_line(bytes: &[u8]) -> Option<String> {
    String::from_utf8_lossy(bytes).lines().rev().map(str::trim).find(|l| !l.is_empty()).map(String::from)
}

/// Argument shell entre apostrophes, sûr quel que soit le contenu.
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn applescript_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Script exécuté en administrateur : une ligne `ok <n>` ou `fail <n>` par opération.
fn privileged_script(ops: &[PrivilegedOp]) -> String {
    let mut lines = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        let cmd = match op {
            // La Corbeille appartient à l'utilisateur : un autre programme a pu y
            // glisser un lien pendant la demande de mot de passe. On revérifie donc,
            // en root et juste avant `mv`, que la Corbeille est un vrai dossier et que
            // la destination n'existe pas ; et après, que ce n'est pas un lien.
            PrivilegedOp::MoveToTrash { path, dest } => {
                let src = shell_quote(&path.to_string_lossy());
                let d = shell_quote(&dest.to_string_lossy());
                let trash = shell_quote(&dest.parent().unwrap_or(Path::new("/nonexistent")).to_string_lossy());
                format!(
                    "[ -d {trash} ] && [ ! -L {trash} ] && [ ! -e {d} ] && [ ! -L {d} ] && /bin/mv -n -- {src} {d} && [ -e {d} ] && [ ! -L {d} ]"
                )
            }
            PrivilegedOp::SystemService { plist, label, enabled } => {
                let service = shell_quote(&format!("system/{label}"));
                if *enabled {
                    format!(
                        "/bin/launchctl enable {service} && {{ /bin/launchctl bootstrap system {} 2>/dev/null; true; }}",
                        shell_quote(&plist.to_string_lossy())
                    )
                } else {
                    format!("/bin/launchctl disable {service} && {{ /bin/launchctl bootout {service} 2>/dev/null; true; }}")
                }
            }
        };
        lines.push(format!("if {cmd}; then echo 'ok {i}'; else echo 'fail {i}'; fi"));
    }
    lines.join("\n")
}

fn parse_privileged_output(out: &str, n: usize) -> Vec<Result<(), String>> {
    let mut res: Vec<Result<(), String>> = vec![Err(tr("aucune réponse").into()); n];
    for line in out.lines() {
        let mut it = line.split_whitespace();
        let (Some(status), Some(Ok(i))) = (it.next(), it.next().map(str::parse::<usize>)) else { continue };
        if i < n {
            res[i] = if status == "ok" { Ok(()) } else { Err(tr("échec de l'opération administrateur").into()) };
        }
    }
    res
}

/// Dans la sortie de `diskutil apfs list -plist` : somme des volumes Preboot,
/// Recovery, VM et Update du conteneur qui porte le volume « Data ».
fn hidden_volumes_in(v: &plist::Value) -> u64 {
    const HIDDEN: [&str; 4] = ["Preboot", "Recovery", "VM", "Update"];
    let roles = |vol: &plist::Dictionary| -> Vec<String> {
        vol.get("Roles")
            .and_then(|r| r.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_string().map(str::to_owned)).collect())
            .unwrap_or_default()
    };
    let containers = v.as_dictionary().and_then(|d| d.get("Containers")).and_then(|c| c.as_array());
    for c in containers.into_iter().flatten() {
        let vols: Vec<&plist::Dictionary> = c
            .as_dictionary()
            .and_then(|d| d.get("Volumes"))
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_dictionary()).collect())
            .unwrap_or_default();
        if !vols.iter().any(|vol| roles(vol).iter().any(|r| r == "Data")) {
            continue;
        }
        return vols
            .iter()
            .filter(|vol| roles(vol).iter().any(|r| HIDDEN.contains(&r.as_str())))
            .filter_map(|vol| vol.get("CapacityInUse").and_then(|n| n.as_unsigned_integer()))
            .sum();
    }
    0
}

pub fn statvfs_usage(path: &Path) -> Result<DiskUsage, PlatformError> {
    let c = CString::new(path.as_os_str().as_bytes()).map_err(|e| PlatformError::Other(e.to_string()))?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c` est une chaîne C valide et `st` une structure initialisée.
    let rc = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
    if rc != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let frsize = st.f_frsize as u64;
    Ok(DiskUsage { total_bytes: st.f_blocks as u64 * frsize, free_bytes: st.f_bavail as u64 * frsize })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn privileged_script_quotes_everything() {
        let ops = [
            PrivilegedOp::MoveToTrash { path: "/Library/It's here".into(), dest: "/Users/u/.Trash/It's here".into() },
            PrivilegedOp::SystemService { plist: "/Library/LaunchDaemons/a.plist".into(), label: "com.a; rm -rf /".into(), enabled: false },
        ];
        let s = privileged_script(&ops);
        assert!(s.contains("/bin/mv -n -- '/Library/It'\\''s here' '/Users/u/.Trash/It'\\''s here'"), "{s}");
        assert!(s.contains("[ ! -L '/Users/u/.Trash' ]"), "{s}");
        assert!(s.contains("[ ! -L '/Users/u/.Trash/It'\\''s here' ] && /bin/mv"), "{s}");
        assert!(s.contains("disable 'system/com.a; rm -rf /'"), "{s}");
        assert!(s.contains("echo 'ok 1'"));
        // Même contenu une fois passé par AppleScript : guillemets et barres échappés.
        assert_eq!(applescript_escape(r#"a"b\c"#), r#"a\"b\\c"#);
    }

    #[test]
    fn parses_privileged_output_in_order() {
        let r = parse_privileged_output("ok 0\nfail 1\n", 3);
        assert!(r[0].is_ok());
        assert!(r[1].is_err());
        assert!(r[2].is_err(), "pas de réponse = échec");
    }

    #[test]
    fn hidden_volumes_of_the_data_container() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>Containers</key><array>
          <dict><key>Volumes</key><array>
            <dict><key>Roles</key><array><string>Preboot</string></array><key>CapacityInUse</key><integer>999</integer></dict>
          </array></dict>
          <dict><key>Volumes</key><array>
            <dict><key>Roles</key><array><string>Data</string></array><key>CapacityInUse</key><integer>5000</integer></dict>
            <dict><key>Roles</key><array><string>Preboot</string></array><key>CapacityInUse</key><integer>100</integer></dict>
            <dict><key>Roles</key><array><string>VM</string></array><key>CapacityInUse</key><integer>20</integer></dict>
            <dict><key>Roles</key><array><string>System</string></array><key>CapacityInUse</key><integer>700</integer></dict>
          </array></dict>
        </array></dict></plist>"#;
        let v: plist::Value = plist::from_bytes(xml).unwrap();
        assert_eq!(hidden_volumes_in(&v), 120);
    }

    #[test]
    fn disk_usage_is_coherent() {
        let u = statvfs_usage(Path::new("/")).unwrap();
        assert!(u.total_bytes > 0);
        assert!(u.free_bytes <= u.total_bytes);
    }
}

#[cfg(test)]
mod fda_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn probe_needs_one_existing_readable_folder() {
        let t = tempfile::tempdir().unwrap();
        let open = t.path().join("Mail");
        let locked = t.path().join("Messages");
        std::fs::create_dir(&open).unwrap();
        std::fs::create_dir(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let missing = t.path().join("com.apple.TCC");

        // Dossier absent (cas macOS 27) : ignoré, pas une preuve de refus.
        assert!(probe_readable(&[missing.clone(), open.clone()]));
        // Seulement un dossier illisible : pas d'accès.
        assert!(!probe_readable(&[missing.clone(), locked.clone()]));
        // Rien n'existe : pas d'accès.
        assert!(!probe_readable(&[missing]));
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
}
