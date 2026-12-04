//! Analyse du disque entier, en lecture seule : un arbre des tailles façon
//! Réglages › Stockage. Les liens symboliques ne sont jamais suivis, les liens
//! physiques ne comptent qu'une fois, et l'analyse peut être annulée à tout moment.
//!
//! Pour tenir en mémoire sur un disque de plusieurs millions de fichiers, l'arbre
//! ne garde que ce qui compte : les fichiers de moins de 1 Mo sont regroupés par
//! dossier, et les dossiers de moins de 1 Mo ne sont pas détaillés.

use crate::i18n::tr;
use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use crate::model::{DiskEntryKind, DiskScanProgress, StorageCategory};
use crate::scan::par_map;

/// En dessous, un fichier est regroupé avec les autres petits fichiers de son dossier.
pub const SMALL_FILE: u64 = 1_000_000;
/// En dessous, le contenu d'un dossier n'est pas détaillé.
pub const DETAIL_MIN: u64 = 1_000_000;
/// Au-delà de ce nombre de fils parallèles, on continue en séquentiel.
const MAX_THREADS: usize = 48;

/// Dossiers que le Finder présente comme un seul fichier.
const PACKAGE_EXT: &[&str] = &[
    "app", "appex", "bundle", "framework", "plugin", "kext", "photoslibrary", "photolibrary", "musiclibrary",
    "tvlibrary", "imovielibrary", "fcpbundle", "logicx", "band", "xcarchive", "sparsebundle", "pkg", "mpkg",
    "docarchive", "rtfd", "pages", "numbers", "key", "playground", "xcodeproj", "xcworkspace",
];

/// À ne pas parcourir quand on analyse « / » : autres volumes, pseudo-systèmes de fichiers.
/// Le volume de données est déjà visible via les liens de micrologiciel (/Users, /Applications…).
const ROOT_SKIP: &[&str] = &["/System/Volumes", "/Volumes", "/dev", "/net", "/home", "/Network", "/.vol", "/.nofollow", "/.resolve"];

/// Dossiers protégés par macOS (TCC). Sans l'accès complet au disque, les lire ferait
/// surgir une demande d'autorisation par dossier : on ne les ouvre pas, ils restent
/// affichés comme verrouillés.
const TCC_PROTECTED: &[&str] = &[
    "Desktop", "Documents", "Downloads", "Library/Mobile Documents", "Library/CloudStorage", "Library/Containers",
    "Library/Group Containers", "Library/Mail", "Library/Messages", "Library/Safari", "Library/Calendars",
    "Library/Reminders", "Library/HomeKit", "Library/IdentityServices", "Library/Suggestions", "Library/Biome",
    "Library/Accounts", "Library/Cookies", "Library/Sharing", "Library/Autosave Information",
    "Library/Metadata/CoreSpotlight", "Library/Application Support/AddressBook",
    "Library/Application Support/CallHistoryDB", "Library/Application Support/CallHistoryTransactions",
    "Library/Application Support/Knowledge", "Library/Application Support/com.apple.TCC",
    "Library/Application Support/FileProvider", "Library/Application Support/com.apple.sharedfilelist",
    "Pictures/Photos Library.photoslibrary",
];

#[derive(Debug, Clone)]
pub struct Node {
    pub name: String,
    pub kind: DiskEntryKind,
    pub size: u64,
    pub items: u64,
    /// Date de modification (secondes Unix).
    pub modified: Option<i64>,
    /// Une partie au moins n'a pas pu être lue.
    pub unreadable: bool,
    /// Triés du plus gros au plus petit.
    pub children: Vec<Node>,
}

impl Node {
    fn leaf(name: String, kind: DiskEntryKind, size: u64, items: u64, modified: Option<i64>) -> Self {
        Node { name, kind, size, items, modified, unreadable: false, children: Vec::new() }
    }

    /// Descend par noms de composants (`["Users", "demo"]`).
    pub fn find(&self, rel: &[String]) -> Option<&Node> {
        let Some((first, rest)) = rel.split_first() else { return Some(self) };
        let child = self.children.iter().find(|c| c.kind != DiskEntryKind::Others && &c.name == first)?;
        child.find(rest)
    }

