#!/usr/bin/env bash
set -euo pipefail

target=${1:?usage: build-ffmpeg.sh <rust-target-triple>}
version=9.1
sha256=1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433

case "$target" in
  aarch64-apple-darwin | x86_64-apple-darwin | x86_64-unknown-linux-gnu | aarch64-unknown-linux-gnu) ;;
  *)
    echo "build-ffmpeg: unsupported target $target" >&2
    exit 1
    ;;
esac

root="${FFMPEG_ROOT:-${RUNNER_TEMP:-/tmp}/ffmpeg}"
prefix="$root/prefix"
env_file="${GITHUB_ENV:-/dev/null}"
if [ -f "$prefix/lib/libavcodec.a" ] && [ -f "$prefix/lib/libavformat.a" ] && [ -f "$prefix/lib/libavutil.a" ]; then
  printf 'FFMPEG_DIR=%s\n' "$prefix" >> "$env_file"
  echo "ffmpeg: using $prefix"
  exit 0
fi

mkdir -p "$root"
cd "$root"
if [ ! -f "ffmpeg-$version.tar.xz" ]; then
  curl -fsSL "https://ffmpeg.org/releases/ffmpeg-$version.tar.xz" -o "ffmpeg-$version.tar.xz"
fi
if command -v sha256sum >/dev/null 2>&1; then
  echo "$sha256  ffmpeg-$version.tar.xz" | sha256sum -c - >/dev/null
else
  echo "$sha256  ffmpeg-$version.tar.xz" | shasum -a 256 -c - >/dev/null
fi
rm -rf "ffmpeg-$version" build "$prefix"
tar -xJf "ffmpeg-$version.tar.xz"
mkdir build
cd build

flags=(
  "--prefix=$prefix"
  --enable-static --disable-shared
  --disable-programs --disable-doc --disable-network --disable-autodetect
  --disable-avdevice --disable-avfilter --disable-swscale --disable-swresample
  --disable-everything
  --enable-decoder=h264 --enable-parser=h264
  --enable-avcodec --enable-avformat --enable-avutil
  --disable-x86asm --disable-debug
)
if [ "$target" = x86_64-apple-darwin ] && [ "$(uname -m)" != x86_64 ]; then
  flags+=(
    --arch=x86_64 --target-os=darwin --enable-cross-compile
    "--cc=clang -arch x86_64"
    "--extra-cflags=-arch x86_64"
    "--extra-ldflags=-arch x86_64"
  )
elif [ "$target" = aarch64-apple-darwin ] && [ "$(uname -m)" != arm64 ]; then
  flags+=(
    --arch=arm64 --target-os=darwin --enable-cross-compile
    "--cc=clang -arch arm64"
    "--extra-cflags=-arch arm64"
    "--extra-ldflags=-arch arm64"
  )
fi

run() {
  if ! "$@" >"$root/build.log" 2>&1; then
    tail -80 "$root/build.log" >&2
    exit 1
  fi
}

run "../ffmpeg-$version/configure" "${flags[@]}"
jobs=$(nproc 2>/dev/null || sysctl -n hw.ncpu)
run make -j"$jobs"
run make install
printf 'FFMPEG_DIR=%s\n' "$prefix" >> "$env_file"
echo "ffmpeg: built $prefix for $target"
