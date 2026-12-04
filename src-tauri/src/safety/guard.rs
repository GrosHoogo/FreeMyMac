//! Garde-fou : dernier contrôle avant toute action destructrice.
//! Il s'applique même à un plan validé par l'utilisateur. Dans le doute, il refuse.

use crate::i18n::{tr, trf};
use std::path::{Component, Path, PathBuf};

use super::protected::{is_removable_apple_item, protection_for_bundle};
use crate::model::PlannedAction;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Refusal(pub String);

fn refuse(msg: impl Into<String>) -> Refusal {
    Refusal(msg.into())
}

/// Dossiers dont rien ne doit jamais être touché, contenu compris.
const SYSTEM_SUBTREES: &[(&str, &str)] = &[
    ("/system", "dossier système macOS"),
    ("/usr", "dossier système Unix"),
    ("/bin", "dossier système Unix"),
    ("/sbin", "dossier système Unix"),
    ("/etc", "configuration système"),
    ("/private/etc", "configuration système"),
    ("/dev", "périphériques"),
    ("/cores", "dossier système"),
    ("/var/db", "base de données système"),
    ("/private/var/db", "base de données système"),
    ("/library/apple", "composant Apple"),
    ("/library/extensions", "pilote (extension noyau)"),
    ("/library/driverextensions", "pilote"),
    ("/library/systemextensions", "extension système"),
    ("/library/developer/commandlinetools", "outils en ligne de commande Xcode"),
    ("/library/frameworks", "framework partagé (Python, Mono…)"),
    ("/library/java", "environnement Java"),
    ("/library/keychains", "trousseaux"),
    ("/library/security", "sécurité"),
    ("/opt/homebrew", "géré par Homebrew (utiliser brew)"),
    ("/var/vm", "mémoire virtuelle"),
    ("/private/var/vm", "mémoire virtuelle"),
    ("/var/root", "compte root"),
    ("/private/var/root", "compte root"),
    ("/var/protected", "données protégées du système"),
    ("/private/var/protected", "données protégées du système"),
    ("/library/preferences/systemconfiguration", "configuration réseau"),
    ("/library/managed preferences", "réglages gérés par l'organisation (MDM)"),
    ("/library/updates", "mises à jour macOS"),
    ("/library/configurationprofiles", "profils de configuration"),
];

/// Seuls dossiers où une mise à la Corbeille en administrateur est permise :
/// ceux que la désinstallation et le nettoyage utilisent réellement. Tout le
/// reste du système est refusé, même s'il manque dans les listes ci-dessus.
const ADMIN_TRASH_ROOTS: &[&str] = &[
    "/applications",
    "/library/application support",
    "/library/caches",
    "/library/logs",
    "/library/preferences",
    "/library/launchagents",
    "/library/launchdaemons",
    "/library/privilegedhelpertools",
    "/library/internet plug-ins",
    "/library/audio/plug-ins",
    "/library/screen savers",
    "/users/shared",
];

/// Dossiers qui ne doivent jamais être supprimés eux-mêmes (leur contenu peut l'être).
const SYSTEM_EXACT: &[&str] = &[
    "/",
    "/applications",
    "/applications/utilities",
    "/library",
    "/library/application support",
    "/library/caches",
    "/library/launchagents",
    "/library/launchdaemons",
    "/library/preferences",
    "/library/privilegedhelpertools",
    "/library/logs",
    "/users",
    "/users/shared",
    "/private",
    "/private/var",
    "/private/tmp",
    "/var",
    "/tmp",
    "/opt",
    "/volumes",
];

const HOME_SUBTREES: &[(&str, &str)] = &[
    ("library/keychains", "trousseaux"),
    ("library/mobile documents", "iCloud Drive"),
    ("library/cloudstorage", "stockage cloud"),
    ("library/mail", "Mail"),
    ("library/messages", "Messages"),
    ("library/accounts", "comptes"),
];

