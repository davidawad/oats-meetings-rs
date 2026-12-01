# Packaging

Icon: `assets/icon/AppIcon.png` (1024px) and `AppIcon.svg` are the blueprint "icon A" (David, 2026-10-30;
the upstream OpenOats icon is gone). Committed `assets/icon/hicolor/` holds sips-made Linux PNGs. `ci/icons.sh`
verifies the PNG sha256 and derives hicolor PNGs, the macOS iconset inputs and a Windows `.ico` into
`assets/icon/derived/` (gitignored).

    bin/pod-run git@gitlab.com:davidawad/oats-meetings-rs.git <ref> bash ci/icons.sh
    bin/pod-run git@gitlab.com:davidawad/oats-meetings-rs.git <ref> bash ci/package-linux.sh

## Linux
`ci/package-linux.sh` builds a release binary and produces a `.deb` (dpkg-deb) and an AppImage
(appimagetool) in `dist/`. The desktop file is `packaging/linux/oats-meetings-rs.desktop` with
`Icon=oats-meetings-rs`; hicolor icons install to `/usr/share/icons/hicolor/<N>x<N>/apps/`.

### Linux aarch64 tarball (Omarchy, Asahi Arch; dot-4uzgol.124)
`ci/package-linux-aarch64.sh` cross-builds `aarch64-unknown-linux-gnu` in an amd64 pod (no arm64 pod
needed) with nixpkgs' aarch64 cross gcc and aarch64 GUI libs from nixos-24.05, so the binary needs
glibc 2.39 at most (the script fails if it needs newer). It writes
`dist/oats-meetings-rs-<ver>-linux-aarch64.tar.gz` (+ `.sha256`) holding `bin/oats-meetings-rs`,
`share/applications`, `share/icons/hicolor` and `install.sh`, and prints its proof: `file` (ARM aarch64
ELF on `/lib/ld-linux-aarch64.so.1`), the NEEDED libs (libxcb, libxkbcommon(-x11), libfreetype,
libstdc++; wayland and fontconfig are dlopened), the newest GLIBC symbol and `--version` under
qemu-aarch64. sherpa-onnx links its static aarch64 prebuilt, so parakeet and whisper both ship.

    bin/pod-run git@gitlab.com:davidawad/oats-meetings-rs.git <ref> bash ci/package-linux-aarch64.sh

Install (per user, no root): `tar xf oats-meetings-rs-<ver>-linux-aarch64.tar.gz && cd oats-meetings-rs-<ver>-linux-aarch64 && ./install.sh`
puts the binary in `~/.local/bin`, the desktop entry (Exec = that absolute path) in
`~/.local/share/applications` and the icons in `~/.local/share/icons/hicolor`; `PREFIX` overrides
`~/.local` and `./install.sh --uninstall` removes them. `tests/linux_install.rs` tests it.

## macOS (proof waits for dot-4uzgol.15)
`packaging/macos/make-app.sh <binary> <outdir>` assembles `Oats Meetings.app` from
`Info.plist.in` (`CFBundleIconFile` = `AppIcon`), builds `AppIcon.icns` with `iconutil -c icns`,
and round-trips it with `iconutil -c iconset`, then ad-hoc signs it via `sign.sh`: dylibs first, then
the bundle with `-r='designated => identifier "<CFBundleIdentifier>"'` (no cdhash, so TCC grants
survive rebuilds), checks `codesign -dr -` and runs `codesign --verify --strict`. No Keychain or
certificates. Needs a Mac; `tests/macos_signing.rs` exercises `sign.sh` on Linux with a stub codesign.

## Windows
Not built here. A GPUI Windows binary needs the MSVC target and the Windows SDK, which does not
cross-build from a Linux pod (`CROSS_TARGET=x86_64-pc-windows-msvc` only type-checks). Plan: build
natively on a Windows host, embed `oats-meetings-rs.ico` as the exe resource (`winresource` build
script), and package an `.msi` with WiX (`wix build`) referencing the same `.ico` for the
Start Menu shortcut. The `.ico` is already derived and tested by `ci/icons.sh`.

## Signing (notes only; no keys in this repo)
- macOS: Developer ID Application cert, `codesign --options runtime --timestamp`, then
  `xcrun notarytool submit --wait` and `stapler staple`. Microphone use needs
  `NSMicrophoneUsageDescription` (present) and the audio-input entitlement.
- Windows: Authenticode via `signtool sign /fd sha256 /tr <timestamp-url> /td sha256` with an
  OV/EV cert, or Azure Trusted Signing.
- Linux: `.deb` repos sign the repo metadata (`gpg`/`reprepro`), AppImage supports an embedded
  `--sign` GPG signature. Keys come from Infisical at release time, never from the repo.

## Releasing (staged, nothing here publishes)
1. `ci/release.sh` (dry run) prints the next semver (from conventional commits) and its notes;
   `ci/release.sh --apply` bumps `Cargo.toml` and the `oats-*` entries in `Cargo.lock`, prepends
   `CHANGELOG.md`, commits `chore(release): vX` and tags `vX` locally. `ci/release-test.sh` tests it.
2. Build the macOS binary in a pod (`bin/pod-remote-build`), with `libsherpa-onnx-c-api.dylib` and
   `libonnxruntime.dylib` beside it (`make-app.sh` refuses without them), then `make-app.sh`, then
   `ditto -c -k --keepParent "Oats Meetings.app" Oats-Meetings-X-arm64.zip`.
   Linux arm64: `ci/package-linux-aarch64.sh` in an amd64 pod; attach
   `oats-meetings-rs-X-linux-aarch64.tar.gz` and its `.sha256` to the same release.
3. `ci/make-cask.sh X <zip> <download base url> <homepage>` prints the Homebrew cask for the tap
   (`Casks/oats-meetings.rb`): `brew install --cask davidawad/tap/oats-meetings`.
4. Publishing (GitHub release, tap commit) is a deliberate step (bead dot-g07x9). The licence is GPL-3.0-or-later
   (LICENSE). `publish = false` only keeps the crates off crates.io. The app is ad-hoc signed, not notarized, so the
   cask strips the quarantine flag after install; notarizing needs an Apple Developer ID.
