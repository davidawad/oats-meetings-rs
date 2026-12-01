#!/usr/bin/env bash
# Per-user install from an unpacked Linux tarball (ci/package-linux-aarch64.sh; Omarchy, Asahi Arch):
#   ./install.sh               binary to ~/.local/bin, desktop entry and hicolor icons under ~/.local/share
#   ./install.sh --uninstall   removes exactly those files
# PREFIX overrides ~/.local. No root, no package manager. The desktop entry's Exec is the installed
# binary's absolute path, so launchers that do not put ~/.local/bin on PATH still start it.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
prefix=${PREFIX:-$HOME/.local}
name=oats-meetings-rs
bin="$prefix/bin/$name"
desktop="$prefix/share/applications/$name.desktop"
icons="$prefix/share/icons/hicolor"
refresh() {
  if command -v update-desktop-database > /dev/null; then update-desktop-database -q "$prefix/share/applications" || true; fi
  if command -v gtk-update-icon-cache > /dev/null; then gtk-update-icon-cache -q -t "$icons" || true; fi
}
case "${1:-}" in
  --uninstall)
    rm -f "$bin" "$desktop"
    find "$icons" -path "*/apps/$name.png" -delete 2> /dev/null || true
    refresh
    echo "removed $bin, $desktop and the $name icons"
    exit 0
    ;;
  "") ;;
  *) echo "usage: $0 [--uninstall]" >&2; exit 2 ;;
esac
[ -x "$here/bin/$name" ] || { echo "install.sh: $here/bin/$name missing: run it from the unpacked tarball" >&2; exit 1; }
install -Dm755 "$here/bin/$name" "$bin"
mkdir -p "$(dirname "$desktop")"
sed "s|^Exec=$name|Exec=$bin|" "$here/share/applications/$name.desktop" > "$desktop"
chmod 644 "$desktop"
(cd "$here/share/icons/hicolor" && find . -name "$name.png") | while read -r f; do
  install -Dm644 "$here/share/icons/hicolor/$f" "$icons/$f"
done
refresh
echo "installed $bin and $desktop"
case ":$PATH:" in *":$prefix/bin:"*) ;; *) echo "note: $prefix/bin is not on PATH (the desktop entry works without it)" ;; esac
