#!/bin/zsh
# Builds "Mix Planner GPUI.app" beside the program
set -e
cd "${0:a:h}"
cargo build --release
app="target/release/Mix Planner GPUI.app"
rm -rf "$app"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/mix-planner-native "$app/Contents/MacOS/"
cp ../src-tauri/icons/icon.icns "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>mix-planner-native</string>
<key>CFBundleIdentifier</key><string>com.tomassereikis.mixplanner.gpui</string>
<key>CFBundleName</key><string>Mix Planner GPUI</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
codesign --force --sign - "$app"
