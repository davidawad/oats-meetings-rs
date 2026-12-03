# Showcase

Every tab of oats-meetings-rs in the dark, light and gruvbox Omarchy themes. The README's hero image
is [Sessions in gruvbox](showcase/sessions-gruvbox-omarchy.png).

Each shot is the real `MainWindow` drawn offscreen by GPUI's headless renderer
(`showcase_renders_every_tab_to_png` in `crates/ui/src/shots.rs`) at 1100x720 logical pixels, 2x,
over generic sample data: the fictional sessions of `seed_fixtures`, a longer sample standup with
notes, four note templates and a sample ICS calendar. No real meetings, people or accounts. The
speech-model banner a fresh config shows (no model downloaded yet) is hidden, so the tabs read as
they do once a model is in place.

## Reproduce

In a Linux pod with nix (the script builds the pinned nixpkgs closure and sources `ci/nix-env.sh`
itself, renders on Mesa's lavapipe Vulkan driver, then shrinks each PNG with pngquant and oxipng):

```sh
docs/showcase/make-screenshots.sh                  # all 27 shots into docs/showcase/
docs/showcase/make-screenshots.sh sessions         # one tab in every theme
docs/showcase/make-screenshots.sh notes-light      # one tab in one theme
```

Each shot below lists its exact command. Dates are relative to the moment it is rendered, so a
re-render moves them.

## Live, idle

The record strip at rest, the default speech model and the capture inputs.

**Dark (`ui.theme = "dark"`)**: `docs/showcase/make-screenshots.sh live-idle-dark`

![Live, idle, dark](showcase/live-idle-dark.png)

**Light (`ui.theme = "light"`)**: `docs/showcase/make-screenshots.sh live-idle-light`

![Live, idle, light](showcase/live-idle-light.png)

**Gruvbox Omarchy (`ui.theme = "omarchy"` over `crates/core/tests/fixtures/omarchy/gruvbox`, `ui.style.preset = "omarchy"`)**: `docs/showcase/make-screenshots.sh live-idle-gruvbox-omarchy`

![Live, idle, gruvbox-omarchy](showcase/live-idle-gruvbox-omarchy.png)

## Live, recording

A recording 12 minutes in: the clock, both level meters, Pause and Stop, and the live transcript with named speakers.

**Dark (`ui.theme = "dark"`)**: `docs/showcase/make-screenshots.sh live-recording-dark`

![Live, recording, dark](showcase/live-recording-dark.png)

**Light (`ui.theme = "light"`)**: `docs/showcase/make-screenshots.sh live-recording-light`

![Live, recording, light](showcase/live-recording-light.png)

**Gruvbox Omarchy (`ui.theme = "omarchy"` over `crates/core/tests/fixtures/omarchy/gruvbox`, `ui.style.preset = "omarchy"`)**: `docs/showcase/make-screenshots.sh live-recording-gruvbox-omarchy`

![Live, recording, gruvbox-omarchy](showcase/live-recording-gruvbox-omarchy.png)

## Sessions

Sessions grouped by day with tags, length, speaker count, size and transcription state; the selected standup's speakers and transcript.

**Dark (`ui.theme = "dark"`)**: `docs/showcase/make-screenshots.sh sessions-dark`

![Sessions, dark](showcase/sessions-dark.png)

**Light (`ui.theme = "light"`)**: `docs/showcase/make-screenshots.sh sessions-light`

![Sessions, light](showcase/sessions-light.png)

**Gruvbox Omarchy (`ui.theme = "omarchy"` over `crates/core/tests/fixtures/omarchy/gruvbox`, `ui.style.preset = "omarchy"`)**: `docs/showcase/make-screenshots.sh sessions-gruvbox-omarchy`

![Sessions, gruvbox-omarchy](showcase/sessions-gruvbox-omarchy.png)

## Notes

The standup's notes, made from the Standup template, with the template picker and how they were generated.

**Dark (`ui.theme = "dark"`)**: `docs/showcase/make-screenshots.sh notes-dark`

![Notes, dark](showcase/notes-dark.png)

**Light (`ui.theme = "light"`)**: `docs/showcase/make-screenshots.sh notes-light`

![Notes, light](showcase/notes-light.png)

**Gruvbox Omarchy (`ui.theme = "omarchy"` over `crates/core/tests/fixtures/omarchy/gruvbox`, `ui.style.preset = "omarchy"`)**: `docs/showcase/make-screenshots.sh notes-gruvbox-omarchy`

![Notes, gruvbox-omarchy](showcase/notes-gruvbox-omarchy.png)

## Templates

The note templates in `templates.dir`, the selected one's prompt and its required headings.

**Dark (`ui.theme = "dark"`)**: `docs/showcase/make-screenshots.sh templates-dark`

![Templates, dark](showcase/templates-dark.png)

**Light (`ui.theme = "light"`)**: `docs/showcase/make-screenshots.sh templates-light`

![Templates, light](showcase/templates-light.png)

**Gruvbox Omarchy (`ui.theme = "omarchy"` over `crates/core/tests/fixtures/omarchy/gruvbox`, `ui.style.preset = "omarchy"`)**: `docs/showcase/make-screenshots.sh templates-gruvbox-omarchy`

![Templates, gruvbox-omarchy](showcase/templates-gruvbox-omarchy.png)

## Calendar

A month grid from a subscribed ICS feed (a local sample file) plus the recorded sessions, with the feeds panel.

**Dark (`ui.theme = "dark"`)**: `docs/showcase/make-screenshots.sh calendar-dark`

![Calendar, dark](showcase/calendar-dark.png)

**Light (`ui.theme = "light"`)**: `docs/showcase/make-screenshots.sh calendar-light`

![Calendar, light](showcase/calendar-light.png)

**Gruvbox Omarchy (`ui.theme = "omarchy"` over `crates/core/tests/fixtures/omarchy/gruvbox`, `ui.style.preset = "omarchy"`)**: `docs/showcase/make-screenshots.sh calendar-gruvbox-omarchy`

![Calendar, gruvbox-omarchy](showcase/calendar-gruvbox-omarchy.png)

## Models

The on-device speech models with size, word error rate and speed; the default one selected.

**Dark (`ui.theme = "dark"`)**: `docs/showcase/make-screenshots.sh models-dark`

![Models, dark](showcase/models-dark.png)

**Light (`ui.theme = "light"`)**: `docs/showcase/make-screenshots.sh models-light`

![Models, light](showcase/models-light.png)

**Gruvbox Omarchy (`ui.theme = "omarchy"` over `crates/core/tests/fixtures/omarchy/gruvbox`, `ui.style.preset = "omarchy"`)**: `docs/showcase/make-screenshots.sh models-gruvbox-omarchy`

![Models, gruvbox-omarchy](showcase/models-gruvbox-omarchy.png)

## Settings

The searchable settings, generated from the config key table.

**Dark (`ui.theme = "dark"`)**: `docs/showcase/make-screenshots.sh settings-dark`

![Settings, dark](showcase/settings-dark.png)

**Light (`ui.theme = "light"`)**: `docs/showcase/make-screenshots.sh settings-light`

![Settings, light](showcase/settings-light.png)

**Gruvbox Omarchy (`ui.theme = "omarchy"` over `crates/core/tests/fixtures/omarchy/gruvbox`, `ui.style.preset = "omarchy"`)**: `docs/showcase/make-screenshots.sh settings-gruvbox-omarchy`

![Settings, gruvbox-omarchy](showcase/settings-gruvbox-omarchy.png)

## Settings: icon preview

A search for `icon`: the icon rows and the Appearance section's live icon preview with every shape and finish.

**Dark (`ui.theme = "dark"`)**: `docs/showcase/make-screenshots.sh settings-icon-dark`

![Settings: icon preview, dark](showcase/settings-icon-dark.png)

**Light (`ui.theme = "light"`)**: `docs/showcase/make-screenshots.sh settings-icon-light`

![Settings: icon preview, light](showcase/settings-icon-light.png)

**Gruvbox Omarchy (`ui.theme = "omarchy"` over `crates/core/tests/fixtures/omarchy/gruvbox`, `ui.style.preset = "omarchy"`)**: `docs/showcase/make-screenshots.sh settings-icon-gruvbox-omarchy`

![Settings: icon preview, gruvbox-omarchy](showcase/settings-icon-gruvbox-omarchy.png)
