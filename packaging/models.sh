#!/bin/sh
# Puts the speech models this version of the app needs on GitHub, in this repository's "models" release, where the
# app downloads them from. The list is in src/langs.rs. The models that aren't there yet come from tinyasr, and each
# must match its SHA-256. Nothing is ever removed or replaced: older versions of the app still need theirs.
#
#   packaging/models.sh [--dry-run] [MODEL...]
#
# --dry-run: downloads and checks, but doesn't upload. MODEL: only these, such as en-ru-uk.
set -eu
cd "$(dirname "$0")/.."
dry=
if [ "${1:-}" = "--dry-run" ]; then dry=1; shift; fi
repo=Dmytrokain/hovirka
commit=$(sed -n 's/^pub const COMMIT: &str = "\(.*\)";.*/\1/p' src/langs.rs)
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT

# Lines of "name sha256".
tr -d '\r' < src/langs.rs | sed -n 's/^        name: "\(.*\)",$/\1/p; s/^        sha256: "\([0-9a-f]\{64\}\)",$/\1/p' | paste -d ' ' - - > "$dir/list"
n=$(wc -l < "$dir/list")
[ -n "$commit" ] && [ "$n" -gt 0 ] || { echo "Can't read src/langs.rs." >&2; exit 1; }
if grep -vE '^[A-Za-z0-9_-]+ [0-9a-f]{64}$' "$dir/list" >&2; then echo "Strange lines in src/langs.rs." >&2; exit 1; fi

if [ -z "$dry" ] && ! gh release view models --repo "$repo" >/dev/null 2>&1; then
    cat > "$dir/notes.md" <<'EOF'
The speech models that Hovirka downloads. To get the app, see the [latest release](../../releases/latest).

They are made by dkaraush, are part of [tinyasr](https://github.com/dkaraush/tinyasr), and are copied here unchanged under the Apache License 2.0 (the LICENSE file below). They were trained primarily on [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) by ESPnet, CC BY 3.0. The end of each name is the start of the file's SHA-256.
EOF
    # A pre-release, so that it never counts as the latest one, where installed apps look for updates.
    gh release create models vendor/tinyasr/LICENSE --repo "$repo" --prerelease --latest=false --title "Speech models" --notes-file "$dir/notes.md"
fi
# Only finished uploads count.
gh api --paginate "repos/$repo/releases/tags/models" --jq '.assets[] | select(.state == "uploaded") | .name' > "$dir/there" 2>/dev/null || {
    [ -n "$dry" ] || { echo "Can't list the models release." >&2; exit 1; }
    : > "$dir/there"
}

while read -r name sum; do
    if [ $# -gt 0 ]; then case " $* " in *" $name "*) ;; *) continue ;; esac; fi
    # The same name as in src/models.rs.
    file="$name-$(printf %.12s "$sum").tzf.gz"
    if grep -qxF "$file" "$dir/there"; then echo "there: $file"; continue; fi
    curl -fsSL --proto =https --retry 3 -o "$dir/$file" "https://raw.githubusercontent.com/dkaraush/tinyasr/$commit/models/$name.tzf.gz"
    got=$(sha256sum "$dir/$file" | cut -c1-64)
    [ "$got" = "$sum" ] || { echo "$name: SHA-256 is $got, not $sum." >&2; exit 1; }
    if [ -n "$dry" ]; then echo "checked: $file"; else
        # --clobber: an upload that was cut off leaves an unusable file with this name.
        gh release upload models "$dir/$file" --repo "$repo" --clobber </dev/null
        echo "added: $file"
    fi
    rm "$dir/$file"
done < "$dir/list"
