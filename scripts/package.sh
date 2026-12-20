#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
app=target/RustyDraw.app
codesign --verify --strict "$app"
arch=$(lipo -archs "$app/Contents/MacOS/rustydraw")
[[ "$arch" == arm64 || "$arch" == x86_64 ]] || exit 1
name=RustyDraw-$arch
mkdir -p target/dist
work=$(mktemp -d "$PWD/target/package.XXXXXX")
trap 'rm -rf "$work"' EXIT
swift scripts/dmg-background.swift
uvx --from dmgbuild==1.6.5 dmgbuild -s scripts/dmg.json RustyDraw "$work/$name.dmg"
hdiutil verify -quiet "$work/$name.dmg"
mkdir "$work/mount"
hdiutil attach -quiet -readonly -nobrowse -mountpoint "$work/mount" "$work/$name.dmg"
trap 'hdiutil detach -quiet "$work/mount" && rm -rf "$work"' EXIT
test "$(readlink "$work/mount/Applications")" = /Applications
codesign --verify --strict "$work/mount/RustyDraw.app"
"$work/mount/RustyDraw.app/Contents/MacOS/rustydraw" validate < examples/architecture.json
hdiutil detach -quiet "$work/mount"
trap 'rm -rf "$work"' EXIT
ditto -c -k --sequesterRsrc --keepParent "$app" "$work/$name.zip"
ditto -x -k "$work/$name.zip" "$work/extracted"
codesign --verify --strict "$work/extracted/RustyDraw.app"
mv "$work/$name.dmg" "$work/$name.zip" target/dist/
cd target/dist
shasum -a 256 "$name.dmg" "$name.zip" > SHA256SUMS
shasum -a 256 -c SHA256SUMS