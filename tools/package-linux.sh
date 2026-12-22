#!/bin/sh
# Builds the Linux archive for the release page. Needs cargo-zigbuild and zig, so that it also starts on older distributions. usage: tools/package-linux.sh <out folder>
set -e
out=$(mkdir -p "$1" && cd "$1" && pwd); root=$(cd "$(dirname "$0")/.." && pwd); cd "$root/src/app"
cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.28
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); name=midway-of-madness-plus; tmp=$(mktemp -d); mkdir "$tmp/$name"
cp target/x86_64-unknown-linux-gnu/release/mom_plus "$tmp/$name/$name"; cp linux/add-to-menu.sh "$tmp/$name/"; chmod 755 "$tmp/$name/$name" "$tmp/$name/add-to-menu.sh"
cp "$root/logo/logo_256.png" "$tmp/$name/logo.png"; cp "$root/docs/LINUX.txt" "$tmp/$name/"; cp res/linux/NOTICE.md "$tmp/$name/THIRD-PARTY.md"
for f in "$root"/docs/USER_GUIDE*.txt; do cp "$f" "$tmp/$name/README${f##*USER_GUIDE}"; done
tar -C "$tmp" --owner=0 --group=0 --numeric-owner -czf "$out/MidwayOfMadnessPlus_v${version}_linux.tar.gz" "$name"; rm -r "$tmp"; ls -l "$out"
