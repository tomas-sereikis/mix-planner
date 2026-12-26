#!/bin/zsh
# Has Apple check the app of `./bundle.sh`, so that macOS opens it without a question, and packs it as Mix-Planner.zip.
# NOTARY_KEY: the file of an App Store Connect key, NOTARY_KEY_ID and NOTARY_ISSUER: its numbers
set -e
cd "${0:a:h}"
app="target/release/Mix Planner.app"
zip="Mix-Planner.zip"
key=(--key "$NOTARY_KEY" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER")
ditto -c -k --keepParent "$app" "$zip"
answer=$(xcrun notarytool submit "$zip" $key --wait --timeout 30m --output-format json)
field() { plutil -extract "$1" raw -o - - <<< "$answer" }
if [[ "$(field status)" != Accepted ]]; then
  echo "$answer"
  xcrun notarytool log "$(field id)" $key
  exit 1
fi
# The answer travels with the app: it opens without the internet too
xcrun stapler staple "$app"
spctl --assess --type execute --verbose "$app"
ditto -c -k --keepParent "$app" "$zip"
