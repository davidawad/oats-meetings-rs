# Themes

The window is themeable from config (dot-4uzgol.126): every colour, corner radius, border, the
drafting-table grid, the menu shadow, the fonts and the base text size come from the active
theme. Nothing in `crates/ui/src` outside `theme.rs` writes one itself
(`crates/ui/tests/styling.rs` fails on a literal).

## Choosing a theme: `ui.theme`

| Value | Theme |
|---|---|
| `system` (default) | `dark` or `light`, following the OS appearance |
| `dark` | the built-in ink-blue drafting table (`crates/core/themes/dark.toml`) |
| `light` | the built-in paper drafting table (`crates/core/themes/light.toml`) |
| `omarchy` | the active Omarchy theme's `colors.toml`, re-read when it changes ([below](#omarchy)) |
| `<name>` | the `[ui.themes.<name>]` table in your config |
| a path (`~/themes/paper.toml`, anything with a `/` or ending `.toml`) | a theme file, re-read when it changes |

The built-in themes are theme files embedded in the binary and read by the same loader as your
own. A theme that cannot be read (a missing file, no Omarchy install) falls back to the
OS-matching built-in; the window logs why and `ctl ui-state` shows it as `theme_error`.

Settings > Appearance > Theme lists `system`, `dark`, `light`, `omarchy` (when an Omarchy theme is
active) and every `ui.themes` entry.

## Application icon: `ui.icon.*`

`ui.icon.source = "theme"` (the default) renders the same `oats_` wordmark shown at the top-left of the
window, using the active chrome font, `text` for its letters, `accent` for its underscore, and the
theme's `bg` and grid behind it. It updates with the window theme, including
Omarchy colour-file changes. `ui.icon.source = "default"` keeps the bundled default-theme wordmark, and any other value
is read as a PNG file path. The selected icon is used by the macOS Dock and Cmd-Tab switcher, the
Linux X11 window and hicolor desktop icon, and the tray. On Linux the icon is written to
`~/.local/share/icons/hicolor/256x256/apps/oats-meetings-rs.png` (or `$XDG_DATA_HOME/icons/...`);
the packaged desktop entry already uses that icon name.

## A theme definition

A `[ui.themes.<name>]` table and a theme `.toml` file hold the same keys; every key is optional.

```toml
[ui]
theme = "flat"

[ui.themes.flat]
base = "light"            # dark | light | omarchy | another ui.themes name (default: by mode, else dark)
mode = "light"            # dark | light (default: the base's)
accent = "#C0392B"        # any token below, "#RRGGBB" or "#RRGGBBAA"
grid = "#C0392B10"
font_sans = "Inter"       # an installed family; the bundled IBM Plex when it is missing
font_mono = "JetBrains Mono"

[ui.themes.flat.style]    # in a theme file: [style]
preset = "omarchy"        # none | omarchy: a named style laid first (see Presets); keys below win
radius = 0                # card corner radius in px (0 = square); controls and marks scale with it
borders = false           # hairline outlines on panels, controls, rows
bezels = false            # card frames and inset panels (fill + outline + corners)
grid = false              # the drafting-table grid behind the content
shadows = false           # menu and popover drop shadows
mono = true               # the chrome, wordmark and icon in font_mono
density = "compact"       # adjust base text by -1px | 0px | +1px
font_size = 14            # base text size in px (10..24); scales the wordmark and icon too
```

Tokens a theme leaves unset are its base's. A translucent `#RRGGBBAA` token is composited over the
theme's `bg` (the grid and the shadow keep their alpha).

### Tokens

