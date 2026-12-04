//! Analyse réelle du disque en ligne de commande (lecture seule).
//! `cargo run --release --example disk -- [/chemin]` ; sans accès complet au disque,
//! les dossiers protégés ne sont pas ouverts (aucune demande d'autorisation).

use std::path::PathBuf;
use std::time::Instant;

use freemymac_lib::scan::disktree::{Scanner, categories};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "/".into()));
    let home = PathBuf::from(std::env::var("HOME").unwrap());
    let fda = freemymac_lib::platform::macos::has_full_disk_access(&home);
    let t = Instant::now();
    let s = Scanner::new(&root, &home, fda);
    let tree = s.scan(&root);
    eprintln!(
        "accès complet : {fda} · {:.1} s · {} fichiers · {:.1} Go mesurés · {} dossiers illisibles",
        t.elapsed().as_secs_f32(),
        s.files(),
        tree.size as f64 / 1e9,
        s.unreadable_dirs()
    );
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    let c = std::ffi::CString::new("/System/Volumes/Data").unwrap();
    unsafe { libc::statvfs(c.as_ptr(), &mut st) };
    let used = (st.f_blocks - st.f_bfree) as u64 * st.f_frsize as u64;
    use freemymac_lib::platform::Platform;
    let hidden = freemymac_lib::platform::macos::MacPlatform { home: home.clone(), data_dir: std::env::temp_dir() }.hidden_system_volumes();
    for c in categories(&tree, &root, &home, used, hidden) {
        eprintln!("  {:<32} {:>8.2} Go", c.label, c.size_bytes as f64 / 1e9);
    }
    eprintln!("Plus gros à la racine :");
    for c in tree.children.iter().take(8) {
        eprintln!("  {:<32} {:>8.2} Go{}", c.name, c.size as f64 / 1e9, if c.unreadable { " (partiel)" } else { "" });
    }
}
