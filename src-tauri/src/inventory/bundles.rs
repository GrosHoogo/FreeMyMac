//! Découverte des paquets .app et lecture de leur Info.plist.

use std::fs;
use std::path::{Path, PathBuf};

use crate::model::AppCategory;

#[derive(Debug, Clone, Default)]
pub struct Bundle {
    pub path: PathBuf,
    /// Nom affiché par le Finder (nom du fichier sans « .app »).
    pub name: String,
    pub bundle_id: Option<String>,
    pub version: Option<String>,
    pub icon_file: Option<String>,
    pub category_type: Option<String>,
    pub copyright: Option<String>,
    pub executable: Option<String>,
}

fn is_app(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))
}

/// Cherche les .app sous `root`, sans entrer dans les paquets eux-mêmes
/// ni suivre les liens symboliques. `max_depth` = 1 : seulement le premier niveau.
pub fn find_bundles(root: &Path, max_depth: usize) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 1usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if !ft.is_dir() {
                continue;
            }
            if is_app(&p) {
                out.push(p);
            } else if depth < max_depth && !e.file_name().to_string_lossy().starts_with('.') {
                stack.push((p, depth + 1));
            }
        }
    }
    out.sort();
    out
}

fn string(d: &plist::Dictionary, k: &str) -> Option<String> {
    d.get(k).and_then(|v| v.as_string()).map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

pub fn read_bundle(path: &Path) -> Option<Bundle> {
    let name = path.file_stem()?.to_string_lossy().into_owned();
    let plist_path = path.join("Contents/Info.plist");
    // Certains Info.plist (raccourcis Steam…) sont refusés par la bibliothèque mais
    // acceptés par macOS : on repasse alors par `plutil`, qui écrit sur la sortie standard.
    let info = plist::Value::from_file(&plist_path).ok().or_else(|| {
        let p = plist_path.to_string_lossy();
        let json = crate::scan::run("/usr/bin/plutil", &["-convert", "json", "-o", "-", &p])?;
        plist::Value::from_reader(std::io::Cursor::new(json_to_xml_plist(&json)?)).ok()
    });
    let d = info.as_ref().and_then(|v| v.as_dictionary());
    let get = |k: &str| d.and_then(|d| string(d, k));
    Some(Bundle {
        path: path.to_path_buf(),
        name,
        bundle_id: get("CFBundleIdentifier"),
        version: get("CFBundleShortVersionString").or_else(|| get("CFBundleVersion")),
        icon_file: get("CFBundleIconFile"),
        category_type: get("LSApplicationCategoryType"),
        copyright: get("NSHumanReadableCopyright"),
        executable: get("CFBundleExecutable"),
    })
}

/// Convertit la sortie JSON de `plutil` en plist XML minimal (chaînes uniquement,
/// suffisant pour les clés lues ici).
fn json_to_xml_plist(json: &str) -> Option<Vec<u8>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let mut dict = plist::Dictionary::new();
    for (k, val) in v.as_object()? {
        if let Some(s) = val.as_str() {
            dict.insert(k.clone(), plist::Value::String(s.to_string()));
        }
    }
    let mut out = Vec::new();
    plist::Value::Dictionary(dict).to_writer_xml(&mut out).ok()?;
    Some(out)
}

/// Raccourci créé par Steam (`open steam://run/<appid>`) : renvoie l'appid.
pub fn steam_shortcut_appid(b: &Bundle) -> Option<String> {
    if b.bundle_id.is_some() || b.executable.as_deref() != Some("run.sh") {
        return None;
    }
    let script = fs::read_to_string(b.path.join("Contents/MacOS/run.sh")).ok()?;
    let rest = script.split("steam://run/").nth(1)?;
    let id: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (!id.is_empty()).then_some(id)
}

