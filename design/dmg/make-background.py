"""Fond de la fenêtre du .dmg (1x et 2x), dans les tons de l'icône de FreeMyMac.

Usage : python3 design/dmg/make-background.py
Produit design/dmg/background.png, background@2x.png et background.tiff (les deux
résolutions réunies, pour un fond net sur écran Retina).
"""

import subprocess
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).parent
# Taille de la zone de contenu de la fenêtre, en points. À garder en phase avec scripts/dmg.sh.
W, H = 560, 340
APP_X, APPS_X, ICON_Y = 150, 410, 160
FONT = "/System/Library/Fonts/SFNS.ttf"


def font(size: int, style: bytes) -> ImageFont.FreeTypeFont:
    f = ImageFont.truetype(FONT, size)
    f.set_variation_by_name(style)
    return f


def draw(scale: int) -> Image.Image:
    w, h = W * scale, H * scale
    # Fond clair : le Finder écrit le nom des icônes en noir sur une image de fond,
    # même en mode sombre. Dégradé blanc → gris bleuté très léger.
    img = Image.new("RGB", (w, h))
    top, bottom = (250, 251, 254), (234, 239, 247)
    px = ImageDraw.Draw(img)
    for y in range(h):
        t = y / (h - 1)
        px.line([(0, y), (w, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(top, bottom)))

    # Halos bleus derrière les deux icônes.
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    g = ImageDraw.Draw(glow)
    for cx, color in ((APP_X, (70, 120, 255, 46)), (APPS_X, (90, 170, 255, 34))):
        r = 80 * scale
        g.ellipse([cx * scale - r, ICON_Y * scale - r, cx * scale + r, ICON_Y * scale + r], fill=color)
    glow = glow.filter(ImageFilter.GaussianBlur(48 * scale))
    img = Image.alpha_composite(img.convert("RGBA"), glow)

    # Flèche et texte sur un calque à part, pour que leur transparence soit respectée.
    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    # Flèche discrète entre l'app et le dossier Applications.
    y = ICON_Y * scale
    x0, x1 = (APP_X + 78) * scale, (APPS_X - 78) * scale
    line = (40, 52, 80, 80)
    d.line([(x0, y), (x1 - 2 * scale, y)], fill=line, width=round(1.5 * scale))
    a = 6 * scale
    d.line([(x1 - a, y - a), (x1, y), (x1 - a, y + a)], fill=line, width=round(1.5 * scale), joint="curve")

    # Consigne en bas.
    text = "Drag FreeMyMac to Applications to install"
    f = font(12 * scale, b"Regular")
    tw = d.textlength(text, font=f)
    d.text(((w - tw) / 2, (H - 44) * scale), text, font=f, fill=(40, 52, 80, 120))
    return Image.alpha_composite(img, layer).convert("RGB")


one, two = draw(1), draw(2)
one.save(HERE / "background.png")
two.save(HERE / "background@2x.png")
subprocess.run(
    ["/usr/bin/tiffutil", "-cathidpicheck", str(HERE / "background.png"), str(HERE / "background@2x.png"),
     "-out", str(HERE / "background.tiff")],
    check=True,
    capture_output=True,
)
print("ok")
