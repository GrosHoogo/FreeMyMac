//! Traduction des textes montrés à l'utilisateur, façon gettext : le texte
//! français sert de clé, `EN` donne l'anglais. L'anglais est la langue par défaut.
//! Les journaux techniques restent tels quels.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::LazyLock;

/// En test, le français reste la langue active : les tests vérifient les textes d'origine.
static FRENCH: AtomicBool = AtomicBool::new(cfg!(test));

pub fn set_language(lang: &str) {
    FRENCH.store(lang == "fr", Ordering::Relaxed);
}

pub fn is_french() -> bool {
    FRENCH.load(Ordering::Relaxed)
}

/// Traduit un texte français dans la langue choisie.
pub fn tr(fr: &'static str) -> &'static str {
    translate(fr, is_french())
}

/// Traduit puis remplace les `{nom}` par leurs valeurs.
pub fn trf(fr: &'static str, vars: &[(&str, &dyn Display)]) -> String {
    let mut s = tr(fr).to_string();
    for (k, v) in vars {
        s = s.replace(&format!("{{{k}}}"), &v.to_string());
    }
    s
}

/// Retraduit un texte déjà produit dans l'autre langue (résultats gardés en mémoire).
/// Gère aussi les textes à variables (« 3 éléments » ↔ « 3 items »). Inconnu : inchangé.
pub fn retranslate(s: &str, to_french: bool) -> String {
    for (fr, en) in PAIRS {
        let (from, to) = if to_french { (en, fr) } else { (fr, en) };
        if let Some(vars) = match_template(from, s) {
            let mut out = to.to_string();
            for (k, v) in vars {
                out = out.replace(&format!("{{{k}}}"), &v);
            }
            return out;
        }
    }
    s.to_string()
}

/// Si `s` suit le modèle `template` (avec des `{nom}`), renvoie les valeurs des variables.
fn match_template(template: &str, s: &str) -> Option<Vec<(String, String)>> {
    // Découpe en morceaux fixes et noms de variables, en alternance.
    let mut fixed = vec![String::new()];
    let mut names = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let close = rest[open..].find('}')? + open;
        fixed.last_mut()?.push_str(&rest[..open]);
        names.push(rest[open + 1..close].to_string());
        fixed.push(String::new());
        rest = &rest[close + 1..];
    }
    fixed.last_mut()?.push_str(rest);

    let mut s = s.strip_prefix(fixed[0].as_str())?;
    let mut vars = Vec::new();
    for (i, name) in names.iter().enumerate() {
        let next = &fixed[i + 1];
        let last = i + 1 == names.len();
        let end = if last {
            if !s.ends_with(next.as_str()) || s.len() < next.len() {
                return None;
            }
            s.len() - next.len()
        } else {
            s.find(next.as_str())?
        };
        let value = &s[..end];
        if value.is_empty() {
            return None;
        }
        vars.push((name.clone(), value.to_string()));
        s = &s[end + next.len()..];
    }
    (names.is_empty() && s.is_empty() || !names.is_empty()).then_some(vars)
}

fn translate(fr: &'static str, french: bool) -> &'static str {
    if french {
        return fr;
    }
    EN.get(fr).copied().unwrap_or(fr)
}

static EN: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| PAIRS.iter().copied().collect());