    /// Retire un élément de l'arbre et met à jour la taille de tous ses parents.
    /// Renvoie (taille, nombre de fichiers) retirés.
    pub fn remove(&mut self, rel: &[String]) -> Option<(u64, u64)> {
        let (first, rest) = rel.split_first()?;
        let idx = self.children.iter().position(|c| c.kind != DiskEntryKind::Others && &c.name == first)?;
        let (size, items) = if rest.is_empty() {
            let c = self.children.remove(idx);
            (c.size, c.items)
        } else {
            let r = self.children[idx].remove(rest)?;
            self.children.sort_by(|a, b| b.size.cmp(&a.size));
            r
        };
        self.size = self.size.saturating_sub(size);
        self.items = self.items.saturating_sub(items);
        Some((size, items))
    }
}

/// Chemin → composants relatifs à la racine analysée (None s'il est en dehors).
pub fn relative(root: &Path, path: &Path) -> Option<Vec<String>> {
    let rest = path.strip_prefix(root).ok()?;
    Some(rest.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect())
}

fn is_package(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| PACKAGE_EXT.iter().any(|p| p.eq_ignore_ascii_case(e)))
}

pub struct Scanner {
    skip: HashSet<PathBuf>,
    /// Dossiers protégés laissés fermés (pas d'accès complet au disque).
    locked: HashSet<PathBuf>,
    seen: Mutex<HashSet<(u64, u64)>>,
    files: AtomicU64,
    bytes: AtomicU64,
    unreadable: AtomicU64,
    active: AtomicUsize,
    current: Mutex<Option<String>>,
    cancel: AtomicBool,
}

