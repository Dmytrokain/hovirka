#!/bin/sh
# Tests and builds the app for Apple and Intel Macs: dist/TinyASR-Dictate.dmg
# Needs Rust and the Xcode command line tools. SIGN: a signing identity; without one it's only signed for this Mac's checks.
set -eu
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
export MACOSX_DEPLOYMENT_TARGET=13.0
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo test --release --locked
cargo build --release --locked --target aarch64-apple-darwin
cargo build --release --locked --target x86_64-apple-darwin

app="dist/dmg/TinyASR Dictate.app"
rm -rf dist/dmg dist/icon.iconset
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" dist/icon.iconset
lipo -create -output "$app/Contents/MacOS/tinyasr-dictate" target/aarch64-apple-darwin/release/tinyasr-dictate target/x86_64-apple-darwin/release/tinyasr-dictate
for s in 16 32 128 256 512; do
    sips -z $s $s res/icon-mac-512.png --out "dist/icon.iconset/icon_${s}x$s.png" >/dev/null
done
iconutil -c icns -o "$app/Contents/Resources/app.icns" dist/icon.iconset
rm -r dist/icon.iconset
sed "s/VERSION/$version/" packaging/macos/Info.plist > "$app/Contents/Info.plist"
# Sparkle, for updates of the app itself. Loaded at run time, so builds without it still work.
sparkle=$(packaging/macos/sparkle.sh)
mkdir -p "$app/Contents/Frameworks"
ditto "$sparkle/Sparkle.framework" "$app/Contents/Frameworks/Sparkle.framework"
cp LICENSE NOTICE THIRD_PARTY_LICENSES.txt "$app/Contents/Resources/"
# Sparkle's parts first, from the inside out, then the app.
fw="$app/Contents/Frameworks/Sparkle.framework/Versions/B"
for part in "$fw/XPCServices/Installer.xpc" "$fw/XPCServices/Downloader.xpc" "$fw/Autoupdate" "$fw/Updater.app" "$app/Contents/Frameworks/Sparkle.framework"; do
    codesign --force --options runtime --sign "${SIGN:--}" "$part"
done
if [ -n "${SIGN:-}" ]; then
    codesign --force --options runtime --entitlements packaging/macos/entitlements.plist --sign "$SIGN" "$app"
else
    codesign --force --sign - "$app"
fi
ln -s /Applications dist/dmg/Applications
hdiutil create -volname "TinyASR Dictate" -srcfolder dist/dmg -ov -format UDZO dist/TinyASR-Dictate.dmg
