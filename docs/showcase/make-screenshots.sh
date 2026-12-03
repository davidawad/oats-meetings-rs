#!/usr/bin/env bash
# Render the screenshot corpus in docs/showcase.md (dot-4uzgol.161) into docs/showcase/.
#
#   docs/showcase/make-screenshots.sh                         # every shot, every theme
#   docs/showcase/make-screenshots.sh live-recording          # one shot in every theme
#   docs/showcase/make-screenshots.sh sessions-gruvbox-omarchy notes-dark
#
# Every shot is the real MainWindow drawn by GPUI's headless renderer
# (crates/ui/src/shots.rs, `showcase_renders_every_tab_to_png`) over the generic sample sessions
# of `seed_fixtures`: no personal data. Like ci/render-shots.sh it runs in a Linux pod: it sources
# ci/nix-env.sh, renders on Mesa's lavapipe Vulkan driver, then shrinks each PNG with pngquant and
# oxipng from the same pinned nixpkgs.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.."

NIXPKGS=github:NixOS/nixpkgs/3ec636362e1816bc2f0888fa0fa2c69f1bc9e504
nixpkgs_build() {
  nix --extra-experimental-features 'nix-command flakes' build \
    --no-link --print-out-paths "$NIXPKGS#$1"
}
# The output of a package that carries `bin/$1` (pngquant also has a -man output).
nixpkgs_tool() {
  for o in $(nixpkgs_build "$1"); do
    if [ -x "$o/bin/$1" ]; then
      echo "$o/bin/$1"
      return
    fi
  done
  echo "no bin/$1 in nixpkgs#$1" >&2
  return 1
}

MESA=$(nixpkgs_build mesa)
GLIBC=$(nixpkgs_build glibc.out)
GCC_LIB=$(nixpkgs_build gcc)
# libstdc++ for whisper.cpp and sherpa-onnx, paired with the nix glibc the shots run under.
CXX_LIB=$(nixpkgs_build gcc.cc.lib | grep -v -- -man | tail -1)
PNGQUANT=$(nixpkgs_tool pngquant)
OXIPNG=$(nixpkgs_tool oxipng)
source ci/nix-env.sh
export VK_ICD_FILENAMES="$MESA/share/vulkan/icd.d/lvp_icd.x86_64.json"

render_dir=$(mktemp -d)
trap 'rm -rf "$render_dir"' EXIT
export OATS_SHOWCASE_DIR="$render_dir"
OATS_SHOWCASE_ONLY=$(IFS=,; echo "$*")
export OATS_SHOWCASE_ONLY
# The release builds' local speech runtimes, so the Models tab and the Live header show what a user sees.
test_bin=$(cargo test -p oats-ui --lib --no-run --message-format=json \
  --features oats-core/whisper,oats-core/parakeet |
  python3 -c '
import json
import sys
test_bin = None
for line in sys.stdin:
    message = json.loads(line)
    if (message.get("reason") == "compiler-artifact"
            and message.get("target", {}).get("name") == "oats_ui"
            and message.get("profile", {}).get("test") and test_bin is None):
        test_bin = message["executable"]
if test_bin is None:
    raise SystemExit("cargo did not report the oats-ui test binary")
print(test_bin)
')
"$GLIBC/lib/ld-linux-x86-64.so.2" \
  --library-path "$GLIBC/lib:$GCC_LIB/lib:$CXX_LIB/lib:$LD_LIBRARY_PATH" \
  "$test_bin" shots::showcase_renders_every_tab_to_png --exact --nocapture

out=docs/showcase
shopt -s nullglob
shots=("$render_dir"/*.png)
if [ ${#shots[@]} -eq 0 ]; then
  echo "no shot matched: $*" >&2
  exit 1
fi
for png in "${shots[@]}"; do
  dest="$out/$(basename "$png")"
  # Palette quantisation keeps the flat UI colours exact enough and the files small.
  "$PNGQUANT" --force --skip-if-larger --quality 70-95 --speed 1 \
    --output "$dest" -- "$png" || cp "$png" "$dest"
  "$OXIPNG" -q -o 4 --strip safe "$dest"
  echo "$dest $(wc -c < "$dest") bytes"
done
