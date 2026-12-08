//! Types partagés entre le backend et le frontend.
//! Chaque type marqué `#[ts(export)]` est généré en TypeScript dans `src/bindings/`
//! lors de `cargo test`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// D'où provient une application.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AppSource {
    /// Glissée dans /Applications (DMG, ZIP…).
    Manual,
    AppStore,
    Homebrew,
    Steam,
    Epic,
    /// Installée par un paquet .pkg (reçu pkgutil).
    Pkg,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AppCategory {
    Productivity,
    Developer,
    Creative,
    Games,
    Utilities,
    Communication,
    Entertainment,
    Other,
}

/// Une application installée. Les champs inconnus restent `null` : on n'invente rien.
#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppInfo {
    pub id: String,
    pub name: String,
    pub bundle_id: Option<String>,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub path: String,
    #[ts(type = "number | null")]
    pub size_bytes: Option<u64>,
    /// Vrai si la taille vient d'une estimation (manifeste) et non d'un parcours disque.
    pub size_is_estimate: bool,
    pub installed_at: Option<DateTime<Utc>>,
    /// `null` = inconnue : aucune source fiable n'a donné de date.
    pub last_used_at: Option<DateTime<Utc>>,
    /// D'où vient `last_used_at` (affiché à l'utilisateur).
    pub last_used_source: Option<UsageSource>,
    pub source: AppSource,
    pub category: AppCategory,
    /// Icône PNG en data-URL, ou `null`.
    pub icon: Option<String>,
    /// Couleur dominante de l'icône (#RRGGBB), utilisée pour le fond ambiant.
    pub accent_color: Option<String>,
    /// Raison de la protection si l'app ne doit pas être désinstallée.
    pub protection: Option<String>,
}

/// Origine d'une date de dernière utilisation.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum UsageSource {
    /// Spotlight (kMDItemLastUsedDate).
    Spotlight,
    /// Dernier lancement enregistré par Steam.
    Steam,
    /// Dernière modification des fichiers que l'app écrit (préférences, caches…).
    AppFiles,
}

#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiskUsage {
    #[ts(type = "number")]
    pub total_bytes: u64,
    #[ts(type = "number")]
    pub free_bytes: u64,
}

/// Type d'action destructrice. Toute nouvelle action passe obligatoirement par l'executor.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ActionKind {
    MoveToTrash,
    /// Vide la Corbeille de l'utilisateur (définitif). Cible : `~/.Trash` uniquement.
    EmptyTrash,
    /// `brew uninstall --cask <argument>` ; cible : l'app installée par ce cask.
    BrewUninstallCask,
    /// `launchctl disable` ; cible : le .plist, argument : le label du service.
    DisableStartup,
    /// `launchctl enable` ; cible : le .plist, argument : le label du service.
    EnableStartup,
}

#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlannedAction {
    pub id: String,
    pub kind: ActionKind,
    pub target: String,
    /// Identifiant de l'app concernée, pour vérifier la liste protégée.
    pub bundle_id: Option<String>,
    #[ts(type = "number | null")]
    pub size_bytes: Option<u64>,
    /// Pourquoi cette action est proposée (affiché à l'utilisateur).
    pub reason: String,
    pub needs_admin: bool,
    /// Paramètre propre au type d'action (nom du cask, label du service).
    pub argument: Option<String>,
}

/// Plan d'actions présenté à l'utilisateur avant toute exécution.
#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ActionPlan {
    pub id: String,
    pub title: String,
    pub created_at: DateTime<Utc>,
    pub actions: Vec<PlannedAction>,
}

