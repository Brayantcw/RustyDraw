#!/usr/bin/env bash
# Builds RustyDraw in release mode and wraps it in target/RustyDraw.app.
set -euo pipefail
cd "$(dirname "$0")/.."
package_id=$(cargo pkgid --locked)
version=${package_id##*[@#]}
cargo build --release --locked
APP=target/RustyDraw.app/Contents
mkdir -p "$APP/MacOS" "$APP/Resources"
/usr/bin/strip -S -x -o "$APP/MacOS/rustydraw" target/release/rustydraw
# App icon: render assets/icon.svg at every size and pack it as .icns.
rm -rf target/AppIcon.iconset
cargo run --quiet --release --locked --example app_icon -- assets/icon.svg target/AppIcon.iconset
iconutil -c icns target/AppIcon.iconset -o "$APP/Resources/AppIcon.icns"
cat > "$APP/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>RustyDraw</string>
<key>CFBundleIdentifier</key><string>dev.rustydraw.app</string>
<key>CFBundleExecutable</key><string>rustydraw</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
/usr/bin/codesign --force --sign - target/RustyDraw.app
/usr/bin/codesign --verify --strict target/RustyDraw.app
echo "Built target/RustyDraw.app"
