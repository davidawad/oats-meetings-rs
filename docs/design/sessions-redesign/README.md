# Sessions list redesign (dot-4uzgol.146)

Renders of the Sessions tab over the eight fixture sessions in `crates/ui/src/shots.rs`
(1100x720 at 2x), drawn offscreen by GPUI's headless wgpu renderer:

| Theme | Before | After |
|---|---|---|
| dark | `before-dark.png` | `after-dark.png`, `after-dark-scrolled.png` (pinned day heading), `after-dark-narrow.png` |
| light | `before-light.png` | `after-light.png`, `after-light-narrow.png` |
| gruvbox, `ui.theme = "omarchy"`, `ui.style.preset = "omarchy"` | `before-gruvbox-omarchy.png` | `after-gruvbox-omarchy.png`, `after-gruvbox-omarchy-narrow.png` |

The `-narrow` shots are the app's minimum window, 860x560 (1720x1120 at 2x): the list keeps its
`ui.sessions_list_width` share (30-60%, default 45%), titles and the filter hint end in an
ellipsis, and the status chip, size and transcript pane stay on screen.

Export-folder controls, before and after entering a destination:

| Theme | Before | After |
|---|---|---|
| dark | `export-before-dark.png` | `export-after-dark.png` |
| light | `export-before-light.png` | `export-after-light.png` |
| gruvbox | `export-before-gruvbox.png` | `export-after-gruvbox.png` |

Regenerate all shots in one command:

```sh
ci/render-shots.sh
```

On Linux the script uses lavapipe from nix mesa as the Vulkan driver and starts the test binary
through the nix glibc loader. On macOS the Metal headless renderer needs none of this setup.
