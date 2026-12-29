#!/bin/sh
# Tests and builds the app: dist/tinyasr-dictate-linux-x86_64.tar.gz, and a .deb if dpkg-deb is there.
# Needs Rust, a C compiler, pkg-config and the ALSA headers (libasound2-dev, alsa-lib-devel or alsa-lib).
# Build on an old distribution: the result needs at least the glibc of the one it was built on.
set -eu
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cargo test --release --locked
cargo build --release --locked

root=dist/linux
rm -rf $root
install -Dm755 "${CARGO_TARGET_DIR:-target}/release/tinyasr-dictate" $root/usr/bin/tinyasr-dictate
install -Dm644 packaging/linux/tinyasr-dictate.desktop -t $root/usr/share/applications
install -Dm644 res/icon.png $root/usr/share/icons/hicolor/256x256/apps/tinyasr-dictate.png
install -Dm644 LICENSE NOTICE THIRD_PARTY_LICENSES.txt -t $root/usr/share/doc/tinyasr-dictate
tar -C $root --owner=0 --group=0 -czf dist/tinyasr-dictate-linux-x86_64.tar.gz usr

if command -v dpkg-deb >/dev/null; then
    mkdir -p $root/DEBIAN
    cat > $root/DEBIAN/control <<EOF
Package: tinyasr-dictate
Version: $version
Architecture: amd64
Maintainer: Dmytrokain <33205985+Dmytrokain@users.noreply.github.com>
Depends: curl, libasound2t64 | libasound2, libgl1, libegl1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon-x11-0, libxrandr2
Recommends: zenity
Section: utils
Priority: optional
Description: Offline hold-to-talk dictation
 Hold a key, speak, release: your words are typed at the cursor, in any program.
EOF
    dpkg-deb --root-owner-group --build $root dist/tinyasr-dictate_amd64.deb
fi