impl ActionPlan {
    pub fn new(title: impl Into<String>, actions: Vec<PlannedAction>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            title: title.into(),
            created_at: Utc::now(),
            actions,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OutcomeStatus {
    /// Dry run : rien n'a été touché.
    Simulated,
    Done,
    /// Bloqué par le garde-fou.
    Refused,
    Failed,
}

#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ActionOutcome {
    pub action_id: String,
    pub target: String,
    pub status: OutcomeStatus,
    pub message: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExecutionReport {
    pub plan_id: String,
    pub dry_run: bool,
    pub outcomes: Vec<ActionOutcome>,
    #[ts(type = "number")]
    pub freed_bytes: u64,
    /// Ce qui aurait été libéré (simulation) ou l'a été (réel).
    #[ts(type = "number")]
    pub planned_bytes: u64,
}

/// Comment une app sera désinstallée.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum UninstallMethod {
    Trash,
    Brew { command: String },
    /// Désinstalleur de l'éditeur : FreeMyMac ne le lance pas lui-même.
    Vendor { label: String },
    /// Jeu géré par son lanceur (Steam, Epic) : à désinstaller depuis celui-ci.
    Launcher { label: String },
}

#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UninstallTarget {
    pub app: AppInfo,
    pub method: UninstallMethod,
    pub leftovers: Vec<Leftover>,
}

#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RefusedApp {
    pub app: AppInfo,
    pub reason: String,
}

/// Aperçu d'une désinstallation. L'exécution ne peut que retirer des restes de cet aperçu.
#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UninstallPreview {
    pub plan_id: String,
    pub targets: Vec<UninstallTarget>,
    pub refused: Vec<RefusedApp>,
}

/// Résultat d'une bascule au démarrage : l'élément tel qu'il est maintenant.
#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StartupChange {
    pub item: StartupItem,
    pub outcome: ActionOutcome,
}

#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JournalEntry {
    pub at: DateTime<Utc>,
    pub dry_run: bool,
    pub plan_id: Option<String>,
    pub action: String,
    pub target: Option<String>,
    pub status: String,
    pub message: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Settings {
    /// Mode simulation : activé par défaut.
    pub dry_run: bool,
    /// Langue de l'interface : "en" (par défaut) ou "fr".
    #[serde(default = "default_language")]
    pub language: String,
    /// La demande d'accès complet au disque a déjà été montrée une fois :
    /// elle ne s'ouvre plus d'elle-même, même après avoir quitté l'app.
    #[serde(default)]
    pub access_prompted: bool,
}

fn default_language() -> String {
    "en".into()
}

