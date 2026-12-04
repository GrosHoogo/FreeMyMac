//! Icônes d'apps : conversion .icns → PNG (outil système `sips`) et couleur dominante.
//! Seule écriture de l'inventaire : le cache d'icônes dans le dossier de FreeMyMac.

use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Component, Path, PathBuf};

/// Le fichier d'icône déclaré par l'app, s'il reste DANS son dossier Resources.
/// `CFBundleIconFile` vient d'un fichier que n'importe quel programme peut écrire :
/// on n'accepte qu'un nom simple, et on vérifie la cible réelle (liens résolus).
/// Sinon, une fausse app pourrait faire lire (avec l'accès complet au disque de
/// FreeMyMac) une image protégée et en récupérer la copie dans le cache.
fn icns_path(bundle: &Path, icon_file: Option<&str>) -> Option<PathBuf> {
    let name = Path::new(icon_file?);
    let mut parts = name.components();
    if !matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None)) {
        return None; // chemin absolu, « .. » ou sous-dossier
    }
    let res = bundle.join("Contents/Resources");
    let p = res.join(name);
    let p = if p.extension().is_none() { p.with_extension("icns") } else { p };
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("icns") || e.eq_ignore_ascii_case("png")) {
        return None;
    }
    let real = p.canonicalize().ok()?;
    let root = res.canonicalize().ok()?;
    (real.starts_with(&root) && real.is_file()).then_some(real)
}

/// Icône des apps récentes rangée dans Assets.car (`CFBundleIconName`) : on demande
/// à macOS de la dessiner (`NSWorkspace iconForFile`) via JXA, écriture dans le cache.
const JXA_ICON: &str = r#"ObjC.import('AppKit');
function run(argv) {
  const img = $.NSWorkspace.sharedWorkspace.iconForFile(argv[0]);
  img.size = $.NSMakeSize(256, 256);
  const rep = $.NSBitmapImageRep.imageRepWithData(img.TIFFRepresentation);
  const png = rep.representationUsingTypeProperties($.NSBitmapImageFileTypePNG, $({}));
  return png.writeToFileAtomically(argv[1], true) ? 'ok' : 'ko';
}"#;

fn sips(src: &Path, args: &[&str], out: &Path) -> bool {
    std::process::Command::new("/usr/bin/sips")
        .args(args)
        .arg(src)
        .arg("--out")
        .arg(out)
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Renvoie (PNG en cache, couleur dominante) pour une app, en réutilisant le cache.
pub fn icon_for(bundle: &Path, icon_file: Option<&str>, cache: &Path) -> (Option<PathBuf>, Option<String>) {
    let icns = icns_path(bundle, icon_file);
    // Clé : fichier source + date de modification (l'icône change à la mise à jour).
    let stamp_src = icns.clone().unwrap_or_else(|| bundle.join("Contents/Info.plist"));
    let stamp = fs::metadata(&stamp_src).and_then(|m| m.modified()).ok();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    stamp_src.hash(&mut h);
    stamp.hash(&mut h);
    let key = format!("{:016x}", h.finish());
    let png = cache.join(format!("{key}.png"));
    let color_file = cache.join(format!("{key}.color"));

    if !png.exists() {
        if fs::create_dir_all(cache).is_err() {
            return (None, None);
        }
        let ok = match &icns {
            Some(icns) => sips(icns, &["-s", "format", "png", "-Z", "256"], &png),
            None => {
                let done = std::process::Command::new("/usr/bin/osascript")
                    .args(["-l", "JavaScript", "-e", JXA_ICON])
                    .arg(bundle)
                    .arg(&png)
                    .output()
                    .is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "ok");
                // La représentation choisie peut être en 1024 px : on ramène à 256.
                done && sips(&png, &["-Z", "256"], &png)
            }
        };
        if !ok {
            let _ = fs::remove_file(&png);
            return (None, None);
        }
    }
    let color = fs::read_to_string(&color_file).ok().or_else(|| {
        let bmp = cache.join(format!("{key}.tmp.bmp"));
        let ok = sips(&png, &["-s", "format", "bmp", "-z", "24", "24"], &bmp);
        let c = ok.then(|| fs::read(&bmp).ok()).flatten().and_then(|b| dominant_color(&b));
        let _ = fs::remove_file(&bmp);
        if let Some(c) = &c {
            let _ = fs::write(&color_file, c);
        }
        c
    });
    (png.exists().then_some(png), color)
}

