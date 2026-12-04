//! Liste protégée : applications qu'on ne propose jamais de désinstaller.
use crate::i18n::tr;


/// Identifiant de BroomMyMac lui-même.
pub const SELF_BUNDLE_ID: &str = "app.broommymac";

/// Apps Apple installables depuis l'App Store, donc désinstallables sans risque.
/// Toute autre app `com.apple.*` est considérée comme un composant macOS.
const APPLE_REMOVABLE: &[&str] = &[
    "com.apple.dt.xcode",
    "com.apple.garageband10",
    "com.apple.imovieapp",
    "com.apple.iwork.keynote",
    "com.apple.iwork.pages",
    "com.apple.iwork.numbers",
    "com.apple.finalcutapp",
    "com.apple.logic10",
    "com.apple.motionapp",
    "com.apple.compressor",
    "com.apple.mainstage3",
    "com.apple.testflight",
    "com.apple.configurator.ui",
];

/// Préfixes d'éditeurs de logiciels de sécurité : à désinstaller avec leur
/// propre outil, jamais par suppression de fichiers.
const SECURITY_PREFIXES: &[&str] = &[
    "com.malwarebytes.",
    "com.bitdefender.",
    "com.sophos.",
    "com.crowdstrike.",
    "com.eset.",
    "com.kaspersky",
    "com.avast.",
    "com.avg.",
    "com.symantec.",
    "com.norton",
    "com.intego.",
    "com.objective-see.",
    "com.microsoft.wdav",
    "com.sentinelone.",
    "com.trendmicro.",
    "com.mcafee.",
];

/// Vrai si un nom de fichier appartient à une app Apple désinstallable
/// (ex. `com.apple.garageband10.plist`, `com.apple.dt.Xcode`).
pub fn is_removable_apple_item(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    APPLE_REMOVABLE.iter().any(|id| {
        n == *id || n.strip_prefix(id).is_some_and(|rest| rest.starts_with('.'))
    })
}

/// Renvoie la raison de la protection, ou `None` si l'app peut être désinstallée.
pub fn protection_for_bundle(bundle_id: &str) -> Option<&'static str> {
    let id = bundle_id.to_ascii_lowercase();
    if id == SELF_BUNDLE_ID {
        return Some(tr("BroomMyMac lui-même"));
    }
    if id.starts_with("com.apple.") && !APPLE_REMOVABLE.contains(&id.as_str()) {
        return Some(tr("Composant macOS"));
    }
    if SECURITY_PREFIXES.iter().any(|p| id.starts_with(p)) {
        return Some(tr("Logiciel de sécurité"));
    }
    if id.starts_with("org.python.") {
        return Some(tr("Composant de Python (runtime)"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apple_system_apps_are_protected() {
        assert!(protection_for_bundle("com.apple.Safari").is_some());
        assert!(protection_for_bundle("com.apple.systempreferences").is_some());
        assert!(protection_for_bundle("COM.APPLE.FINDER").is_some());
    }

    #[test]
    fn apple_store_apps_are_removable() {
        assert!(protection_for_bundle("com.apple.dt.Xcode").is_none());
        assert!(protection_for_bundle("com.apple.garageband10").is_none());
    }

    #[test]
    fn removable_apple_items() {
        assert!(is_removable_apple_item("com.apple.garageband10"));
        assert!(is_removable_apple_item("com.apple.garageband10.plist"));
        assert!(is_removable_apple_item("com.apple.dt.Xcode"));
        assert!(!is_removable_apple_item("com.apple.garageband10x"));
        assert!(!is_removable_apple_item("com.apple.finder.plist"));
    }

    #[test]
    fn security_and_self_are_protected() {
        assert_eq!(
            protection_for_bundle("com.malwarebytes.mbam.frontend.application"),
            Some("Logiciel de sécurité")
        );
        assert!(protection_for_bundle("app.broommymac").is_some());
    }

    #[test]
    fn regular_apps_are_not_protected() {
        assert!(protection_for_bundle("com.figma.Desktop").is_none());
        assert!(protection_for_bundle("com.spotify.client").is_none());
    }
}
