#!/bin/sh
# Compile FreeMyMac en version finale, universelle (Mac Apple Silicon et Intel),
# et produit un .dmg à installer, avec une
# fenêtre soignée : fond Retina (design/dmg), icônes de 96 pt, fenêtre compacte.
# Signé avec votre certificat Apple Development s'il y en a un : l'accès complet
# au disque accordé à FreeMyMac reste valable d'une version à l'autre.
#
# PUBLIC=1 (npm run dmg:public) prépare un .dmg à publier : signature ad hoc,
# car un certificat Apple Development contient le nom et l'e-mail de son
# titulaire. Sans notarisation, macOS demande de toute façon une confirmation
# au premier lancement sur un autre Mac.
set -e
cd "$(dirname "$0")/.."
ROOT=$(pwd)

if [ "$PUBLIC" = 1 ]; then
  export APPLE_SIGNING_IDENTITY="-"
elif [ -z "$APPLE_SIGNING_IDENTITY" ]; then
  id=$(security find-identity -v -p codesigning 2>/dev/null | awk '/Apple Development/ { print $2; exit }')
  if [ -n "$id" ]; then export APPLE_SIGNING_IDENTITY="$id"; fi
fi

# Les chemins des sources compilées (dont le dossier personnel) sont réécrits
# pour ne pas laisser le nom d'utilisateur dans le binaire.
export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--remap-path-prefix=$HOME=~"
npx tauri build --target universal-apple-darwin --bundles app

VERSION=$(node -p "require('./src-tauri/tauri.conf.json').version")
BUNDLE="$ROOT/src-tauri/target/universal-apple-darwin/release/bundle"
APP="$BUNDLE/macos/FreeMyMac.app"
OUT="$BUNDLE/dmg/FreeMyMac_${VERSION}_universal.dmg"
VOLUME="FreeMyMac"
# Dossier de travail propre à cette exécution (jamais réutilisé ni effacé à l'aveugle).
WORK=$(mktemp -d "${TMPDIR:-/tmp}/freemymac-dmg.XXXXXX")

# Taille de la zone de contenu et positions des icônes (centres), en points.
# Mêmes valeurs que design/dmg/make-background.py.
WIDTH=560
HEIGHT=340
TITLEBAR=28
ICON_SIZE=96
APP_X=150
APPS_X=410
ICON_Y=160

mkdir -p "$WORK/stage/.background" "$BUNDLE/dmg"
cp -R "$APP" "$WORK/stage/"
ln -s /Applications "$WORK/stage/Applications"
cp design/dmg/background.tiff "$WORK/stage/.background/background.tiff"

# Un volume du même nom déjà monté (ancien .dmg ouvert) fausserait la mise en page.
if [ -d "/Volumes/$VOLUME" ]; then hdiutil detach -quiet "/Volumes/$VOLUME" || true; fi

hdiutil create -quiet -srcfolder "$WORK/stage" -volname "$VOLUME" -fs HFS+ -format UDRW -size 80m "$WORK/rw.dmg"
DEVICE=$(hdiutil attach -readwrite -noverify -noautoopen "$WORK/rw.dmg" | awk '/Apple_HFS/ { print $1 }')

# Mise en page de la fenêtre par le Finder (vue icônes, fond, positions).
osascript <<OSA
tell application "Finder"
  tell disk "$VOLUME"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {200, 120, 200 + $WIDTH, 120 + $HEIGHT + $TITLEBAR}
    set opts to the icon view options of container window
    set arrangement of opts to not arranged
    set icon size of opts to $ICON_SIZE
    set text size of opts to 12
    set background picture of opts to file ".background:background.tiff"
    set position of item "FreeMyMac.app" of container window to {$APP_X, $ICON_Y}
    set position of item "Applications" of container window to {$APPS_X, $ICON_Y}
    close
    open
    update without registering applications
    delay 2
    close
  end tell
end tell
OSA

chmod -Rf go-w "/Volumes/$VOLUME" 2>/dev/null || true
sync
hdiutil detach -quiet "$DEVICE"
rm -f "$OUT"
hdiutil convert -quiet "$WORK/rw.dmg" -format UDZO -imagekey zlib-level=9 -o "$OUT"
if [ -n "$APPLE_SIGNING_IDENTITY" ] && [ "$APPLE_SIGNING_IDENTITY" != "-" ]; then codesign --sign "$APPLE_SIGNING_IDENTITY" "$OUT"; fi
echo "$OUT"
