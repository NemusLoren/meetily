#!/usr/bin/env bash
# Crea la release per macOS: build firmata con il Developer ID, .dmg notarizzato e con staple,
# archivio di aggiornamento firmato e latest.json. Pubblica poi i file su GitHub Releases (vedi docs/AGGIORNAMENTI.md).
#
# Prima volta: serve il profilo di notarizzazione (xcrun notarytool store-credentials "trascrivi" ...),
# il certificato "Developer ID Application" nel portachiavi e la chiave degli aggiornamenti in ~/.tauri.
# Uso: scripts/release-macos.sh ["note di rilascio"]
set -euo pipefail
cd "$(dirname "$0")/.."

NOTES="${1:-}"
NOTARY_PROFILE="${NOTARY_PROFILE:-trascrivi}"
UPDATER_KEY="${UPDATER_KEY:-$HOME/.tauri/trascrivi-updater.key}"
KEYCHAIN_ITEM="${KEYCHAIN_ITEM:-trascrivi-updater-key}"

IDENTITY="${APPLE_SIGNING_IDENTITY:-$(security find-identity -v -p codesigning | awk '/Developer ID Application/ {print $2; exit}')}"
[ -n "$IDENTITY" ] || { echo "Nessun certificato 'Developer ID Application' nel portachiavi."; exit 1; }
[ -f "$UPDATER_KEY" ] || { echo "Manca la chiave degli aggiornamenti: $UPDATER_KEY"; exit 1; }
KEY_PASSWORD="$(security find-generic-password -s "$KEYCHAIN_ITEM" -w 2>/dev/null)" \
  || { echo "Password della chiave non trovata nel portachiavi ($KEYCHAIN_ITEM)."; exit 1; }
xcrun notarytool history --keychain-profile "$NOTARY_PROFILE" >/dev/null 2>&1 \
  || { echo "Profilo di notarizzazione '$NOTARY_PROFILE' non valido."; exit 1; }

VERSION="$(node -p "require('./src-tauri/tauri.conf.json').version")"
ARCH="$(uname -m | sed 's/arm64/aarch64/')"
echo "== Versione $VERSION ($ARCH)"

export TAURI_SIGNING_PRIVATE_KEY="$UPDATER_KEY"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$KEY_PASSWORD"
export APPLE_SIGNING_IDENTITY="$IDENTITY"
export TAURI_CONFIG="{\"bundle\":{\"macOS\":{\"signingIdentity\":\"$IDENTITY\"}}}"

echo "== Build dell'app (firmata, con archivio di aggiornamento)"
# Tauri produce solo l'app: lo script grafico dei .dmg di Tauri è instabile (fallisce se esiste già
# un volume montato con lo stesso nome), quindi il .dmg lo crea questo script.
pnpm run tauri:build -- --bundles app

APP="../target/release/bundle/macos/Trascrivi Seduta.app"
[ -d "$APP" ] || { echo "App non trovata: $APP"; exit 1; }
codesign --verify --deep --strict "$APP"

echo "== Creazione del .dmg"
DMG_DIR="../target/release/bundle/dmg"
DMG="$DMG_DIR/Trascrivi Seduta_${VERSION}_${ARCH}.dmg"
STAGE="$(mktemp -d)"
mkdir -p "$DMG_DIR"
rm -f "$DMG"
ditto "$APP" "$STAGE/Trascrivi Seduta.app"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname "Trascrivi Seduta" -srcfolder "$STAGE" -fs HFS+ -format UDZO -ov "$DMG" >/dev/null
rm -rf "$STAGE"
[ -f "$DMG" ] || { echo "dmg non creato: $DMG"; exit 1; }

echo "== Firma e notarizzazione del .dmg (può richiedere diversi minuti)"
codesign --force --timestamp --sign "$IDENTITY" "$DMG"
xcrun notarytool submit "$DMG" --keychain-profile "$NOTARY_PROFILE" --wait
xcrun stapler staple "$DMG"
xcrun stapler validate "$DMG"

echo "== File di rilascio"
node scripts/make-latest-json.mjs "$NOTES"
