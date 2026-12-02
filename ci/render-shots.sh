#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

NIXPKGS=github:NixOS/nixpkgs/3ec636362e1816bc2f0888fa0fa2c69f1bc9e504
nixpkgs_build() {
  nix --extra-experimental-features 'nix-command flakes' build \
    --no-link --print-out-paths "$NIXPKGS#$1"
}

MESA=$(nixpkgs_build mesa)
GLIBC=$(nixpkgs_build glibc.out)
GCC_LIB=$(nixpkgs_build gcc)
source ci/nix-env.sh
export VK_ICD_FILENAMES="$MESA/share/vulkan/icd.d/lvp_icd.x86_64.json"

render_dir=$(mktemp -d)
trap 'rm -rf "$render_dir"' EXIT
export OATS_RENDER_DIR="$render_dir"
test_bin=$(cargo test -p oats-ui --lib --no-run --message-format=json |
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
  --library-path "$GLIBC/lib:$GCC_LIB/lib:$LD_LIBRARY_PATH" \
  "$test_bin" shots --nocapture

shots_dir=docs/design/sessions-redesign
cp "$render_dir/sessions-dark.png" "$shots_dir/after-dark.png"
cp "$render_dir/sessions-light.png" "$shots_dir/after-light.png"
cp "$render_dir/sessions-gruvbox-omarchy.png" "$shots_dir/after-gruvbox-omarchy.png"
cp "$render_dir/sessions-dark-scrolled.png" "$shots_dir/after-dark-scrolled.png"
cp "$render_dir/sessions-dark-narrow.png" "$shots_dir/after-dark-narrow.png"
cp "$render_dir/sessions-light-narrow.png" "$shots_dir/after-light-narrow.png"
cp "$render_dir/sessions-gruvbox-omarchy-narrow.png" "$shots_dir/after-gruvbox-omarchy-narrow.png"
cp "$render_dir/sessions-dark-export-before.png" "$shots_dir/export-before-dark.png"
cp "$render_dir/sessions-dark-export-after.png" "$shots_dir/export-after-dark.png"
cp "$render_dir/sessions-light-export-before.png" "$shots_dir/export-before-light.png"
cp "$render_dir/sessions-light-export-after.png" "$shots_dir/export-after-light.png"
cp "$render_dir/sessions-gruvbox-omarchy-export-before.png" "$shots_dir/export-before-gruvbox.png"
cp "$render_dir/sessions-gruvbox-omarchy-export-after.png" "$shots_dir/export-after-gruvbox.png"
cp "$render_dir/sessions-export-menu-detail.png" "$shots_dir/export-menu-detail.png"
cp "$render_dir/sessions-export-menu-bulk.png" "$shots_dir/export-menu-bulk.png"
