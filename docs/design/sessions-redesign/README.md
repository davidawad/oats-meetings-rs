# Sessions list redesign (dot-4uzgol.146)

Renders of the Sessions tab over the eight fixture sessions in `crates/ui/src/shots.rs`
(1100x720 at 2x), drawn offscreen by GPUI's headless wgpu renderer:

| Theme | Before | After |
|---|---|---|
| dark | `before-dark.png` | `after-dark.png`, `after-dark-scrolled.png` (pinned day heading) |
| light | `before-light.png` | `after-light.png` |
| gruvbox, `ui.theme = "omarchy"`, `ui.style.preset = "omarchy"` | `before-gruvbox-omarchy.png` | `after-gruvbox-omarchy.png` |

Regenerate all four after shots in one command:

```sh
ci/render-shots.sh
```

On Linux the script uses lavapipe from nix mesa as the Vulkan driver and starts the test binary
through the nix glibc loader. On macOS the Metal headless renderer needs none of this setup.