const HOME_EXACT: &[&str] = &[
    "",
    "library",
    "library/application support",
    "library/caches",
    "library/preferences",
    "library/containers",
    "library/group containers",
    "library/launchagents",
    "library/logs",
    "library/saved application state",
    "library/httpstorages",
    "library/webkit",
    "library/cookies",
    "applications",
    "desktop",
    "documents",
    "downloads",
    "pictures",
    "movies",
    "music",
    "public",
    ".trash",
];

pub struct Guard {
    subtrees: Vec<(String, &'static str)>,
    exact: Vec<String>,
    admin_roots: Vec<String>,
}

/// Normalisation lexicale : chemin absolu, sans `..`, sans `.`.
fn lexical(path: &Path) -> Result<PathBuf, Refusal> {
    if !path.is_absolute() {
        return Err(refuse(tr("chemin relatif refusé")));
    }
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::RootDir => out.push("/"),
            Component::CurDir => {}
            Component::Normal(s) => out.push(s),
            Component::ParentDir => return Err(refuse(tr("chemin contenant « .. » refusé"))),
            Component::Prefix(_) => return Err(refuse(tr("chemin invalide"))),
        }
    }
    Ok(out)
}

/// Clé de comparaison insensible à la casse (APFS l'est par défaut).
fn key(path: &Path) -> String {
    let s = path.to_string_lossy().to_lowercase();
    if s.len() > 1 { s.trim_end_matches('/').to_string() } else { s }
}

impl Guard {
    pub fn new(home: &Path, app_data_dir: &Path) -> Self {
        let mut g = Guard { subtrees: Vec::new(), exact: Vec::new(), admin_roots: ADMIN_TRASH_ROOTS.iter().map(|s| s.to_string()).collect() };
        for (p, why) in SYSTEM_SUBTREES {
            g.subtrees.push((p.to_string(), why));
        }
        g.exact.extend(SYSTEM_EXACT.iter().map(|s| s.to_string()));

        // Le dossier personnel peut être un lien (ex. /var → /private/var) :
        // on enregistre la forme donnée ET la forme résolue.
        let mut homes = vec![home.to_path_buf()];
        if let Ok(c) = home.canonicalize() {
            homes.push(c);
        }
        for h in &homes {
            for rel in HOME_EXACT {
                g.exact.push(key(&h.join(rel)));
            }
            for (rel, why) in HOME_SUBTREES {
                g.subtrees.push((key(&h.join(rel)), why));
            }
        }
        let mut data = vec![app_data_dir.to_path_buf()];
        if let Ok(c) = app_data_dir.canonicalize() {
            data.push(c);
        }
        for d in data {
            g.subtrees.push((key(&d), "données de FreeMyMac (journal, sauvegardes)"));
        }
        g
    }

    fn check_rules(&self, path: &Path) -> Result<(), Refusal> {
        let k = key(path);
        if path.components().count() < 3 {
            return Err(refuse(trf("dossier à la racine du disque : {path}", &[("path", &path.display())])));
        }
        for ex in &self.exact {
            if &k == ex {
                return Err(refuse(trf("dossier essentiel : {path}", &[("path", &path.display())])));
            }
        }
        for (sub, why) in &self.subtrees {
            if &k == sub || k.starts_with(&format!("{sub}/")) {
                return Err(refuse(trf("protégé ({why}) : {path}", &[("why", &tr(why)), ("path", &path.display())])));
            }
        }
        // Fichiers d'Apple dans ~/Library (préférences, conteneurs…),
        // sauf ceux des apps Apple désinstallables (GarageBand, Xcode…).
        for c in path.components() {
            if let Component::Normal(s) = c {
                let name = s.to_string_lossy();
                if name.to_lowercase().starts_with("com.apple.") && !is_removable_apple_item(&name) {
                    return Err(refuse(trf("élément Apple : {path}", &[("path", &path.display())])));
                }
            }
        }
        Ok(())
    }

