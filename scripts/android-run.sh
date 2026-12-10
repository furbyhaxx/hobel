#!/usr/bin/env bash
set -euo pipefail

scripts=$(cd -- "$(dirname -- "$0")" && pwd)
export HOBEL_ANDROID_DEFAULT_ABI=x86_64
export HOBEL_ANDROID_DEFAULT_MANIFEST="$scripts/../examples/android-hello/Cargo.toml"

deploy=(--install --launch)
args=()
for arg in "$@"; do
  case "$arg" in
    --build-only) deploy=() ;;
    -h|--help)
      printf '%s\n\n' 'android-run.sh installs and launches by default. Pass --build-only to skip.'
      exec "$scripts/android-app" --help ;;
    *) args+=("$arg") ;;
  esac
done
exec "$scripts/android-app" "${deploy[@]}" "${args[@]}"