const PAIRS: &[(&str, &str)] = &[
    // --- Catégories du disque ---
    ("Applications", "Applications"),
    ("Apps installées dans Applications", "Apps installed in Applications"),
    ("Documents", "Documents"),
    ("Votre dossier Documents", "Your Documents folder"),
    ("Téléchargements", "Downloads"),
    ("Votre dossier Téléchargements", "Your Downloads folder"),
    ("Bureau", "Desktop"),
    ("Fichiers posés sur le Bureau", "Files on your Desktop"),
    ("Photos et images", "Photos and images"),
    ("Dossier Images et photothèque", "Pictures folder and photo library"),
    ("Vidéos", "Movies"),
    ("Dossier Vidéos", "Movies folder"),
    ("Musique", "Music"),
    ("Dossier Musique", "Music folder"),
    ("iCloud Drive", "iCloud Drive"),
    ("Copies locales de vos fichiers iCloud (protégé)", "Local copies of your iCloud files (protected)"),
    ("Mail et Messages", "Mail and Messages"),
    ("Messages et pièces jointes (protégé)", "Messages and attachments (protected)"),
    ("Développement", "Developer"),
    ("Xcode, simulateurs, Docker, Homebrew, caches npm/cargo…", "Xcode, simulators, Docker, Homebrew, npm/cargo caches…"),
    ("Données des apps", "App data"),
    ("Bibliothèque : réglages, caches et données des apps", "Library: app settings, caches and data"),
    ("Autres fichiers personnels", "Other personal files"),
    ("Le reste de votre dossier personnel", "Everything else in your home folder"),
    ("Autres utilisateurs et partagé", "Other users and shared"),
    ("Autres comptes et dossier Partagé", "Other accounts and the Shared folder"),
    ("macOS", "macOS"),
    ("Le système lui-même (protégé)", "The system itself (protected)"),
    ("Données système", "System Data"),
    (
        "Mémoire virtuelle, journaux, caches système, Bibliothèque partagée…",
        "Virtual memory, logs, system caches, shared Library…",
    ),
    ("Autres", "Other"),
    ("Le reste du disque", "Everything else on the disk"),
    ("Volumes système cachés", "Hidden system volumes"),
    (
        "Démarrage, récupération, mémoire virtuelle et mises à jour de macOS (protégé)",
        "macOS startup, recovery, virtual memory and updates (protected)",
    ),
    ("Réservé par macOS", "Reserved by macOS"),
    (
        "Index Spotlight, historique des versions, instantanés et espace purgeable : fermés à toutes les apps",
        "Spotlight index, version history, snapshots and purgeable space: closed to every app",
    ),
    ("{n} autres éléments", "{n} other items"),
    (
        "trop d'éléments pour être listés un par un : ouvrez le dossier dans le Finder",
        "too many items to list one by one: open the folder in Finder",
    ),
    ("introuvable (déjà supprimé ?)", "not found (already deleted?)"),
    ("élément introuvable dans l'analyse", "item not found in the scan"),
    ("analyse du disque indisponible en mode démonstration", "disk scan unavailable in demo mode"),
    ("une analyse est déjà en cours", "a scan is already running"),
    // --- Nettoyage ---
    ("Caches des applications", "App caches"),
    ("Fichiers temporaires que les apps recréent au besoin.", "Temporary files apps recreate when needed."),
    ("DerivedData (builds intermédiaires)", "DerivedData (intermediate builds)"),
    ("Symboles des appareils iOS", "iOS device symbols"),
    ("Caches des simulateurs", "Simulator caches"),
    ("Archives d'apps", "App archives"),
    ("Xcode", "Xcode"),
    (
        "Builds intermédiaires, symboles et caches de simulateurs. Les archives ne sont pas cochées.",
        "Intermediate builds, symbols and simulator caches. Archives are not preselected.",
    ),
    ("Vieux installeurs", "Old installers"),
    (
        "Fichiers .dmg, .pkg et .xip de plus de 30 jours dans Téléchargements (.zip non cochés).",
        ".dmg, .pkg and .xip files older than 30 days in Downloads (.zip not preselected).",
    ),
    ("Journaux", "Logs"),
    ("Fichiers de logs des apps et rapports de plantage.", "App log files and crash reports."),
    ("Cache des téléchargements Homebrew", "Homebrew download cache"),
    ("Homebrew", "Homebrew"),
    ("Téléchargements gardés en cache par Homebrew.", "Downloads cached by Homebrew."),
    ("Corbeille", "Trash"),
    (
        "Vider la Corbeille est définitif : ces fichiers ne pourront pas être récupérés.",
        "Emptying the Trash is permanent: these files can’t be recovered.",
    ),
    ("{n} élément", "{n} item"),
    ("{n} éléments", "{n} items"),
    ("Sauvegarde d'appareil iOS {id}", "iOS device backup {id}"),
    ("Gros fichiers", "Large files"),
    (
        "Fichiers de plus de 1 Go. À vérifier un par un : jamais cochés d'office.",
        "Files over 1 GB. Check them one by one: never preselected.",
    ),
    ("aucun élément de la dernière analyse : relancez-la", "no item from the last scan: run it again"),
    // --- Inventaire ---
    ("Recherche des applications", "Finding applications"),
    ("Origine des applications", "Checking where apps come from"),
    ("Analyse des applications", "Analyzing applications"),
    ("Jeux Steam et Epic", "Steam and Epic games"),
    ("Terminé", "Done"),
    ("Correspond exactement à l'identifiant {id}", "Exactly matches the identifier {id}"),
    ("Porte le nom de l'app « {name} »", "Named after the app “{name}”"),
    ("FreeMyMac lui-même", "FreeMyMac itself"),
    ("Composant macOS", "macOS component"),
    ("Logiciel de sécurité", "Security software"),
    ("Composant de Python (runtime)", "Python component (runtime)"),
    // --- Désinstallation et démarrage ---
    ("Désinstalleur Adobe Creative Cloud", "Adobe Creative Cloud uninstaller"),
    ("à désinstaller avec {label}", "uninstall it with {label}"),
    ("plan introuvable ou déjà exécuté", "plan not found or already run"),
    ("élément introuvable", "item not found"),
    ("aucun résultat", "no result"),
    // --- Garde-fou ---
    ("dossier système macOS", "macOS system folder"),
    ("dossier système Unix", "Unix system folder"),
    ("configuration système", "system configuration"),
    ("périphériques", "devices"),
    ("dossier système", "system folder"),
    ("base de données système", "system database"),
    ("extension système", "system extension"),
    ("framework partagé (Python, Mono…)", "shared framework (Python, Mono…)"),
    ("sécurité", "security"),
    ("géré par Homebrew (utiliser brew)", "managed by Homebrew (use brew)"),
    ("données de FreeMyMac (journal, sauvegardes)", "FreeMyMac data (log, backups)"),
    ("chemin relatif refusé", "relative path refused"),
    ("chemin contenant « .. » refusé", "path containing “..” refused"),
    ("dossier à la racine du disque : {path}", "folder at the root of the disk: {path}"),
    ("protégé ({why}) : {path}", "protected ({why}): {path}"),
    ("élément Apple : {path}", "Apple item: {path}"),
    ("impossible de résoudre le chemin : {e}", "can’t resolve the path: {e}"),
    ("application protégée ({why})", "protected application ({why})"),
    // --- Exécution ---
    ("seule la Corbeille de l'utilisateur peut être vidée", "only the user’s Trash can be emptied"),
    ("Homebrew ne doit pas être lancé en administrateur", "Homebrew must not run as administrator"),
    ("un service se règle par son fichier .plist", "a service is set through its .plist file"),
    ("simulation : rien n'a été modifié", "simulation: nothing was changed"),
    ("placé dans la Corbeille", "moved to the Trash"),
    ("Corbeille vidée", "Trash emptied"),
    ("désinstallé par Homebrew", "uninstalled by Homebrew"),
    ("réactivé", "enabled"),
    ("désactivé", "disabled"),
    ("placé dans la Corbeille (administrateur)", "moved to the Trash (administrator)"),
    ("réactivé (administrateur)", "enabled (administrator)"),
    ("désactivé (administrateur)", "disabled (administrator)"),
    ("non exécuté", "not run"),
    ("mot de passe administrateur refusé ou annulé", "administrator password refused or cancelled"),
    ("échec de brew uninstall", "brew uninstall failed"),
    ("échec de launchctl", "launchctl failed"),
    ("échec de l'élévation", "privilege elevation failed"),
    ("aucune réponse", "no response"),
    ("échec de l'opération administrateur", "administrator operation failed"),
    ("FreeMyMac doit modifier des éléments du système.", "FreeMyMac needs to change system items."),
    ("Pour désactiver la simulation, tapez « {phrase} ».", "To turn off simulation, type “{phrase}”."),
    // --- Divers ---
    ("composant Apple", "Apple component"),
    ("pilote (extension noyau)", "driver (kernel extension)"),
    ("pilote", "driver"),
    ("outils en ligne de commande Xcode", "Xcode command line tools"),
    ("environnement Java", "Java runtime"),
    ("trousseaux", "keychains"),
    ("stockage cloud", "cloud storage"),
    ("Mail", "Mail"),
    ("Messages", "Messages"),
    ("comptes", "accounts"),
    ("mémoire virtuelle", "virtual memory"),
    ("compte root", "root account"),
    ("données protégées du système", "protected system data"),
    ("configuration réseau", "network configuration"),
    ("réglages gérés par l'organisation (MDM)", "settings managed by your organization (MDM)"),
    ("mises à jour macOS", "macOS updates"),
    ("profils de configuration", "configuration profiles"),
    ("emplacement système non pris en charge : {path}", "unsupported system location: {path}"),
    ("aperçu expiré : préparez-le de nouveau", "preview expired: prepare it again"),
    ("indisponible en mode démonstration", "unavailable in demo mode"),
    ("Fichiers de plus de 100 Mo, à filtrer par taille, ancienneté ou dossier. Jamais cochés d'office.", "Files over 100 MB, to filter by size, age or folder. Never preselected."),
    ("Fichiers en double", "Duplicate files"),
    ("Copies strictement identiques (comparées octet par octet). La plus récente de chaque groupe est gardée ; les autres sont proposées.", "Exactly identical copies (compared byte by byte). The newest of each group is kept; the others are suggested."),
    ("Recréés au prochain build : builds intermédiaires, symboles et caches de simulateurs. Les archives ne sont pas cochées.", "Recreated on the next build: intermediate builds, symbols and simulator caches. Archives aren't preselected."),
    ("Anciens simulateurs", "Old simulators"),
    ("Simulateurs dont la version d'iOS n'est plus installée : ils ne peuvent plus démarrer.", "Simulators whose iOS version is no longer installed: they can't start anymore."),
    ("Dépendances des projets", "Project dependencies"),
    ("Dossiers node_modules et target (Rust), recréés par npm install ou cargo build. Cochés seulement pour les projets inactifs depuis 30 jours.", "node_modules and Rust target folders, recreated by npm install or cargo build. Preselected only for projects idle for 30 days."),
    ("Caches des gestionnaires de paquets", "Package manager caches"),
    ("Homebrew, npm, Yarn, Cargo, pip… Les paquets sont retéléchargés au besoin.", "Homebrew, npm, Yarn, Cargo, pip… Packages are downloaded again when needed."),
    ("Disque virtuel de Docker", "Docker virtual disk"),
    ("Images, conteneurs et volumes. À nettoyer avec Docker lui-même : FreeMyMac ne touche pas à son disque virtuel.", "Images, containers and volumes. Clean them with Docker itself: FreeMyMac doesn't touch its virtual disk."),
    ("Recréé par « {tool} »", "Recreated by “{tool}”"),
    ("Restes d'apps supprimées", "Leftovers of deleted apps"),
    ("Fichiers d'apps qui ne sont plus installées, d'aucun éditeur encore présent sur le Mac. À vérifier : rien n'est coché d'office.", "Files from apps that are no longer installed, from no developer still present on the Mac. Review them: nothing is preselected."),
    ("Cargo (paquets téléchargés)", "Cargo (downloaded packages)"),
    ("Cargo (sources décompressées)", "Cargo (unpacked sources)"),
    ("Cargo (dépôts git)", "Cargo (git repositories)"),
    ("Go (cache de compilation)", "Go (build cache)"),
    ("FreeMyMac.app introuvable : lancez « npm run app ».", "FreeMyMac.app not found: run “npm run app”."),
    ("macOS n'a pas pu retirer l'accès : désactivez FreeMyMac dans les Réglages.", "macOS couldn't remove the access: turn FreeMyMac off in System Settings."),
    ("chemin invalide", "invalid path"),
    ("dossier essentiel : {path}", "essential folder: {path}"),
    ("pas de dossier parent", "no parent folder"),
    ("nom de fichier manquant", "missing file name"),
    ("nom de cask Homebrew invalide", "invalid Homebrew cask name"),
    ("nom de service invalide", "invalid service name"),
    ("journal indisponible : {e}", "log unavailable: {e}"),
    ("sauvegarde impossible : {e}", "backup failed: {e}"),
    ("action impossible en administrateur", "action not possible as administrator"),
    ("{msg} · sauvegarde : {path}", "{msg} · backup: {path}"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                sources(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("i18n.rs") {
                out.push((p.display().to_string(), fs::read_to_string(&p).unwrap()));
            }
        }
    }

    /// Littéraux passés à tr("…") ou trf("…", …).
    fn literals(src: &str) -> Vec<String> {
        let mut out = Vec::new();
        for pat in ["tr(\"", "trf(\""] {
            for (i, _) in src.match_indices(pat) {
                let prev = src[..i].chars().next_back();
                if prev.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let rest = &src[i + pat.len()..];
                if let Some(end) = rest.find('"') {
                    out.push(rest[..end].to_string());
                }
            }
        }
        out
    }

    #[test]
    fn every_translated_text_has_english() {
        let mut files = Vec::new();
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
        let mut missing = Vec::new();
        for (f, src) in &files {
            for s in literals(src) {
                if !EN.contains_key(s.as_str()) {
                    missing.push(format!("{f} → {s}"));
                }
            }
        }
        assert!(missing.is_empty(), "sans traduction anglaise : {missing:#?}");
    }

    #[test]
    fn english_keeps_the_same_variables() {
        let vars = |s: &str| {
            let mut v: Vec<String> = s.split('{').skip(1).filter_map(|x| x.split_once('}').map(|(k, _)| k.to_string())).collect();
            v.sort();
            v
        };
        for (fr, en) in PAIRS {
            assert_eq!(vars(fr), vars(en), "{fr}");
        }
    }

    #[test]
    fn retranslates_results_kept_in_memory() {
        assert_eq!(retranslate("Corbeille", false), "Trash");
        assert_eq!(retranslate("Trash", true), "Corbeille");
        assert_eq!(retranslate("3 éléments", false), "3 items");
        assert_eq!(retranslate("1 item", true), "1 élément");
        assert_eq!(retranslate("Sauvegarde d'appareil iOS 00008030", false), "iOS device backup 00008030");
        assert_eq!(retranslate("Logiciel de sécurité", false), "Security software");
        // Un nom de fichier n'est jamais touché.
        assert_eq!(retranslate("Google Chrome", false), "Google Chrome");
        assert_eq!(retranslate("Trash old", true), "Trash old");
    }

    #[test]
    fn translates_to_english_or_keeps_french() {
        assert_eq!(translate("Corbeille", false), "Trash");
        assert_eq!(translate("Corbeille", true), "Corbeille");
        assert_eq!(translate("absent du dictionnaire", false), "absent du dictionnaire");
    }
}