impl Scanner {
    /// `home` et `full_disk_access` servent à ne pas ouvrir les dossiers protégés
    /// quand l'accès complet n'est pas accordé.
    pub fn new(root: &Path, home: &Path, full_disk_access: bool) -> Self {
        let skip = if root == Path::new("/") { ROOT_SKIP.iter().map(PathBuf::from).collect() } else { HashSet::new() };
        let locked = if full_disk_access { HashSet::new() } else { TCC_PROTECTED.iter().map(|r| home.join(r)).collect() };
        Scanner {
            skip,
            locked,
            seen: Mutex::new(HashSet::new()),
            files: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
            unreadable: AtomicU64::new(0),
            active: AtomicUsize::new(0),
            current: Mutex::new(None),
            cancel: AtomicBool::new(false),
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn files(&self) -> u64 {
        self.files.load(Ordering::Relaxed)
    }

    pub fn unreadable_dirs(&self) -> u64 {
        self.unreadable.load(Ordering::Relaxed)
    }

    pub fn progress(&self) -> DiskScanProgress {
        DiskScanProgress {
            files: self.files(),
            bytes: self.bytes.load(Ordering::Relaxed),
            current: self.current.lock().unwrap().clone(),
        }
    }

    pub fn scan(&self, root: &Path) -> Node {
        self.dir(root, root.to_string_lossy().into_owned(), DiskEntryKind::Folder, 0)
    }

    fn dir(&self, path: &Path, name: String, kind: DiskEntryKind, depth: usize) -> Node {
        let modified = fs::symlink_metadata(path).ok().map(|m| m.mtime());
        let mut node = Node { name, kind, size: 0, items: 0, modified, unreadable: false, children: Vec::new() };
        if depth <= 4 {
            *self.current.lock().unwrap() = Some(path.to_string_lossy().into_owned());
        }
        if self.locked.contains(path) {
            self.unreadable.fetch_add(1, Ordering::Relaxed);
            node.unreadable = true;
            return node;
        }
        let rd = match fs::read_dir(path) {
            Ok(rd) => rd,
            Err(_) => {
                self.unreadable.fetch_add(1, Ordering::Relaxed);
                node.unreadable = true;
                return node;
            }
        };

        let mut dirs: Vec<(PathBuf, String, DiskEntryKind)> = Vec::new();
        let (mut small_size, mut small_count, mut small_mtime) = (0u64, 0u64, None::<i64>);
        for e in rd {
            if self.cancelled() {
                break;
            }
            let Ok(e) = e else {
                node.unreadable = true;
                continue;
            };
            let p = e.path();
            if self.skip.contains(&p) {
                continue;
            }
            // `DirEntry::metadata` ne suit pas les liens symboliques.
            let Ok(md) = e.metadata() else { continue };
            let name = e.file_name().to_string_lossy().into_owned();
            if md.is_dir() {
                let kind = if is_package(&name) { DiskEntryKind::Package } else { DiskEntryKind::Folder };
                dirs.push((p, name, kind));
                continue;
            }
            if md.nlink() > 1 && !self.seen.lock().unwrap().insert((md.dev(), md.ino())) {
                continue;
            }
            let size = md.blocks() * 512;
            self.files.fetch_add(1, Ordering::Relaxed);
            self.bytes.fetch_add(size, Ordering::Relaxed);
            if size >= SMALL_FILE {
                node.children.push(Node::leaf(name, DiskEntryKind::File, size, 1, Some(md.mtime())));
            } else {
                small_size += size;
                small_count += 1;
                small_mtime = small_mtime.max(Some(md.mtime()));
            }
        }

        let parallel = depth <= 4 && dirs.len() > 1 && self.active.load(Ordering::Relaxed) < MAX_THREADS;
        let sub: Vec<Node> = if parallel {
            let workers = dirs.len().min(8);
            self.active.fetch_add(workers, Ordering::Relaxed);
            let r = par_map(&dirs, |(p, n, k)| self.dir(p, n.clone(), *k, depth + 1));
            self.active.fetch_sub(workers, Ordering::Relaxed);
            r
        } else {
            dirs.iter().map(|(p, n, k)| self.dir(p, n.clone(), *k, depth + 1)).collect()
        };
        node.children.extend(sub);

        node.size = small_size + node.children.iter().map(|c| c.size).sum::<u64>();
        node.items = small_count + node.children.iter().map(|c| c.items).sum::<u64>();
        node.unreadable |= node.children.iter().any(|c| c.unreadable);
        if node.size < DETAIL_MIN {
            // Petit dossier : pas de détail, sauf les dossiers verrouillés, qu'on
            // garde visibles pour expliquer ce qui manque.
            node.children.retain(|c| c.unreadable);
        } else {
            if small_count > 0 {
                let label = if small_count == 1 { "1 petit fichier".to_string() } else { format!("{small_count} petits fichiers") };
                node.children.push(Node::leaf(label, DiskEntryKind::Others, small_size, small_count, small_mtime));
            }
            node.children.sort_by(|a, b| b.size.cmp(&a.size));
        }
        node
    }
}

/// Vue d'ensemble façon Réglages › Stockage, calculée à partir de l'arbre.
/// Chaque octet mesuré n'est compté que dans une catégorie.
/// `hidden` : volumes cachés du système (Preboot, Recovery, VM, Update), mesurés à part.
pub fn categories(tree: &Node, root: &Path, home: &Path, used: u64, hidden: u64) -> Vec<StorageCategory> {
    let size = |p: &Path| relative(root, p).and_then(|r| tree.find(&r)).map_or(0, |n| n.size);
    let sum = |ps: &[PathBuf]| ps.iter().map(|p| size(p)).sum::<u64>();
    let h = |rel: &str| home.join(rel);

    let documents = size(&h("Documents"));
    let desktop = size(&h("Desktop"));
    let downloads = size(&h("Downloads"));
    let pictures = size(&h("Pictures"));
    let movies = size(&h("Movies"));
    let music = size(&h("Music"));
    let icloud = size(&h("Library/Mobile Documents"));
    let mail = sum(&[h("Library/Mail"), h("Library/Messages")]);
    let applications = sum(&[PathBuf::from("/Applications"), h("Applications")]);

    let dev_library = sum(&[h("Library/Developer"), h("Library/Containers/com.docker.docker")]);
    let dev_dotdirs = sum(&[".npm", ".cargo", ".rustup", ".gradle", ".m2", ".cache", ".docker", ".pyenv", ".nvm", ".bun", ".conda", "anaconda3", "miniconda3", "opt/anaconda3"].map(h));
    let dev_system = sum(&[PathBuf::from("/Library/Developer"), PathBuf::from("/opt/homebrew"), PathBuf::from("/usr/local/Homebrew")]);
    let developer = dev_library + dev_dotdirs + dev_system;

    let library = size(&h("Library")).saturating_sub(icloud + mail + dev_library);
    let home_known = documents + desktop + downloads + pictures + movies + music + size(&h("Library")) + size(&h("Applications")) + dev_dotdirs;
    let other_home = size(home).saturating_sub(home_known);
    let macos = (sum(&[PathBuf::from("/System"), PathBuf::from("/bin"), PathBuf::from("/sbin"), PathBuf::from("/usr")]))
        .saturating_sub(size(Path::new("/usr/local")));
    let other_users = size(Path::new("/Users")).saturating_sub(size(home));

    let counted = applications + documents + desktop + downloads + pictures + movies + music + icloud + mail + developer
        + library + other_home + macos + other_users;
    let system = tree.size.saturating_sub(counted);
    let hidden = hidden.min(used.saturating_sub(tree.size));
    let unmeasured = used.saturating_sub(tree.size + hidden);

    let p = |path: PathBuf| Some(path.to_string_lossy().into_owned());
    let cat = |id: &str, label: &'static str, description: &'static str, color: &str, size_bytes: u64, path: Option<String>| StorageCategory {
        id: id.into(),
        label: tr(label).into(),
        description: tr(description).into(),
        color: color.into(),
        size_bytes,
        path,
    };
    let mut out = vec![
        cat("applications", "Applications", "Apps installées dans Applications", "#FF5F57", applications, p("/Applications".into())),
        cat("documents", "Documents", "Votre dossier Documents", "#FF9F43", documents, p(h("Documents"))),
        cat("downloads", "Téléchargements", "Votre dossier Téléchargements", "#FECA57", downloads, p(h("Downloads"))),
        cat("desktop", "Bureau", "Fichiers posés sur le Bureau", "#F8E16C", desktop, p(h("Desktop"))),
        cat("photos", "Photos et images", "Dossier Images et photothèque", "#FFD32A", pictures, p(h("Pictures"))),
        cat("movies", "Vidéos", "Dossier Vidéos", "#C56CF0", movies, p(h("Movies"))),
        cat("music", "Musique", "Dossier Musique", "#FF6B81", music, p(h("Music"))),
        cat("icloud", "iCloud Drive", "Copies locales de vos fichiers iCloud (protégé)", "#48DBFB", icloud, p(h("Library/Mobile Documents"))),
        cat("mail", "Mail et Messages", "Messages et pièces jointes (protégé)", "#54A0FF", mail, p(h("Library/Mail"))),
        cat("developer", "Développement", "Xcode, simulateurs, Docker, Homebrew, caches npm/cargo…", "#2ED573", developer, p(h("Library/Developer"))),
        cat("library", "Données des apps", "Bibliothèque : réglages, caches et données des apps", "#A4B0BE", library, p(h("Library"))),
        cat("other_home", "Autres fichiers personnels", "Le reste de votre dossier personnel", "#747D8C", other_home, p(home.to_path_buf())),
        cat("other_users", "Autres utilisateurs et partagé", "Autres comptes et dossier Partagé", "#9AA5B1", other_users, p("/Users".into())),
        cat("macos", "macOS", "Le système lui-même (protégé)", "#DFE4EA", macos, p("/System".into())),
        cat("system", "Données système", "Mémoire virtuelle, journaux, caches système, Bibliothèque partagée…", "#57606F", system, p("/private".into())),
        cat(
            "hidden_volumes",
            "Volumes système cachés",
            "Démarrage, récupération, mémoire virtuelle et mises à jour de macOS (protégé)",
            "#B8C2CC",
            hidden,
            None,
        ),
        cat(
            "unmeasured",
            "Réservé par macOS",
            "Index Spotlight, historique des versions, instantanés et espace purgeable : fermés à toutes les apps",
            "#5B6577",
            unmeasured,
            None,
        ),
    ];
    out.retain(|c| c.size_bytes > 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(p: &Path, bytes: usize) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, vec![1u8; bytes]).unwrap();
    }

    #[test]
    fn builds_sorted_tree_and_groups_small_files() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(&r.join("big/video.mov"), 3_000_000);
        write(&r.join("big/a.txt"), 10);
        write(&r.join("big/b.txt"), 10);
        write(&r.join("medium/file.bin"), 1_500_000);
        write(&r.join("tiny/x.txt"), 10);
        fs::create_dir_all(r.join("Thing.app/Contents")).unwrap();
        std::os::unix::fs::symlink(r.join("big"), r.join("link-to-big")).unwrap();

        let s = Scanner::new(r, r, true);
        let tree = s.scan(r);
        let names: Vec<&str> = tree.children.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names[0], "big", "le plus gros d'abord : {names:?}");
        assert_eq!(names[1], "medium");

