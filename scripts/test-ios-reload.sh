#!/usr/bin/env bash
# Exercise the actual launch script with a fake simulator and prebuilt fixture.
set -euo pipefail
cd "$(dirname "$0")/.."
sandbox="$(mktemp -d)"
trap 'rm -rf -- "$sandbox"' EXIT
touch "$sandbox/demo"
uname() { echo Darwin; }
xcrun() {
  [[ -z "${HOBEL_SIM_SECRET:-}" ]]
  case "$2" in
    install)
      [[ -z "${SIMCTL_CHILD_HOBEL_DEV_TOKENS_SECRET:-}" ]]
      ;;
    launch)
      if [[ "$EXPECT" == live ]]; then
        [[ "$*" == "simctl launch --terminate-running-process --console-pty booted dev.hobel.demo" ]]
        [[ "$SIMCTL_CHILD_HOBEL_DEV_TOKENS_ADDR" == 127.0.0.1:37501 ]]
        [[ "$SIMCTL_CHILD_HOBEL_DEV_TOKENS_SECRET" == fixture ]]
      else
        [[ "$*" == "simctl launch booted dev.hobel.demo" ]]
        [[ -z "${SIMCTL_CHILD_HOBEL_DEV_TOKENS_SECRET:-}" ]]
      fi
      echo "$EXPECT" >> "$RESULT"
      ;;
    *) exit 1 ;;
  esac
}
codesign() { return 0; }
export -f uname xcrun codesign
export RESULT="$sandbox/result"
export HOBEL_SIM_ADDR=127.0.0.1:37501 HOBEL_SIM_SECRET=fixture
args=(demo --binary "$sandbox/demo" --target sim --install --out "$sandbox/out")
EXPECT=live bash scripts/ios-app "${args[@]}" --debug
EXPECT=release bash scripts/ios-app "${args[@]}" --release
unset HOBEL_SIM_ADDR HOBEL_SIM_SECRET
EXPECT=ordinary bash scripts/ios-app "${args[@]}" --debug
[[ "$(cat "$RESULT")" == $'live\nrelease\nordinary' ]]