    /// Vérifie un chemin, sous sa forme écrite puis sous sa forme résolue
    /// (pour qu'un lien symbolique ne puisse pas mener dans une zone protégée).
    pub fn check_path(&self, path: &Path) -> Result<(), Refusal> {
        let lex = lexical(path)?;
        self.check_rules(&lex)?;
        if lex.symlink_metadata().is_ok() {
            let parent = lex.parent().ok_or_else(|| refuse(tr("pas de dossier parent")))?;
            let name = lex.file_name().ok_or_else(|| refuse(tr("nom de fichier manquant")))?;
            let resolved = parent
                .canonicalize()
                .map_err(|e| refuse(trf("impossible de résoudre le chemin : {e}", &[("e", &e)])))?
                .join(name);
            self.check_rules(&resolved)?;
        }
        Ok(())
    }

    /// Une mise à la Corbeille en administrateur n'est permise que sous les
    /// dossiers de `ADMIN_TRASH_ROOTS` (forme écrite et forme résolue).
    pub fn check_admin_target(&self, path: &Path) -> Result<(), Refusal> {
        let lex = lexical(path)?;
        let mut forms = vec![lex.clone()];
        if let (Some(parent), Some(name)) = (lex.parent(), lex.file_name())
            && let Ok(p) = parent.canonicalize()
        {
            forms.push(p.join(name));
        }
        let inside = |p: &PathBuf| {
            let k = key(p);
            self.admin_roots.iter().any(|r| k.starts_with(&format!("{r}/")))
        };
        if forms.iter().all(inside) {
            Ok(())
        } else {
            Err(refuse(trf("emplacement système non pris en charge : {path}", &[("path", &path.display())])))
        }
    }

    /// Tests : autorise un dossier temporaire comme s'il était un dossier système permis.
    #[cfg(test)]
    pub fn allow_admin_root(&mut self, dir: &Path) {
        self.admin_roots.push(key(dir));
        if let Ok(c) = dir.canonicalize() {
            self.admin_roots.push(key(&c));
        }
    }

