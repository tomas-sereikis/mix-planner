#!/bin/zsh
# Builds the app for the App Store and sends it to App Store Connect; `./store.sh check` only asks Apple whether it would be taken.
# The folder below also holds store.provisionprofile, admin.p8 and ADMIN_KEY_ID in notary.env.
set -e
cd "${0:a:h}"
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
keys="${MIXPLANNER_KEYS:-$HOME/.config/mix-planner-signing}"
source "$keys/notary.env"
chain="$keys/sign.keychain-db"
security unlock-keychain -p "$(< "$keys/keychain.pass")" "$chain"
name() { security find-identity -v "$chain" | sed -n "s/.*\"\(3rd Party Mac Developer $1.*\)\"/\1/p" | head -1 }
export SIGN_AS="$(name Application)" PROFILE="$keys/store.provisionprofile" MACOSX_DEPLOYMENT_TARGET=12.0
nice ./bundle.sh store
pkg="target/Mix-Planner.pkg"
productbuild --component "target/release/Mix Planner.app" /Applications --sign "$(name Installer)" --keychain "$chain" "$pkg"
# altool looks for the key under this name
trap 'rm -rf "$API_PRIVATE_KEYS_DIR"' EXIT
export API_PRIVATE_KEYS_DIR="$(mktemp -d)"
cp "$keys/admin.p8" "$API_PRIVATE_KEYS_DIR/AuthKey_$ADMIN_KEY_ID.p8"
mkdir -p target/store
plutil -extract CFBundleVersion raw "target/release/Mix Planner.app/Contents/Info.plist" > target/store/build
[[ "$1" == check ]] && todo=--validate-app || todo=--upload-app
xcrun altool $todo -f "$pkg" -t macos --apiKey "$ADMIN_KEY_ID" --apiIssuer "$NOTARY_ISSUER"
