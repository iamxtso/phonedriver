#!/usr/bin/env bash
set -euo pipefail

version=9.1
sha256=1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433

root="${FFMPEG_ROOT:-${RUNNER_TEMP:-/tmp}/ffmpeg}"
root="$(cygpath -u "$root")"
prefix="$root/prefix"
winprefix="$(cygpath -m "$prefix")"
env_file="$(cygpath -u "${GITHUB_ENV:-/dev/null}" 2>/dev/null || echo /dev/null)"
if [ -f "$prefix/lib/avcodec.lib" ] && [ -f "$prefix/lib/avformat.lib" ] && [ -f "$prefix/lib/avutil.lib" ]; then
  printf 'FFMPEG_DIR=%s\n' "$winprefix" >> "$env_file"
  echo "ffmpeg: using $winprefix"
  exit 0
fi

mkdir -p "$root"
cd "$root"
if [ ! -f "ffmpeg-$version.tar.xz" ]; then
  curl -fsSL "https://ffmpeg.org/releases/ffmpeg-$version.tar.xz" -o "ffmpeg-$version.tar.xz"
fi
echo "$sha256  ffmpeg-$version.tar.xz" | sha256sum -c - >/dev/null
rm -rf "ffmpeg-$version" build "$prefix"
tar -xJf "ffmpeg-$version.tar.xz"
mkdir build
cd build

run() {
  if ! "$@" >"$root/build.log" 2>&1; then
    tail -80 "$root/build.log" >&2
    exit 1
  fi
}

run "../ffmpeg-$version/configure" \
  --toolchain=msvc \
  "--prefix=$winprefix" \
  --enable-static --disable-shared \
  --disable-programs --disable-doc --disable-network --disable-autodetect \
  --disable-avdevice --disable-avfilter --disable-swscale --disable-swresample \
  --disable-everything \
  --enable-decoder=h264 --enable-parser=h264 \
  --enable-avcodec --enable-avformat --enable-avutil \
  --disable-x86asm --disable-debug --enable-w32threads
run make -j"$(nproc)"
run make install
printf 'FFMPEG_DIR=%s\n' "$winprefix" >> "$env_file"
if [ -d "/c/Program Files/LLVM/bin" ]; then
  printf 'LIBCLANG_PATH=C:\\Program Files\\LLVM\\bin\n' >> "$env_file"
fi
echo "ffmpeg: built $winprefix"
