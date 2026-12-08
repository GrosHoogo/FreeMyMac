"""Fond de la fenêtre du .dmg (1x et 2x).

Usage : python3 design/dmg/make-background.py
Part de design/dmg/wallpaper.jpg (s'il existe, sinon un dégradé clair) et produit
background.png, background@2x.png et background.tiff (les deux résolutions réunies,
pour un fond net sur écran Retina).

Le Finder écrit le nom des icônes en noir sur une image de fond, même en mode
sombre : sur un fond foncé, une carte claire est posée derrière chaque icône ;
sur un fond clair, la flèche et la consigne passent en bleu.
"""

import subprocess
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageOps

HERE = Path(__file__).parent
WALLPAPER = HERE / "wallpaper.jpg"
# Taille de la zone de contenu de la fenêtre, en points. À garder en phase avec scripts/dmg.sh.
W, H = 560, 340
APP_X, APPS_X, ICON_Y = 150, 410, 160
FONT = "/System/Library/Fonts/SFNS.ttf"
TEXT = "Drag FreeMyMac to Applications to install"


def font(size: int, style: bytes) -> ImageFont.FreeTypeFont:
    f = ImageFont.truetype(FONT, size)
    f.set_variation_by_name(style)
    return f


def gradient(w: int, h: int) -> Image.Image:
    img = Image.new("RGB", (w, h))
    top, bottom = (250, 251, 254), (234, 239, 247)
    px = ImageDraw.Draw(img)
    for y in range(h):
        t = y / (h - 1)
        px.line([(0, y), (w, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(top, bottom)))
    return img


def card_box(cx: int, scale: int) -> list[float]:
    return [(cx - 74) * scale, (ICON_Y - 64) * scale, (cx + 74) * scale, (ICON_Y + 86) * scale]


def draw(scale: int) -> Image.Image:
    w, h = W * scale, H * scale
    if WALLPAPER.exists():
        base = ImageOps.fit(Image.open(WALLPAPER).convert("RGB"), (w, h), Image.LANCZOS)
    else:
        base = gradient(w, h)
    # Fond foncé ou clair : luminosité moyenne de l'image.
    dark = base.convert("L").resize((1, 1), Image.BOX).getpixel((0, 0)) < 128
    img = base.convert("RGBA")

    if dark:
        # Cartes en verre dépoli derrière les icônes : le fond flouté et éclairci.
        frost = base.filter(ImageFilter.GaussianBlur(18 * scale)).convert("RGBA")
        frost = Image.alpha_composite(frost, Image.new("RGBA", (w, h), (255, 255, 255, 205)))
        mask = Image.new("L", (w, h), 0)
        md = ImageDraw.Draw(mask)
        shadow = Image.new("RGBA", (w, h), (0, 8, 40, 0))
        sd = ImageDraw.Draw(shadow)
        r = 24 * scale
        for cx in (APP_X, APPS_X):
            box = card_box(cx, scale)
            md.rounded_rectangle(box, radius=r, fill=255)
            sd.rounded_rectangle([box[0], box[1] + 6 * scale, box[2], box[3] + 6 * scale], radius=r, fill=(0, 8, 40, 110))
        img = Image.alpha_composite(img, shadow.filter(ImageFilter.GaussianBlur(12 * scale)))
        img.paste(frost, (0, 0), mask)
        edge = ImageDraw.Draw(img)
        for cx in (APP_X, APPS_X):
            edge.rounded_rectangle(card_box(cx, scale), radius=r, outline=(255, 255, 255, 255), width=scale)
    elif not WALLPAPER.exists():
        # Halos bleus derrière les deux icônes (calque déjà bleu : pas de gris au flou).
        glow = Image.new("RGBA", (w, h), (70, 130, 255, 0))
        g = ImageDraw.Draw(glow)
        for cx, color in ((APP_X, (70, 120, 255, 46)), (APPS_X, (90, 170, 255, 34))):
            rr = 80 * scale
            g.ellipse([cx * scale - rr, ICON_Y * scale - rr, cx * scale + rr, ICON_Y * scale + rr], fill=color)
        img = Image.alpha_composite(img, glow.filter(ImageFilter.GaussianBlur(48 * scale)))

    # Flèche et consigne sur un calque à part, pour que leur transparence soit respectée.
    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    accent = (255, 255, 255, 230) if dark else (47, 99, 255, 150)
    y = ICON_Y * scale
    x0, x1 = (APP_X + 84) * scale, (APPS_X - 84) * scale
    d.line([(x0, y), (x1 - 2 * scale, y)], fill=accent, width=round(1.5 * scale))
    a = 6 * scale
    d.line([(x1 - a, y - a), (x1, y), (x1 - a, y + a)], fill=accent, width=round(1.5 * scale), joint="curve")

    f = font(12 * scale, b"Medium")
    tw = d.textlength(TEXT, font=f)
    ascent, descent = f.getmetrics()
    pad_x, pad_y = 16 * scale, 8 * scale
    cy = (H - 38) * scale
    th = ascent + descent
    box = [(w - tw) / 2 - pad_x, cy - th / 2 - pad_y, (w + tw) / 2 + pad_x, cy + th / 2 + pad_y]
    if dark:
        pill, border, ink = (255, 255, 255, 38), (255, 255, 255, 90), (255, 255, 255, 255)
    else:
        pill, border, ink = (255, 255, 255, 150), (47, 99, 255, 70), (30, 76, 214, 255)
    d.rounded_rectangle(box, radius=(box[3] - box[1]) / 2, fill=pill, outline=border, width=scale)
    d.text((w / 2, cy), TEXT, font=f, fill=ink, anchor="mm")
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
