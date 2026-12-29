#!/bin/sh
# Makes the update feeds for a new version, and with --publish puts everything on GitHub as a release.
#
#   packaging/release.sh [--publish] [path/to/Hovirka-Setup.exe]
#
# Run it on the Mac that has the update key (made once with Sparkle's generate_keys --account tinyasr-dictate).
# Before it: packaging/macos/build.sh, and the Windows installer built by packaging\windows\build.ps1.
# The key, the signing certificate and the bundle identifier keep the app's first name, tinyasr-dictate: installed
# apps only take updates that match.
# The release notes come from dist/notes.md if there is one. SPARKLE_KEY_FILE: the update key in a file, as in
# GitHub Actions, instead of the Keychain.
# Installed apps look at the feeds of the latest release: appcast-macos.xml and appcast-windows.xml.
set -eu
cd "$(dirname "$0")/.."
publish=
if [ "${1:-}" = "--publish" ]; then publish=1; shift; fi
exe=${1:-}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
repo=Dmytrokain/hovirka
base=${BASE:-https://github.com/$repo/releases/download/v$version}
bin="$(packaging/macos/sparkle.sh)/bin"
dmg=dist/Hovirka.dmg
[ -f "$dmg" ] || { echo "No $dmg: run packaging/macos/build.sh first." >&2; exit 1; }
built=$(/usr/libexec/PlistBuddy -c "Print CFBundleVersion" "dist/dmg/Hovirka.app/Contents/Info.plist")
[ "$built" = "$version" ] || { echo "$dmg is version $built, not $version." >&2; exit 1; }
if [ -n "${SPARKLE_KEY_FILE:-}" ]; then key="--ed-key-file $SPARKLE_KEY_FILE"; else key="--account tinyasr-dictate"; fi

notes=
if [ -f dist/notes.md ]; then
    notes="<description><![CDATA[$(sed -e 's/&/\&amp;/g; s/</\&lt;/g; s/^- \(.*\)/<li>\1<\/li>/; s/^\([^<].*\)/<p>\1<\/p>/' dist/notes.md)]]></description>"
fi
date=$(LC_ALL=C date -u "+%a, %d %b %Y %H:%M:%S +0000")

# One item: the file, what the update needs, and its signature.
feed() { # file name extra-attributes system-element
    # shellcheck disable=SC2086
    sig=$("$bin/sign_update" $key "$1")
    cat <<EOF
<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
<channel>
<title>Hovirka</title>
<item>
<title>Hovirka $version</title>
<pubDate>$date</pubDate>
<sparkle:version>$version</sparkle:version>
<sparkle:shortVersionString>$version</sparkle:shortVersionString>
$4
<link>https://github.com/$repo/releases/tag/v$version</link>
$notes
<enclosure url="$base/$2" $sig type="application/octet-stream" $3/>
</item>
</channel>
</rss>
EOF
}

feed "$dmg" Hovirka.dmg 'sparkle:os="macos"' '<sparkle:minimumSystemVersion>13.0</sparkle:minimumSystemVersion>' > dist/appcast-macos.xml
files="$dmg dist/appcast-macos.xml"
echo "dist/appcast-macos.xml"
if [ -n "$exe" ]; then
    # The installer replaces the running app quietly, and starts it again.
    feed "$exe" Hovirka-Setup.exe 'sparkle:os="windows-x64" sparkle:installerArguments="/SILENT /SP- /SUPPRESSMSGBOXES /NORESTART"' '' > dist/appcast-windows.xml
    files="$files $exe dist/appcast-windows.xml"
    echo "dist/appcast-windows.xml"
fi
for f in dist/*.deb dist/*.tar.gz; do [ -f "$f" ] && files="$files $f"; done

if [ -n "$publish" ]; then
    if [ -f dist/notes.md ]; then set -- --notes-file dist/notes.md; else set -- --generate-notes; fi
    # shellcheck disable=SC2086
    gh release create "v$version" $files --repo "$repo" --title "Hovirka $version" "$@"
else
    echo "Not published. To publish: packaging/release.sh --publish${exe:+ $exe}"
fi