        let big = tree.find(&["big".into()]).unwrap();
        assert_eq!(big.children[0].kind, DiskEntryKind::File);
        assert_eq!(big.children[1].kind, DiskEntryKind::Others);
        assert_eq!(big.children[1].name, "2 petits fichiers");
        assert_eq!(big.items, 3);

        // Petit dossier : mesuré mais pas détaillé.
        let tiny = tree.find(&["tiny".into()]).unwrap();
        assert!(tiny.children.is_empty() && tiny.size > 0);
        // Paquet reconnu.
        assert_eq!(tree.find(&["Thing.app".into()]).unwrap().kind, DiskEntryKind::Package);
        // Lien symbolique non suivi : il ne pèse presque rien et n'est pas un dossier.
        let link = tree.find(&["link-to-big".into()]);
        assert!(link.is_none_or(|l| l.size < SMALL_FILE));
        // La racine fait la somme de tout.
        assert_eq!(tree.size, tree.children.iter().map(|c| c.size).sum::<u64>());
        assert_eq!(s.files(), 6);
    }

    #[test]
    fn hard_links_count_once() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(&r.join("a/data.bin"), 2_000_000);
        fs::create_dir_all(r.join("b")).unwrap();
        fs::hard_link(r.join("a/data.bin"), r.join("b/data.bin")).unwrap();
        let tree = Scanner::new(r, r, true).scan(r);
        let total: u64 = tree.children.iter().map(|c| c.size).sum();
        assert!(total < 3_000_000, "le lien physique a été compté deux fois ({total})");
    }

    #[test]
    fn remove_updates_all_ancestors() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(&r.join("x/y/big.bin"), 2_000_000);
        write(&r.join("x/keep.bin"), 1_200_000);
        let mut tree = Scanner::new(r, r, true).scan(r);
        let before = tree.size;
        let rel = relative(r, &r.join("x/y/big.bin")).unwrap();
        let (removed, items) = tree.remove(&rel).unwrap();
        assert_eq!(items, 1);
        assert_eq!(tree.size, before - removed);
        assert_eq!(tree.find(&["x".into()]).unwrap().size, tree.size);
        assert!(tree.find(&rel).is_none());
        // On ne retire pas un regroupement de petits fichiers par son nom.
        assert!(tree.remove(&["nope".into()]).is_none());
    }

    #[test]
    fn cancel_stops_early() {
        let t = tempfile::tempdir().unwrap();
        write(&t.path().join("a/f.bin"), 10);
        let s = Scanner::new(t.path(), t.path(), true);
        s.cancel();
        let tree = s.scan(t.path());
        assert_eq!(tree.items, 0);
    }

    #[test]
    fn protected_folders_stay_closed_without_full_disk_access() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path();
        write(&home.join("Documents/secret.pdf"), 2_000_000);
        write(&home.join("Library/Containers/com.x/data"), 2_000_000);
        write(&home.join("Music/song.mp3"), 2_000_000);
        let s = Scanner::new(home, home, false);
        let tree = s.scan(home);
        let docs = tree.find(&["Documents".into()]).unwrap();
        assert!(docs.unreadable && docs.size == 0, "Documents ne doit pas être ouvert");
        assert!(tree.find(&["Library".into(), "Containers".into()]).unwrap().unreadable);
        assert!(tree.find(&["Music".into()]).unwrap().size >= 2_000_000);
        assert_eq!(s.unreadable_dirs(), 2);
        // Avec l'accès, tout est lu.
        let full = Scanner::new(home, home, true).scan(home);
        assert!(full.find(&["Documents".into()]).unwrap().size >= 2_000_000);
    }

    #[test]
    fn categories_do_not_double_count() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        let home = r.join("Users/me");
        write(&home.join("Documents/report.pdf"), 2_000_000);
        write(&home.join("Library/Developer/Xcode/DerivedData/x.o"), 3_000_000);
        write(&home.join("Library/Caches/app/cache.db"), 1_500_000);
        write(&home.join("Library/Mobile Documents/file"), 1_100_000);
        write(&home.join("stuff/big.iso"), 1_200_000);
        write(&r.join("System/kernel"), 1_300_000);
        let tree = Scanner::new(r, r, true).scan(r);
        let cats = categories(&tree, r, &home, tree.size + 5_000_000, 0);
        let get = |id: &str| cats.iter().find(|c| c.id == id).map_or(0, |c| c.size_bytes);
        let sum_measured: u64 = cats.iter().filter(|c| c.id != "unmeasured").map(|c| c.size_bytes).sum();
        assert_eq!(sum_measured, tree.size, "chaque octet dans une seule catégorie");
        assert!(get("developer") >= 3_000_000);
        assert!(get("library") >= 1_500_000 && get("library") < 3_000_000, "Xcode et iCloud retirés de la Bibliothèque");
        assert!(get("icloud") > 0 && get("documents") > 0 && get("other_home") > 0);
        assert_eq!(get("unmeasured"), 5_000_000);
    }
}
