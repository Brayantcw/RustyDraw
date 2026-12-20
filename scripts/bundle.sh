#!/usr/bin/env bash
# Builds RustyDraw in release mode and wraps it in target/RustyDraw.app.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release
APP=target/RustyDraw.app/Contents
mkdir -p "$APP/MacOS"
cp target/release/rustydraw "$APP/MacOS/rustydraw"
cat > "$APP/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>RustyDraw</string>
<key>CFBundleIdentifier</key><string>dev.rustydraw.app</string>
<key>CFBundleExecutable</key><string>rustydraw</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
echo "Built target/RustyDraw.app"