    pub fn check_action(&self, action: &PlannedAction) -> Result<(), Refusal> {
        if let Some(id) = &action.bundle_id {
            if let Some(why) = protection_for_bundle(id) {
                return Err(refuse(trf("application protégée ({why})", &[("why", &why)])));
            }
        }
        self.check_path(Path::new(&action.target))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guard() -> Guard {
        Guard::new(
            Path::new("/Users/test"),
            Path::new("/Users/test/Library/Application Support/app.freemymac"),
        )
    }

    fn refused(p: &str) -> bool {
        guard().check_path(Path::new(p)).is_err()
    }

    #[test]
    fn refuses_system_locations() {
        for p in [
            "/",
            "/System/Library/CoreServices",
            "/system/library",
            "/usr/bin/ls",
            "/usr/local/bin/brew",
            "/private/etc/hosts",
            "/Library/Extensions/Foo.kext",
            "/Library/Developer/CommandLineTools",
            "/Library/Frameworks/Python.framework",
            "/System/Applications/Utilities/Terminal.app",
            "/Applications/Utilities",
            "/opt/homebrew/Cellar/wget",
            "/Library/Preferences/SystemConfiguration",
            "/Library/Preferences/SystemConfiguration/preferences.plist",
            "/private/var/vm/sleepimage",
            "/var/vm/swapfile0",
            "/private/var/root/.ssh",
            "/private/var/protected",
            "/Library/Managed Preferences",
            "/Library/Updates",
        ] {
            assert!(refused(p), "aurait dû refuser {p}");
        }
    }

    #[test]
    fn refuses_essential_folders_themselves() {
        for p in [
            "/Applications",
            "/Applications/",
            "/Library",
            "/Users",
            "/Users/test",
            "/Users/test/Library",
            "/Users/test/Library/Caches",
            "/Users/test/Library/Application Support",
            "/Users/test/Downloads",
            "/Users/test/Documents",
            "/Users/test/.Trash",
            "/Library/LaunchDaemons",
        ] {
            assert!(refused(p), "aurait dû refuser {p}");
        }
    }

    #[test]
    fn refuses_sensitive_user_data() {
        assert!(refused("/Users/test/Library/Keychains/login.keychain-db"));
        assert!(refused("/Users/test/Library/Mobile Documents/com~apple~CloudDocs/x"));
        assert!(refused("/Users/test/Library/Mail/V10"));
        assert!(refused("/Users/test/Library/Application Support/app.freemymac/journal.jsonl"));
        assert!(refused("/Users/test/Library/Preferences/com.apple.finder.plist"));
        assert!(refused("/Users/test/Library/Containers/com.apple.Notes"));
        // Les restes d'une app Apple désinstallable restent autorisés.
        assert!(!refused("/Users/test/Library/Containers/com.apple.garageband10"));
        assert!(!refused("/Users/test/Library/Preferences/com.apple.garageband10.plist"));
    }

    #[test]
    fn refuses_malformed_paths() {
        assert!(refused("Applications/Figma.app"));
        assert!(refused("/Applications/../System"));
        assert!(refused("/Users/test/Library/Caches/../../Documents"));
        assert!(refused("/foo"));
    }

    #[test]
    fn allows_normal_targets() {
        for p in [
            "/Applications/Figma.app",
            "/Users/test/Library/Caches/com.figma.Desktop",
            "/Users/test/Library/Application Support/Figma",
            "/Users/test/Library/Preferences/com.figma.Desktop.plist",
            "/Users/test/Downloads/Figma-installer.dmg",
            "/Library/LaunchDaemons/com.docker.vmnetd.plist",
        ] {
            assert!(!refused(p), "aurait dû autoriser {p}");
        }
    }

    #[test]
    fn refuses_protected_bundles() {
        let a = PlannedAction {
            id: "1".into(),
            kind: crate::model::ActionKind::MoveToTrash,
            target: "/Applications/Safari.app".into(),
            bundle_id: Some("com.apple.Safari".into()),
            size_bytes: None,
            reason: "test".into(),
            needs_admin: false,
            argument: None,
        };
        assert!(guard().check_action(&a).is_err());
    }

    #[test]
    fn admin_moves_only_under_known_system_folders() {
        let g = guard();
        for ok in [
            "/Applications/Figma.app",
            "/Library/Application Support/Figma",
            "/Library/LaunchDaemons/com.docker.vmnetd.plist",
            "/Library/PrivilegedHelperTools/com.docker.vmnetd",
            "/Users/Shared/Figma",
        ] {
            assert!(g.check_admin_target(Path::new(ok)).is_ok(), "aurait dû autoriser {ok}");
        }
        for bad in [
            "/private/var/log/system.log",
            "/private/var/folders/xy/abc",
            "/Library/Printers/Foo",
            "/Library/Application Support",
            "/Users/test/Library/Caches/x",
            "/Volumes/Disk/x",
        ] {
            assert!(g.check_admin_target(Path::new(bad)).is_err(), "aurait dû refuser {bad}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symlink_escaping_into_protected_zone() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        std::fs::create_dir_all(home.join("Library/Caches")).unwrap();
        std::fs::create_dir_all(home.join("Documents")).unwrap();
        let g = Guard::new(&home, &tmp.path().join("data"));
        // Un lien dont le nom paraît anodin mais qui pointe vers ~/Documents :
        // le lien lui-même est vérifié (c'est lui qui part à la corbeille, pas sa cible).
        let link = home.join("Library/Caches/innocent");
        std::os::unix::fs::symlink(home.join("Documents"), &link).unwrap();
        assert!(g.check_path(&link).is_ok());
        // En revanche, un chemin qui TRAVERSE un lien vers une zone protégée est refusé.
        let docs_link = home.join("Library/Caches/docs");
        std::os::unix::fs::symlink(&home, &docs_link).unwrap();
        std::fs::write(home.join("Documents/thesis.pdf"), b"x").unwrap();
        assert!(g.check_path(&docs_link.join("Documents")).is_err());
    }
}
