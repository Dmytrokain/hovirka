#!/bin/sh
# Downloads Sparkle once, checks it, and prints the folder it's in.
set -eu
cd "$(dirname "$0")/../.."
v=2.11.1
sum=d1ab0b72bb04127d1bc3c530a65521a69399149c772d18937e4b5a18a73ade98
dir="target/sparkle-$v"
if [ ! -d "$dir/Sparkle.framework" ]; then
    mkdir -p target
    curl -fsSL -o "target/sparkle-$v.tar.xz" "https://github.com/sparkle-project/Sparkle/releases/download/$v/Sparkle-$v.tar.xz"
    echo "$sum  target/sparkle-$v.tar.xz" | shasum -a 256 -c - >&2
    rm -rf "$dir" && mkdir -p "$dir"
    tar -xf "target/sparkle-$v.tar.xz" -C "$dir"
    rm "target/sparkle-$v.tar.xz"
fi
echo "$dir"
