#!/bin/sh
# Signs dist/dmg/Hovirka.app, made by build.sh, and packs it: dist/Hovirka.dmg
# SIGN: a signing identity; without one it's only signed for this Mac's checks.
set -eu
cd "$(dirname "$0")/../.."
app="dist/dmg/Hovirka.app"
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
ln -sfn /Applications dist/dmg/Applications
hdiutil create -volname "Hovirka" -srcfolder dist/dmg -ov -format UDZO dist/Hovirka.dmg
