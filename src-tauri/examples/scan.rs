//! Analyse réelle en ligne de commande (lecture seule), pour vérifier l'inventaire.
//! Usage : cargo run --example scan -- <dossier-cache-icônes>
use freemymac_lib::platform::{macos::MacPlatform, Platform};

fn main() {
    let home = std::env::var("HOME").map(std::path::PathBuf::from).unwrap();
    let data = std::env::args().nth(1).map(std::path::PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("freemymac-scan"));
    let p = MacPlatform { home, data_dir: data };
    let t = std::time::Instant::now();
    let apps = p.list_apps(&|_| {}).unwrap();
    eprintln!("{} apps en {:.1} s · accès complet au disque : {}", apps.len(), t.elapsed().as_secs_f32(), p.system_status().full_disk_access);
    println!("{}", serde_json::to_string(&apps).unwrap());
    let t = std::time::Instant::now();
    let c = p.scan_cleanup(Some(&apps));
    eprintln!("nettoyage en {:.1} s", t.elapsed().as_secs_f32());
    for cat in &c { eprintln!("  {} : {} éléments, {:.2} Go", cat.title, cat.items.len(), cat.items.iter().map(|i| i.size_bytes).sum::<u64>() as f64 / 1e9);
        if std::env::var("SCAN_ITEMS").is_ok() {
            for i in cat.items.iter().take(12) {
                eprintln!("      {} {:>8.1} Mo  {}  {}", if i.preselected { "☑" } else { "☐" }, i.size_bytes as f64 / 1e6, i.label, i.keep.as_deref().map(|k| format!("(gardé : {k})")).or(i.detail.clone()).unwrap_or_default());
            }
        }
    }
    let s = p.list_startup(&apps);
    eprintln!("démarrage : {} éléments", s.len());
}
