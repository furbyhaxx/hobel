#!/usr/bin/env bash
# Regenerates the CoreText reference sheets that `hobel::text::pixel_compare` (its test and
# `--example coretext_compare`) compares Hobel's text with. macOS only. Hobel's layout of each
# case goes to scripts/coretext-reference.swift, which draws it with CoreText, font smoothing on
# and off; layout.txt records that layout so a change to it marks the sheets stale.
#   crates/hobel/tests/coretext/     Inter, committed.
#   crates/hobel/tests/coretext/sf/  San Francisco from this Mac's system font; never committed
#                                   (Apple's font can't be redistributed). Skipped without SFNS.
#   crates/hobel/tests/coretext/mono/  SF Mono (SFNSMono) the same way. Skipped without it.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cargo run -q -p hobel --example coretext_compare -- export "$tmp"
for set in inter sf mono; do
  [[ -d "$tmp/$set" ]] || continue
  for scale in 1 2; do
    swift scripts/coretext-reference.swift "$tmp/$set/cases-${scale}x.json" "$tmp/$set" >/dev/null
  done
done
cargo run -q -p hobel --example coretext_compare -- pack "$tmp"
du -ch crates/hobel/tests/coretext/*.png | tail -1