| Token | Paints |
|---|---|
| `bg` | window background |
| `side` | sidebar (tab rail) and status bar |
| `surface` | cards, panels, inputs |
| `raised` | hovered rows, tags, menus |
| `line`, `line2` | hairlines and panel outlines; control outlines |
| `text`, `dim`, `faint` | body, secondary, tertiary text |
| `accent`, `accent_ink`, `accent_soft` | primary buttons, focus, selection; text on accent; selected rows |
| `rec`, `rec_soft`, `rec_line`, `on_rec` | the record button and recording edge; error banner; recording outline; text on the record button |
| `pause`, `ok`, `warn`, `warn_soft`, `err` | paused; healthy and level meters; warnings; warning banner; errors |
| `toggle_off`, `knob` | a switched-off toggle; the toggle knob |
| `you`, `remote_1`..`remote_3` | transcript speaker colours (mic side; remote voices, cycling) |
| `grid`, `shadow` | grid lines and the menu shadow (alpha kept) |

## Style: `ui.style`

`ui.style.*` sets the style switches whatever the theme says, so colours and shape mix freely:
`ui.style.preset` (`none`, `omarchy`), `ui.style.radius` (-1 keeps the theme's, 0..32 px),
`borders`, `bezels`, `grid`, `shadows`, `mono` (`theme`, `on`, `off`, or boolean / text `true` and
`false` aliases for `on` and `off`) and `density` (`theme`,
`compact`, `regular`, `comfortable`, adjusting the base size by -1px, 0px or +1px), and
`font_size` (10..24 px). `font_size` defaults to 14px;
the wordmark and icon scale proportionally from the current 20px wordmark size. Order: the base
theme's `[style]`, then the chosen theme's
(its `preset` first, then its other keys), then `ui.style` (its `preset` first, then each key not
`theme`).

Application icon rendering is configured independently with `ui.icon.shape` (`square`, `rounded`,
`squircle`) and `ui.icon.style` (`flat`, `bigsur`, `glass`). Both default to `theme`: macOS uses a
Big Sur squircle with its soft shadow, while other platforms use a square flat mark. Flat rounded
icons use full bleed; Big Sur and glass styles use the inset body and transparent shadow canvas.
Theme tables can set `style.icon_shape` and `style.icon_style`; explicit `ui.icon.*` values win.

### Presets

A preset is a named set of style keys. It works in `ui.style.preset` and in a theme's
`[style] preset`; keys set beside it, at the same level or later, win over it.

| Preset | radius | borders | bezels | shadows | mono | grid |
|---|---|---|---|---|---|---|
| `none` (default) | theme's | theme's | theme's | theme's | theme's | theme's |
| `omarchy` | 0 (square) | on (1px) | off | off | on | left as is: on |

`omarchy` is a flat, terminal-like frame for Omarchy desktops: square corners, 1px hairlines, no
card frames or shadows, the chrome in the mono font. It does not touch the grid: the
drafting-table grid is on in every built-in theme, so it stays on unless something says
`grid = false` explicitly (a theme's `[style]`, or `ui.style.grid = "off"`).

```toml
[ui]
theme = "omarchy"         # the active Omarchy theme's colours

[ui.style]
preset = "omarchy"        # ... in its flat, mono frame, grid on
```

or, as a theme of its own:

```toml
[ui.themes.term]
base = "omarchy"
[ui.themes.term.style]
preset = "omarchy"
radius = 2                # a key beside the preset wins
```

## Omarchy

`ui.theme = "omarchy"` reads the active Omarchy theme's `colors.toml`. `omarchy-theme-set <name>`
rebuilds `~/.config/omarchy/current/theme/` (a real directory, not a symlink: it copies the
official theme from `$OMARCHY_PATH/themes/<name>`, overlays `~/.config/omarchy/themes/<name>`,
renders the `~/.config/omarchy/themed/*.tpl` templates from that `colors.toml`, then swaps it in)
and writes the theme's name to `~/.config/omarchy/current/theme.name`. The window looks, in order:

1. `ui.omarchy_colors`, when set;
2. `~/.config/omarchy/current/theme/colors.toml` (`$XDG_CONFIG_HOME` honoured);
3. the theme named in `~/.config/omarchy/current/theme.name`:
   `~/.config/omarchy/themes/<name>/colors.toml`, then
   `$OMARCHY_PATH/themes/<name>/colors.toml` (`~/.local/share/omarchy`).

An install with no `current/` directory yet (no theme set since installing) has nothing to
follow: run `omarchy-theme-set <name>` once, or point `ui.omarchy_colors` at a theme's
`colors.toml`. Every `ui.theme_poll` (1s) the window checks those files' times; a theme switch
re-themes it without a restart.

### colors.toml -> tokens

Named keys win; themes that only carry the terminal palette (`color0`..`color15`,
`selection_background`, as upstream's built-in themes do) fill in from it. `mix(a, b, n%)` moves
`a` n% of the way to `b`; `bg` is `background`, `fg` is `foreground`.

| Token | From colors.toml |
|---|---|
| mode | `mode`, else dark when `background` is darker than mid-grey |
| `bg` | `background` (required) |
| `text` | `foreground` (required) |
| `side` | `darker_background`, else `dark_background`, else mix(bg, black, 20%) |
| `surface` | `lighter_background`, else mix(bg, fg, 5%) |
| `raised` | mix(surface, fg, 7%) |
| `line`, `line2`, `toggle_off` | mix(bg, fg, 16%), mix(bg, fg, 26%), mix(bg, fg, 26%) |
| `dim` | `dark_foreground`, else mix(fg, bg, 30%) |
| `faint` | `muted`, else `color8`, else mix(fg, bg, 50%) |
| `accent` | `accent`, else `blue` / `color4` |
| `accent_ink` | `background` |
| `accent_soft` | mix(bg, `selection` / `selection_background`, 40%), else mix(bg, accent, 25%) |
| `rec`, `rec_soft`, `rec_line` | `red` / `color1`; mix(bg, red, 18%); mix(bg, red, 50%) |
| `on_rec` | `bright_foreground`, else white |
| `err` | `bright_red` / `color9`, else red |
| `ok` | `green` / `color2` |
| `pause` | `yellow` / `color3` |
| `warn`, `warn_soft` | `orange`, else yellow; mix(bg, warn, 15%) |
| `you` | `blue` / `color4` |
| `remote_1`, `remote_2`, `remote_3` | orange (else yellow), `cyan` / `color6`, `magenta` / `color5` |
| `knob` | fg in a dark theme, white in a light one |
| `grid` | accent at alpha 0x12 (dark) / 0x0F (light) |
| fonts, style | the base built-in's (dark or light by mode); `ui.style` still applies |

`crates/core/tests/fixtures/omarchy/gruvbox/colors.toml` is the gruvbox fixture the tests map.

## From ctl and MCP

Every key is a config key, so `ctl`, MCP and Settings edit the same file:

```sh
ctl config set ui.theme omarchy
ctl config set ui.style.preset omarchy
ctl config set ui.style.radius 0
ctl config set ui.style.grid off
ctl config set ui.style.grid true           # true/false also mean on/off
ctl config set ui.themes.flat.base light          # one entry of a theme, by its dotted path
ctl config set ui.themes.flat.style.bezels false
ctl config set ui.themes '{"flat": {"base": "light", "style": {"radius": 0}}}'   # the whole table
ctl config get ui.themes.flat.style
ctl ui-state      # theme, theme_mode, theme_error, style (radius, borders, bezels, grid, shadows, mono, fonts)
```

`config generate` writes a commented `[ui.themes.flat]` example at the end of
`config/defaults.toml`; `config/schema.json` types every theme key.

## Screenshots (live check)

On a desktop, with the app running, set each and capture the window:

```sh
ctl config set ui.theme dark
ctl config set ui.theme light
ctl config set ui.themes.flat.base dark
ctl config set ui.themes.flat.style.radius 0
ctl config set ui.themes.flat.style.bezels false
ctl config set ui.themes.flat.style.grid false
ctl config set ui.theme flat
ctl config set ui.omarchy_colors "$PWD/crates/core/tests/fixtures/omarchy/gruvbox/colors.toml"
ctl config set ui.theme omarchy
```