pub fn category(category_type: Option<&str>) -> AppCategory {
    let Some(t) = category_type else { return AppCategory::Other };
    let t = t.trim_start_matches("public.app-category.");
    match t {
        "developer-tools" => AppCategory::Developer,
        x if x == "games" || x.ends_with("-games") => AppCategory::Games,
        "productivity" | "business" | "finance" | "education" | "reference" | "medical" => {
            AppCategory::Productivity
        }
        "graphics-design" | "photography" | "video" => AppCategory::Creative,
        "social-networking" => AppCategory::Communication,
        "entertainment" | "music" | "news" | "sports" | "lifestyle" => AppCategory::Entertainment,
        "utilities" => AppCategory::Utilities,
        _ => AppCategory::Other,
    }
}

/// « © 2024 Spotify AB. All rights reserved. » → « Spotify AB ».
pub fn publisher_from_copyright(c: &str) -> Option<String> {
    let mut s = c.replace(['©', '®'], " ");
    for w in ["Copyright", "copyright", "(c)", "(C)", "All rights reserved", "All Rights Reserved", "Tous droits réservés"] {
        s = s.replace(w, " ");
    }
    let s: String = s
        .split(|c: char| c == '\n')
        .next()
        .unwrap_or("")
        .trim_start_matches(|c: char| c.is_ascii_digit() || c == '-' || c == '–' || c == ',' || c.is_whitespace())
        .to_string();
    let s = s.trim().trim_end_matches(['.', ',', ' ']).trim();
    let s = s.trim_start_matches(|c: char| c.is_ascii_digit() || c == '-' || c.is_whitespace()).trim();
    let s = s.strip_prefix("present").or_else(|| s.strip_prefix("Present")).unwrap_or(s).trim();
    // « com.soarinfotech » n'est pas un nom d'éditeur.
    let looks_like_id = !s.contains(' ') && s.contains('.');
    (s.len() >= 2 && s.len() <= 60 && !looks_like_id).then(|| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copyright_parsing() {
        assert_eq!(publisher_from_copyright("© 2024 Spotify AB. All rights reserved.").as_deref(), Some("Spotify AB"));
        assert_eq!(publisher_from_copyright("Copyright © 2015-2025 Docker Inc.").as_deref(), Some("Docker Inc"));
        assert_eq!(publisher_from_copyright("©").as_deref(), None);
        assert_eq!(publisher_from_copyright("© 2014-present AdBlock, Inc.").as_deref(), Some("AdBlock, Inc"));
        assert_eq!(publisher_from_copyright("com.soarinfotech").as_deref(), None);
    }

    #[test]
    fn categories() {
        assert_eq!(category(Some("public.app-category.developer-tools")), AppCategory::Developer);
        assert_eq!(category(Some("public.app-category.puzzle-games")), AppCategory::Games);
        assert_eq!(category(Some("public.app-category.music")), AppCategory::Entertainment);
        assert_eq!(category(None), AppCategory::Other);
    }

    #[test]
    fn finds_nested_bundles_without_entering_them() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        fs::create_dir_all(r.join("A.app/Contents/Frameworks/Inner.app")).unwrap();
        fs::create_dir_all(r.join("Vendor/B.app")).unwrap();
        fs::create_dir_all(r.join("Vendor/Deep/C.app")).unwrap();
        let found: Vec<String> = find_bundles(r, 2)
            .iter()
            .map(|p| p.strip_prefix(r).unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(found, vec!["A.app", "Vendor/B.app"]);
    }

    #[test]
    fn reads_info_plist_and_steam_shortcut() {
        let t = tempfile::tempdir().unwrap();
        let app = t.path().join("My Game.app");
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::write(
            app.join("Contents/Info.plist"),
            r#"<?xml version="1.0"?><plist version="1.0"><dict>
            <key>CFBundleExecutable</key><string>run.sh</string>
            <key>CFBundleIconFile</key><string>shortcut.icns</string></dict></plist>"#,
        )
        .unwrap();
        fs::write(app.join("Contents/MacOS/run.sh"), "#!/bin/bash\nopen steam://run/977950\n").unwrap();
        let b = read_bundle(&app).unwrap();
        assert_eq!(b.name, "My Game");
        assert_eq!(steam_shortcut_appid(&b).as_deref(), Some("977950"));
    }
}
