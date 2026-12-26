#!/bin/zsh
# Builds "Mix Planner.app" in target/release
set -e
cd "${0:a:h}"
cargo build --release
app="target/release/Mix Planner.app"
rm -rf "$app"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/mix-planner "$app/Contents/MacOS/"
cp assets/icon.icns "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>mix-planner</string>
<key>CFBundleIdentifier</key><string>com.tomassereikis.mixplanner</string>
<key>CFBundleName</key><string>Mix Planner</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.2.0</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>LSApplicationCategoryType</key><string>public.app-category.music</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
# macOS ties the permission to read Documents to this requirement: by the name alone it holds from one build to the next
codesign --force --sign - -r='designated => identifier "com.tomassereikis.mixplanner"' "$app"
