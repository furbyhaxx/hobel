#!/bin/sh
# Records a motion trace of every element (--trace-all) for each scenario below, at 120 fps on
# the virtual clock, plus the final element tree and what hobel::motion_gate finds (<name>.gate.txt).
# Then scripts/motion-audit/analyze.py reads them.
# Run from the repo root: scripts/motion-audit/run.sh [out-dir] (default target/motion-audit).
set -e
O=${1:-target/motion-audit}
mkdir -p "$O"
S=scripts/motion-audit/scenarios
FPS=120

# name | seconds | command (trace args appended)
run() {
  name=$1; secs=$2; shift 2
  frames=$(python3 -c "print(int($secs * $FPS))")
  echo "== $name ($frames frames)"
  HOBEL_MOTION_GATE="$O/$name.gate.txt" "$@" --fps $FPS --frames "$frames" --trace-all --trace "$O/$name.jsonl" --tree "$O/$name-end.json"
}

if [ "${2:-}" = sections ]; then
  cargo build --profile perf -p mobile-lab --features hobel/tooling --bin mobile-lab-app
  run mixed-sections 1.8 "${CARGO_TARGET_DIR:-target}/perf/mobile-lab-app" --size 390x844 --script "$S/mixed-sections.json"
  python3 scripts/motion-audit/analyze.py --fail --script "$S/mixed-sections.json" "$O/mixed-sections.jsonl"
  exit 0
fi

fluent() {
  cargo build --profile perf -p hobel-fluent --features hobel/tooling,hobel/frame-profile --example gallery
  gallery=${CARGO_TARGET_DIR:-target}/perf/examples/gallery
  set --
  for control in popover drawer loading; do
    case "$control" in
      popover) scene=overlays; duration=2.8 ;;
      drawer) scene=overlays; duration=2.6 ;;
      loading) scene=loading; duration=5.2 ;;
    esac
    for suffix in '' -reduced; do
      name=fluent-$control$suffix
      HOBEL_FRAME_LOG="$O/$name.frames" run "$name" "$duration" "$gallery" --scene "$scene${suffix:+-reduced-motion}" --size 1280x800 --script "$S/$name.json"
      set -- "$@" --script "$S/$name.json" "$O/$name.jsonl"
    done
  done
  python3 scripts/motion-audit/analyze.py --fail "$@"
}
if [ "${2:-}" = fluent ]; then
  fluent
  exit 0
fi

cargo build --profile perf -p hobel-islands --features hobel/tooling --example motion_lab
lab=${CARGO_TARGET_DIR:-target}/perf/examples/motion_lab
for scene in drawer sheet dock-morph maximise; do
  case "$scene" in
    drawer|sheet) size=390x844; duration=4.5; touch=--touch ;;
    dock-morph) size=1280x800; duration=7.5; touch= ;;
    maximise) size=1280x800; duration=4.5; touch= ;;
  esac
  for suffix in '' -reduced; do
    case_name=islands-$scene$suffix
    run "$case_name" "$duration" "$lab" --scene "$scene$suffix" --size "$size" ${touch:+"$touch"} --script "$S/$case_name.json"
    if [ "${2:-}" = islands ] && [ -s "$O/$case_name.gate.txt" ]; then
      cat "$O/$case_name.gate.txt" >&2
      exit 1
    fi
  done
