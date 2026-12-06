#!/usr/bin/env bash
# Re-makes vendor/accesskit_android: the accesskit_android crate exactly as published on crates.io
# at <version>, plus vendor/accesskit_android.patch (a node that supports Action::Click reports
# `isClickable`, which UiAutomator's `By.clickable`, Espresso and Accessibility Scanner read; the
# published adapter only adds the click action). Run it when AccessKit is bumped, then build: a
# patch that no longer applies fails here, and the change goes back in by hand. If upstream
# AccessKit takes the change, delete vendor/accesskit_android and its `[patch.crates-io]` entry
# instead.
# Usage: scripts/vendor-accesskit-android.sh <version>     e.g. scripts/vendor-accesskit-android.sh 0.9.1
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
version="${1:?usage: scripts/vendor-accesskit-android.sh <version>}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -fsSL "https://static.crates.io/crates/accesskit_android/accesskit_android-$version.crate" -o "$tmp/crate.tar.gz"
tar -xzf "$tmp/crate.tar.gz" -C "$tmp"
rm -rf vendor/accesskit_android
mv "$tmp/accesskit_android-$version" vendor/accesskit_android
git apply --directory=vendor/accesskit_android vendor/accesskit_android.patch
echo "vendor/accesskit_android: accesskit_android $version + vendor/accesskit_android.patch"
