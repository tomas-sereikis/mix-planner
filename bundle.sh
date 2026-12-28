#!/bin/zsh
# Builds "Mix Planner.app" in target/release; `./bundle.sh universal` for both Apple silicon and Intel,
# `./bundle.sh store` the same for the App Store: signed as SIGN_AS, with the PROFILE of Apple in it
set -e
cd "${0:a:h}"
app="target/release/Mix Planner.app"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
if [[ "$1" == (universal|store) ]]; then
  both=(aarch64-apple-darwin x86_64-apple-darwin)
  # The MP3 encoder asks which Intel processor it is on, with a function of clang that Rust leaves out
  export CARGO_TARGET_X86_64_APPLE_DARWIN_RUSTFLAGS="-C link-arg=$(xcrun clang -print-resource-dir)/lib/darwin/libclang_rt.osx.a"
  for target in $both; do cargo build --release --target $target; done
  mkdir -p target/release
  lipo -create -output target/release/mix-planner target/${^both}/release/mix-planner
else
  cargo build --release
fi
rm -rf "$app"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/mix-planner "$app/Contents/MacOS/"
cp assets/icon.icns "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>mix-planner</string>
<key>CFBundleIdentifier</key><string>com.tomassereikis.mixplanner</string>
<key>CFBundleName</key><string>Mix Planner</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$(date -u +%Y%m%d.%H%M)</string>
<key>CFBundleSupportedPlatforms</key><array><string>MacOSX</string></array>
<key>NSHumanReadableCopyright</key><string>© 2026 Tomas Sereikis</string>
<key>ITSAppUsesNonExemptEncryption</key><false/>
<key>CFBundleIconFile</key><string>icon</string>
<key>LSApplicationCategoryType</key><string>public.app-category.music</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
# What the libraries in it ask to be passed on
python3 licenses.py > "$app/Contents/Resources/licenses.txt"
cp LICENSE "$app/Contents/Resources/"
if [[ "$1" == store ]]; then
  # What the app from GitHub kept is taken over the first time
  cp store/container-migration.plist "$app/Contents/Resources/"
  install -m 644 "$PROFILE" "$app/Contents/embedded.provisionprofile"
  xattr -cr "$app"
  codesign --force --options runtime --timestamp --entitlements store/entitlements.plist --sign "$SIGN_AS" "$app"
elif [[ -n "$SIGN_AS" ]]; then
  # A Developer ID, as Apple wants it before `./notarize.sh`
  codesign --force --options runtime --timestamp --sign "$SIGN_AS" "$app"
else
  # macOS ties the permission to read Documents to this requirement: by the name alone it holds from one build to the next
  codesign --force --sign - -r='designated => identifier "com.tomassereikis.mixplanner"' "$app"
fi
