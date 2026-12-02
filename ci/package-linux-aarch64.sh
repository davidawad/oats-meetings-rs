#!/usr/bin/env bash
# Linux aarch64 release tarball (Omarchy, Asahi Arch), cross-built in an amd64 pod (dot-4uzgol.124).
# bin/pod-run <repo> <ref> bash ci/package-linux-aarch64.sh   -> dist/oats-meetings-rs-<ver>-linux-aarch64.tar.gz
# Toolchain: nixpkgs' aarch64 cross gcc (pkgsCross.aarch64-multiplatform) as linker and C/C++ compiler;
# the GUI's system libs (wayland, xkbcommon, x11/xcb, fontconfig, freetype) are nixpkgs' aarch64-linux
# builds, substituted from the binary cache (nothing is built natively as aarch64), and so is alsa-lib:
# rodio's session playback (dot-4uzgol.149) links libasound through alsa-sys (dot-4uzgol.158). Both come from
# nixos-24.05 (glibc 2.39), not the repo's unstable pin: unstable's glibc 2.44 re-versions libm symbols
# (sinh@GLIBC_2.44), which a distro one glibc behind (Arch Linux ARM, Asahi) cannot load.
# sherpa-onnx's build.rs fetches its own linux-aarch64 static prebuilt, as on x86_64. The binary is
# then pointed at the system loader (/lib/ld-linux-aarch64.so.1) with no nix rpath, so it loads the
# host's libraries by soname. Proof printed at the end: `file`, NEEDED libs, newest GLIBC symbol and
# `--version` under qemu-aarch64.
set -euo pipefail
NIXPKGS=github:NixOS/nixpkgs/3ec636362e1816bc2f0888fa0fa2c69f1bc9e504
# nixos-24.05 head (the branch is frozen): glibc 2.39, gcc 13. GLIBC_FLOOR is checked on the result.
TARGET_NIXPKGS=github:NixOS/nixpkgs/b134951a4c9f3c995fd7be05f3243f8ecd65d798
GLIBC_FLOOR=2.39
nixf=(--extra-experimental-features "nix-command flakes")
target=aarch64-unknown-linux-gnu
tenv=${target//-/_}
TENV=$(tr '[:lower:]' '[:upper:]' <<< "$tenv")
nixp() { nix "${nixf[@]}" build --no-link --print-out-paths "$NIXPKGS#$1"; }
nixt() { nix "${nixf[@]}" build --no-link --print-out-paths "$TARGET_NIXPKGS#$1"; }
export PATH=/usr/local/cargo/bin:$PATH

# Host tools (x86_64) and the cross compiler.
cross=$(nixt "pkgsCross.aarch64-multiplatform.stdenv.cc^out")
for p in cmake pkg-config patchelf file; do PATH="$(nixp "$p^out")/bin:$PATH"; done
export PATH="$cross/bin:$PATH"
cc=$target-gcc
command -v "$cc" > /dev/null || { echo "package-linux-aarch64: $cc not in $cross/bin" >&2; exit 1; }

# Target libraries: aarch64-linux outputs plus their closure (pkg-config walks Requires: into -dev outputs).
pkgs=(alsa-lib libxkbcommon wayland xorg.libxcb xorg.libX11 xorg.libXau xorg.libXdmcp xorg.xorgproto fontconfig freetype zlib bzip2 libpng brotli expat)
roots=""
for p in "${pkgs[@]}"; do
  roots="$roots $(nixt "legacyPackages.aarch64-linux.$p" | tr '\n' ' ')"
  # Not every package splits a .dev output.
  roots="$roots $(nixt "legacyPackages.aarch64-linux.$p.dev" 2> /dev/null | tr '\n' ' ' || true)"
done
pc=""; rflags=""
# shellcheck disable=SC2086
for out in $(nix "${nixf[@]}" path-info -r $roots | sort -u); do
  # The cross gcc brings its own aarch64 glibc and libgcc: never a second copy from the closure.
  case "$out" in *-glibc-*|*-gcc-*|*-libgcc*) continue ;; esac
  [ -d "$out/lib/pkgconfig" ] && pc="$pc:$out/lib/pkgconfig"
  [ -d "$out/share/pkgconfig" ] && pc="$pc:$out/share/pkgconfig"
  [ -d "$out/lib" ] && rflags="$rflags -L native=$out/lib"
