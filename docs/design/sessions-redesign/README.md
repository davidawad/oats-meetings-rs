# Sessions list redesign (dot-4uzgol.146)

Renders of the Sessions tab over the eight fixture sessions in `crates/ui/src/shots.rs`
(1100x720 at 2x), drawn offscreen by GPUI's headless wgpu renderer:

| Theme | Before | After |
|---|---|---|
| dark | `before-dark.png` | `after-dark.png`, `after-dark-scrolled.png` (pinned day heading) |
| light | `before-light.png` | `after-light.png` |
| gruvbox, `ui.theme = "omarchy"`, `ui.style.preset = "omarchy"` | `before-gruvbox-omarchy.png` | `after-gruvbox-omarchy.png` |

Regenerate (Linux pod, after `source ci/nix-env.sh`): build the lib tests, then run the test binary
with lavapipe from nix mesa as the Vulkan driver. Mesa needs the nix glibc, so start the binary
through the nix loader:

```sh
cargo test -p oats-ui --lib --no-run
VK_ICD_FILENAMES=$MESA/share/vulkan/icd.d/lvp_icd.x86_64.json OATS_RENDER_DIR=/tmp/shots \
  $GLIBC/lib/ld-linux-x86-64.so.2 --library-path "$GLIBC/lib:$GCC_LIB/lib:$LD_LIBRARY_PATH" \
  target/debug/build/oats-ui/*/out/oats_ui-<hash> shots --nocapture
```

`$MESA`, `$GLIBC` and `$GCC_LIB` are the nix store paths of `mesa` and its glibc and gcc lib.
On macOS the Metal headless renderer needs none of this.