done
if [ "${2:-}" = islands ]; then
  set --
  for script in "$S"/islands-*.json; do
    base=${script##*/}
    set -- "$@" --script "$script" "$O/${base%.json}.jsonl"
  done
  exec python3 scripts/motion-audit/analyze.py --fail "$@"
fi

fluent

MOTION_GATE_OUT="$O/live-tail.gate.txt" sh scripts/motion-audit/scenarios/live-tail.sh
MOTION_GATE_OUT="$O/matched-offset.gate.txt" sh scripts/motion-audit/scenarios/matched-offset.sh
MOTION_GATE_OUT="$O/matched-rotation.gate.txt" sh scripts/motion-audit/scenarios/matched-rotation.sh
cargo build --release -p todo -p settings -p kit-gallery -p odometer -p matched -p playground
cargo build --release -p hobel-kit --features hobel/tooling --example shell --example tab_strip
cargo build --release -p hobel --features tooling --example growth_reorder --example keep_stuck --example sticky --example scroll_keys --example scroll_anchor --example text_glide --example one_snap --example matched_zoom --example hold_layout
B=${CARGO_TARGET_DIR:-target}/release
SH=$B/examples/shell
GR=$B/examples/growth_reorder
KS=$B/examples/keep_stuck
run todo-add-remove   4.4 $B/todo --script $S/todo-add-remove.json
run settings-toggle-retarget 1.5 $B/settings --script examples/settings/scripts/toggle-retarget.json
run settings-segmented-retarget 1.5 $B/settings --script examples/settings/scripts/segmented-retarget.json
run settings-slider   3.0 $B/settings --script examples/settings/scripts/slider.json
run settings-hover    3.0 $B/settings --script examples/settings/scripts/hover.json
run gallery-combobox  3.0 $B/kit-gallery --scene hobel-combobox--searchable --script examples/kit-gallery/scripts/combobox.json
run gallery-combobox-animated 3.0 $B/kit-gallery --scene hobel-combobox--animated-filter --script examples/kit-gallery/scripts/combobox-animated-filter.json
run gallery-scroll-bar 4.0 $B/kit-gallery --scene hobel-scroll-bar--basic --script $S/gallery-scroll-bar.json
run gallery-scroll-bar-hover 3.2 $B/kit-gallery --scene hobel-scroll-bar--basic --script $S/gallery-scroll-bar-hover.json
run gallery-scroll-bar-grow 2.4 $B/kit-gallery --scene hobel-scroll-bar--grow --scroll-bars always --script $S/gallery-scroll-bar-grow.json
run gallery-modal     5.5 $B/kit-gallery --scene motion-focus-modal --script examples/kit-gallery/scripts/motion-focus-modal.json
run gallery-stagger-list 3.0 $B/kit-gallery --scene motion-stagger-list --script examples/kit-gallery/scripts/motion-stagger-list.json
run gallery-mermaid-stream 4.5 $B/kit-gallery --scene hobel-markdown--mermaid-streaming --size 1100x1400 --script $S/gallery-mermaid-stream.json
run gallery-markdown-stream-tail 3.0 $B/kit-gallery --scene hobel-markdown--stream-tail --script $S/gallery-markdown-stream-tail.json
run odometer          5.4 $B/odometer --script $S/odometer.json
run shell-idle        2.0 $SH
run shell-toggle      3.0 $SH --script $S/shell-toggle.json
run shell-peek        5.0 $SH --script $S/shell-peek.json
run shell-resize      3.6 $SH --script $S/shell-resize.json
run shell-reorder     3.6 $SH --script $S/shell-reorder.json
run shell-virtual-peek 5.0 $SH virtual --script $S/shell-peek.json
run shell-virtual-reorder 3.6 $SH virtual --script $S/shell-reorder-virtual.json
run shell-window-resize 3.0 $SH --script $S/shell-window-resize.json
run shell-virtual-window-resize 3.0 $SH virtual --script $S/shell-window-resize.json
run tab-strip       9.0 $B/examples/tab_strip --script $S/tab-strip.json
run growth-reorder    4.2 $GR --script $S/growth-reorder.json
run growth-reorder-virtual 4.0 $GR virtual --script $S/growth-reorder-virtual.json
run keep-stuck        3.2 $KS --script $S/keep-stuck.json
run growth-reorder-grow 3.5 $GR steer --script $S/growth-reorder-grow.json
run growth-reorder-gap 4.7 $GR steer --script $S/growth-reorder-gap.json
run growth-reorder-flight 2.6 $GR steer --script $S/growth-reorder-flight.json
run sticky-scroll     1.6 $B/examples/sticky --script crates/hobel/examples/sticky.json
run scroll-keys       3.2 $B/examples/scroll_keys --script $S/scroll-keys.json
run wheel-distance    1.2 $B/examples/scroll_keys --script $S/wheel-distance.json
run scroll-anchor     3.4 $B/examples/scroll_anchor --script $S/scroll-anchor.json
run text-glide        3.8 $B/examples/text_glide --script $S/text-glide.json
run one-snap          4.4 $B/examples/one_snap --script $S/one-snap.json
run matched-zoom      3.0 $B/examples/matched_zoom --script $S/matched-zoom.json
run matched-timed     3.4 $B/matched --scene timed --script $S/matched-timed.json
run matched-in-place  4.2 $B/matched --scene in-place --script $S/matched-in-place.json
run playground-hover-press 3.0 $B/playground --size 960x560 --playground "Controls/Buttons/Hover & press" --script $S/playground-hover-press.json
run playground-loops-press 4.6 $B/playground --size 960x560 --playground "Controls/Motion/Loops & press offset" --script $S/playground-loops-press.json
run hold-layout       3.5 $B/examples/hold_layout --script $S/hold-layout.json
ls "$O"
