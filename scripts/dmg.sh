#!/bin/sh
# Compile FreeMyMac en version finale et produit un .dmg à installer.
# Signé avec votre certificat Apple Development s'il y en a un : l'accès complet
# au disque accordé à FreeMyMac reste valable d'une version à l'autre.
set -e
cd "$(dirname "$0")/.."
if [ -z "$APPLE_SIGNING_IDENTITY" ]; then
  id=$(security find-identity -v -p codesigning 2>/dev/null | awk '/Apple Development/ { print $2; exit }')
  if [ -n "$id" ]; then export APPLE_SIGNING_IDENTITY="$id"; fi
fi
npx tauri build --bundles dmg
ls src-tauri/target/release/bundle/dmg/*.dmg