impl Default for Settings {
    fn default() -> Self {
        Self { dry_run: true, language: default_language(), access_prompted: false }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BackendInfo {
    pub platform: String,
    pub version: String,
    pub data_dir: String,
    /// Faux quand le programme tourne hors de `FreeMyMac.app` (`npm run tauri dev`) :
    /// macOS rattache alors ses autorisations au terminal qui l'a lancé, pas à l'app.
    pub bundled: bool,
}

/// Progression d'une analyse, envoyée au frontend par l'événement `scan-progress`.
#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScanProgress {
    pub phase: String,
    pub done: u32,
    pub total: u32,
    pub current: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Confidence {
    High,
    Medium,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LeftoverKind {
    ApplicationSupport,
    Caches,
    Preferences,
    Containers,
    Logs,
    SavedState,
    LaunchAgent,
    Helper,
}

/// Fichier laissé par une app, trouvé en lecture seule.
#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Leftover {
    pub id: String,
    pub app_id: String,
    pub path: String,
    pub kind: LeftoverKind,
    #[ts(type = "number")]
    pub size_bytes: u64,
    pub confidence: Confidence,
    pub reason: String,
    pub needs_admin: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CleanupItem {
    pub id: String,
    pub label: String,
    pub path: String,
    #[ts(type = "number")]
    pub size_bytes: u64,
    pub modified_at: Option<DateTime<Utc>>,
    pub preselected: bool,
    /// Précision affichée sous le nom (dossier du projet, copie gardée…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub detail: Option<String>,
    /// Doublons : chemin de la copie gardée, commun à tout le groupe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub keep: Option<String>,
    /// Date de dernière ouverture connue de Spotlight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub opened_at: Option<DateTime<Utc>>,
    /// À nettoyer soi-même avec cette commande : FreeMyMac n'y touche pas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub manual: Option<String>,
}

/// Section de l'écran Nettoyage.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CleanupGroup {
    #[default]
    System,
    Developer,
    Files,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CleanupIcon {
    Caches,
    Logs,
    Trash,
    Downloads,
    Xcode,
    Large,
    Packages,
    Simulator,
    Projects,
    Docker,
    Duplicates,
    Orphans,
}

#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CleanupCategory {
    pub id: String,
    pub title: String,
    pub description: String,
    pub accent_color: String,
    pub icon: CleanupIcon,
    #[serde(default)]
    pub group: CleanupGroup,
    /// Suppression définitive (vider la Corbeille).
    pub permanent: bool,
    pub needs_admin: bool,
    pub items: Vec<CleanupItem>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StartupKind {
    LoginItem,
    LaunchAgent,
    LaunchDaemon,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StartupScope {
    User,
    System,
}

#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    pub publisher: Option<String>,
    pub kind: StartupKind,
    pub path: String,
    pub enabled: bool,
    pub scope: StartupScope,
    pub accent_color: String,
}

/// État des autorisations macOS utiles à l'analyse.
#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SystemStatus {
    pub full_disk_access: bool,
}

// ---------------------------------------------------------------------------
// Disque complet (explorateur façon « Stockage »)
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DiskEntryKind {
    Folder,
    /// Paquet macOS (.app, .photoslibrary…) : un dossier que le Finder montre comme un fichier.
    Package,
    File,
    /// Regroupement des petits éléments d'un dossier (pas un vrai chemin, non supprimable).
    Others,
}

/// Un élément de l'arbre du disque, tel que l'affiche l'explorateur.
#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiskEntry {
    pub path: String,
    pub name: String,
    pub kind: DiskEntryKind,
    #[ts(type = "number")]
    pub size_bytes: u64,
    /// Nombre de fichiers contenus (1 pour un fichier).
    #[ts(type = "number")]
    pub items: u64,
    pub modified_at: Option<DateTime<Utc>>,
    /// Peut être déplié (dossier analysé et assez gros pour être détaillé).
    pub has_children: bool,
    /// macOS a refusé la lecture d'au moins une partie de ce dossier.
    pub unreadable: bool,
    /// Raison pour laquelle FreeMyMac refusera de le supprimer (garde-fou).
    pub protection: Option<String>,
}

/// Progression de l'analyse du disque (événement `disk-scan-progress`).
#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiskScanProgress {
    #[ts(type = "number")]
    pub files: u64,
    #[ts(type = "number")]
    pub bytes: u64,
    pub current: Option<String>,
}

/// Catégorie de la vue d'ensemble, comme dans Réglages › Stockage.
#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StorageCategory {
    pub id: String,
    pub label: String,
    pub description: String,
    pub color: String,
    #[ts(type = "number")]
    pub size_bytes: u64,
    /// Dossier à ouvrir dans l'explorateur (absent pour les catégories calculées).
    pub path: Option<String>,
}

/// Résultat d'une analyse du disque (événement `disk-scan-done`).
#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiskSummary {
    pub root: String,
    #[ts(type = "number")]
    pub total_bytes: u64,
    #[ts(type = "number")]
    pub used_bytes: u64,
    /// Ce que l'analyse a pu mesurer fichier par fichier.
    #[ts(type = "number")]
    pub scanned_bytes: u64,
    #[ts(type = "number")]
    pub files: u64,
    /// Dossiers que macOS n'a pas laissé lire.
    #[ts(type = "number")]
    pub unreadable_dirs: u64,
    #[ts(type = "number")]
    pub duration_ms: u64,
    pub finished_at: DateTime<Utc>,
    pub cancelled: bool,
    pub categories: Vec<StorageCategory>,
}

/// Aperçu d'une mise à la Corbeille préparée par le backend, avant confirmation.
#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TrashPreview {
    pub plan_id: String,
    pub actions: Vec<PlannedAction>,
    pub refused: Vec<RefusedPath>,
    #[ts(type = "number")]
    pub total_bytes: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RefusedPath {
    pub path: String,
    pub reason: String,
}
