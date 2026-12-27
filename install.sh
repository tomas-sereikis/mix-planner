#!/bin/zsh
# Puts the app of `./bundle.sh` in place of the installed one and opens it
set -e
cd "${0:a:h}"
new="target/release/Mix Planner.app"; app="/Applications/Mix Planner.app"
# That one belongs to macOS, and TestFlight or the App Store brings its new versions
[[ ! -d "$app/Contents/_MASReceipt" ]] || { echo "The installed one is from Apple: ./store.sh sends it the new version"; exit 0 }
runs() { pgrep -f "^$app/" > /dev/null }
if runs; then
  osascript -e 'tell application id "com.tomassereikis.mixplanner" to quit'
  for i in {1..20}; do runs || break; sleep 0.5; done
  ! runs || { echo "It did not quit" >&2; exit 1 }
fi
rm -rf "$app.new"; ditto "$new" "$app.new"; rm -rf "$app"; mv "$app.new" "$app"
codesign --verify --strict "$app"
open "$app"