done
export "PKG_CONFIG_PATH_$tenv=${pc#:}" "PKG_CONFIG_ALLOW_CROSS=1"
export "CARGO_TARGET_${TENV}_LINKER=$cc" "CARGO_TARGET_${TENV}_RUSTFLAGS=${rflags# }"
export "CC_$tenv=$cc" "CXX_$tenv=$target-g++" "AR_$tenv=$target-ar"
# whisper.cpp: no -march=native for a cross build. bindgen parses whisper.h with the host libclang,
# which needs the target's libc headers.
export GGML_NATIVE=OFF
glibc_dev=$("$cc" -print-file-name=include | head -1)
sysinc=$(echo | "$cc" -E -Wp,-v - 2>&1 | sed -n 's/^ \(\/nix\/store\/.*glibc.*-dev\/include\)$/\1/p' | head -1)
export "BINDGEN_EXTRA_CLANG_ARGS_$tenv=--target=$target -isystem $sysinc -isystem $glibc_dev"
for d in /usr/lib/llvm-*/lib; do
  if ls "$d"/libclang-*.so* > /dev/null 2>&1; then export LIBCLANG_PATH="$d"; fi
done

rustup target add "$target"
set -x
cargo build --release --target "$target" -p oats-meetings-rs ${LOCKED:+--locked}
built=target/$target/release/oats-meetings-rs

# --- tarball: bin/, share/ (desktop entry, hicolor icons) and the per-user installer.
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
bash ci/icons.sh
stem="oats-meetings-rs-$ver-linux-aarch64"
stage=$(mktemp -d)/$stem
install -Dm755 "$built" "$stage/bin/oats-meetings-rs"
patchelf --set-interpreter /lib/ld-linux-aarch64.so.1 --remove-rpath "$stage/bin/oats-meetings-rs"
"$target-strip" "$stage/bin/oats-meetings-rs"
install -Dm644 packaging/linux/oats-meetings-rs.desktop "$stage/share/applications/oats-meetings-rs.desktop"
mkdir -p "$stage/share/icons" && cp -r assets/icon/derived/hicolor "$stage/share/icons/hicolor"
install -Dm755 packaging/linux/install.sh "$stage/install.sh"
mkdir -p dist
tarball="dist/$stem.tar.gz"
tar -C "$(dirname "$stage")" --owner=0 --group=0 -czf "$tarball" "$stem"

# --- proof: an aarch64 ELF on the system loader, its dynamic deps, and the newest glibc it asks for.
set +x
b="$stage/bin/oats-meetings-rs"
file "$b"
file -L "$b" | grep -q 'ARM aarch64' || { echo "package-linux-aarch64: not an aarch64 ELF" >&2; exit 1; }
[ "$(patchelf --print-interpreter "$b")" = /lib/ld-linux-aarch64.so.1 ]
[ -z "$(patchelf --print-rpath "$b")" ]
echo "NEEDED:"; patchelf --print-needed "$b" | sed 's/^/  /'
newest=$("$target-objdump" -T "$b" | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1)
echo "newest GLIBC symbol: $newest (floor GLIBC_$GLIBC_FLOOR)"
[ "$(printf '%s\n' "$newest" "GLIBC_$GLIBC_FLOOR" | sort -V | tail -1)" = "GLIBC_$GLIBC_FLOOR" ] \
  || { echo "package-linux-aarch64: needs $newest, newer than GLIBC_$GLIBC_FLOOR" >&2; exit 1; }
# Run it: qemu-user through the target pin's loader and libs (the pod has no /lib/ld-linux-aarch64.so.1).
qemu=$(nixp "qemu-user^out")
libs=$(nixt "legacyPackages.aarch64-linux.stdenv.cc.cc.lib")/lib
for p in glibc alsa-lib libxkbcommon xorg.libxcb xorg.libXau xorg.libXdmcp freetype zlib bzip2 libpng brotli; do
  libs="$libs:$(nixt "legacyPackages.aarch64-linux.$p^out")/lib"
done
run=$("$qemu/bin/qemu-aarch64" "$(nixt "legacyPackages.aarch64-linux.glibc^out")/lib/ld-linux-aarch64.so.1" \
  --library-path "$libs" "$b" --headless --version)
echo "qemu-aarch64: $run"
grep -qx "oats-meetings-rs $ver" <<< "$run"
tar -tzf "$tarball" | grep -E "/(bin/oats-meetings-rs|install.sh|share/applications/oats-meetings-rs.desktop|share/icons/hicolor/256x256/apps/oats-meetings-rs.png)$"
(cd dist && sha256sum "$stem.tar.gz" > "$stem.tar.gz.sha256" && cat "$stem.tar.gz.sha256")
