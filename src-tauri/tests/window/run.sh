#!/usr/bin/env bash
# Run the window tests: each *.test.js drives the real app window (needs a
# display; on a headless machine wrap this in xvfb-run).
#
#     src-tauri/tests/window/run.sh                 # every test
#     src-tauri/tests/window/run.sh layers.test.js  # one test
#     ALEKHYAM_SHOTS=/tmp/shots src-tauri/tests/window/run.sh   # keep screenshots
#
# A test names the project it opens on a first-line comment:
#     // fixture: crates/core/tests/fixtures/python/shapesAndImage.plot
set -u
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)

cargo build -q -p alekhyam --features dev-driver --manifest-path "$root/Cargo.toml" || exit 1
bin="$root/target/debug/alekhyam"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
shots=${ALEKHYAM_SHOTS:-}
[ -n "$shots" ] && mkdir -p "$shots"

if [ $# -gt 0 ]; then
  tests=()
  for t in "$@"; do tests+=("$here/$(basename "$t")"); done
else
  tests=("$here"/*.test.js)
fi

failed=()
for t in "${tests[@]}"; do
  name=$(basename "$t" .test.js)
  fixture=$(sed -n '1s|^// fixture: *||p' "$t")
  args=()
  if [ "$fixture" = "@bench100k" ]; then
    # 100,000 rows of t and nine signals, for the performance test.
    awk 'BEGIN { print "t,y0,y1,y2,y3,y4,y5,y6,y7,y8"; for (i = 0; i < 100000; i++) { t = i / 1000; printf "%g", t; for (k = 0; k < 9; k++) printf ",%g", sin(t * (1 + k * 0.3)) + (i * 7 + k) % 100 / 1000; print "" } }' > "$work/bench.csv"
    args=("$work/bench.csv")
  elif [ -n "$fixture" ]; then
    # A copy, so a test can never change the fixture on disk.
    cp "$root/$fixture" "$work/$name.plot"
    args=("$work/$name.plot")
  fi
  { printf 'const SHOTS = %s;\n' "\"$shots\""; cat "$here/harness.js" "$t"; } > "$work/$name.js"
  mkdir -p "$work/config-$name"
  echo "── $name"
  XDG_CONFIG_HOME="$work/config-$name" ALEKHYAM_DRIVE="$work/$name.js" timeout 180 "$bin" "${args[@]}" 2>&1 | grep '^\[drive\]' | sed 's/^\[drive\] /   /'
  status=${PIPESTATUS[0]}
  if [ "$status" -ne 0 ]; then
    failed+=("$name (exit $status)")
  fi
done

if [ ${#failed[@]} -gt 0 ]; then
  echo "window tests failed: ${failed[*]}"
  exit 1
fi
echo "window tests passed: ${#tests[@]}"
