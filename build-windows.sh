#!/bin/sh
# Builds the Windows installer on Linux. Needs: rustup with the version below and its target
# x86_64-pc-windows-gnu, and the packages mingw-w64, nsis and p7zip-full.
# Result: target/windows/Scart-Setup.exe
set -e
RUST=1.100.1
cd "$(dirname "$0")"
MPV=mpv-dev-x86_64-20261108-git-55d3feb45c.7z
SUM=7c147cb7ceaba717414e782ef4398de728f679db6e86daaa8aeb175670cb7994
out=target/windows
mkdir -p "$out/files/novulkan" "$out/mpv"
[ -f "$out/$MPV" ] || curl -fsSL --retry 4 -o "$out/$MPV" "https://sourceforge.net/projects/mpv-player-windows/files/libmpv/$MPV/download"
echo "$SUM  $out/$MPV" | sha256sum -c -
7z e -y -o"$out/mpv" "$out/$MPV" libmpv-2.dll > /dev/null
# From Rust 1.101 on, thread-local storage is addressed in a way that ld from binutils 2.42 gets wrong: it adds the load address to plain
# offsets, and Scart crashes as soon as Windows loads it. Move on only when the check below stays quiet.
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc cargo "+$RUST" build --release --locked --target x86_64-pc-windows-gnu "$@"
if x86_64-w64-mingw32-objdump -p target/x86_64-pc-windows-gnu/release/scart.exe | grep -q HIGHLOW; then
  echo "The linker wrote broken relocations, scart.exe would crash on Windows." >&2
  exit 1
fi
x86_64-w64-mingw32-gcc -shared -s -O2 -static -o "$out/files/novulkan/vulkan-1.dll" windows/novulkan.c
cp target/x86_64-pc-windows-gnu/release/scart.exe "$out/mpv/libmpv-2.dll" "$out/files/"
cat windows/NOTICE.txt LICENSE | sed 's/$/\r/' > "$out/files/LICENSES.txt"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
makensis -V2 -DVERSION="$version" -DFILES="$PWD/$out/files" -DOUT="$PWD/$out/Scart-Setup.exe" windows/setup.nsi
ls -l "$out/Scart-Setup.exe"