/// Couleur dominante d'une image BMP 24/32 bits : moyenne pondérée par la saturation,
/// en ignorant les pixels transparents, presque noirs ou presque blancs.
pub fn dominant_color(bmp: &[u8]) -> Option<String> {
    let u32le = |o: usize| bmp.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let i32le = |o: usize| u32le(o).map(|v| v as i32);
    if bmp.get(0..2)? != b"BM" {
        return None;
    }
    let offset = u32le(10)? as usize;
    let w = i32le(18)?.unsigned_abs() as usize;
    let h_raw = i32le(22)?;
    let h = h_raw.unsigned_abs() as usize;
    let bpp = u16::from_le_bytes([*bmp.get(28)?, *bmp.get(29)?]) as usize;
    if bpp != 24 && bpp != 32 {
        return None;
    }
    let bytes = bpp / 8;
    let stride = (w * bytes).div_ceil(4) * 4;
    let (mut r, mut g, mut b, mut wsum) = (0f64, 0f64, 0f64, 0f64);
    let (mut fr, mut fg, mut fb, mut fn_) = (0f64, 0f64, 0f64, 0f64);
    for y in 0..h {
        for x in 0..w {
            let o = offset + y * stride + x * bytes;
            let Some(px) = bmp.get(o..o + bytes) else { continue };
            if bytes == 4 && px[3] < 128 {
                continue;
            }
            let (pb, pg, pr) = (px[0] as f64, px[1] as f64, px[2] as f64);
            let max = pr.max(pg).max(pb);
            let min = pr.min(pg).min(pb);
            let lum = (max + min) / 2.0;
            if !(25.0..=235.0).contains(&lum) {
                continue;
            }
            fr += pr;
            fg += pg;
            fb += pb;
            fn_ += 1.0;
            let sat = if max == 0.0 { 0.0 } else { (max - min) / max };
            if sat > 0.25 {
                r += pr * sat;
                g += pg * sat;
                b += pb * sat;
                wsum += sat;
            }
        }
    }
    let (r, g, b) = if wsum > 0.0 {
        (r / wsum, g / wsum, b / wsum)
    } else if fn_ > 0.0 {
        (fr / fn_, fg / fn_, fb / fn_)
    } else {
        return None;
    };
    Some(format!("#{:02X}{:02X}{:02X}", r as u8, g as u8, b as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_file_cannot_escape_the_bundle() {
        let t = tempfile::tempdir().unwrap();
        let app = t.path().join("X.app");
        let res = app.join("Contents/Resources");
        fs::create_dir_all(res.join("sub")).unwrap();
        fs::write(res.join("AppIcon.icns"), b"x").unwrap();
        fs::write(res.join("sub/AppIcon.icns"), b"x").unwrap();
        fs::write(res.join("notes.txt"), b"x").unwrap();
        fs::write(t.path().join("secret.icns"), b"x").unwrap();
        std::os::unix::fs::symlink(t.path().join("secret.icns"), res.join("link.icns")).unwrap();
        assert!(icns_path(&app, Some("AppIcon")).is_some());
        assert!(icns_path(&app, Some("AppIcon.icns")).is_some());
        let abs = t.path().join("secret.icns");
        for bad in ["../../../secret.icns", abs.to_str().unwrap(), "sub/AppIcon.icns", "link.icns", "notes.txt", ".."] {
            assert!(icns_path(&app, Some(bad)).is_none(), "aurait dû refuser {bad}");
        }
    }

    /// BMP 24 bits de 2×2 pixels.
    fn bmp(pixels: [[u8; 3]; 4]) -> Vec<u8> {
        let mut v = b"BM".to_vec();
        v.extend([0u8; 8]);
        v.extend(54u32.to_le_bytes()); // offset
        v.extend(40u32.to_le_bytes());
        v.extend(2i32.to_le_bytes());
        v.extend(2i32.to_le_bytes());
        v.extend(1u16.to_le_bytes());
        v.extend(24u16.to_le_bytes());
        v.extend([0u8; 24]);
        for row in 0..2 {
            for col in 0..2 {
                let [r, g, b] = pixels[row * 2 + col];
                v.extend([b, g, r]);
            }
            v.extend([0u8; 2]); // alignement sur 4 octets
        }
        v
    }

    #[test]
    fn saturated_color_wins_over_white_and_black() {
        let c = dominant_color(&bmp([[255, 255, 255], [0, 0, 0], [30, 200, 80], [30, 200, 80]])).unwrap();
        assert_eq!(c, "#1EC850");
    }

    #[test]
    fn rejects_non_bmp() {
        assert!(dominant_color(b"PNG...").is_none());
    }
}
