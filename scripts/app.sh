#!/bin/sh
# Compile FreeMyMac.app (build de débogage) puis l'ouvre. C'est la vraie app que
# macOS autorise : contrairement à `npm run tauri dev`, elle apparaît dans
# Réglages › Accès complet au disque. Signée avec votre certificat Apple
# Development s'il y en a un, l'autorisation tient d'une compilation à l'autre.
set -e
cd "$(dirname "$0")/.."
if [ -z "$APPLE_SIGNING_IDENTITY" ]; then
  id=$(security find-identity -v -p codesigning 2>/dev/null | awk '/Apple Development/ { print $2; exit }')
  if [ -n "$id" ]; then export APPLE_SIGNING_IDENTITY="$id"; fi
fi
npx tauri build --debug --bundles app
osascript -e 'quit app "FreeMyMac"' >/dev/null 2>&1 || true
open src-tauri/target/debug/bundle/macos/FreeMyMac.app
