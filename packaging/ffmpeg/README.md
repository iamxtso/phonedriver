# Minimal FFmpeg for phonedriver

`phonedriver-video` decodes H.264 with FFmpeg's `libavcodec`, `libavutil`, and
`libavformat` 9.1. The libraries are built from the upstream FFmpeg `release/9.1`
source with only the H.264 decoder and parser enabled, no programs, no network,
and no external libraries. FFmpeg is under the GNU Lesser General Public License
2.1 or later (`COPYING.LGPLv2.1`).

macOS static libraries:

```
./configure --prefix=/path/to/ffmpeg-mac --enable-static --disable-shared \
  --disable-programs --disable-doc --disable-network --disable-autodetect \
  --disable-avdevice --disable-avfilter --disable-swscale --disable-swresample \
  --disable-everything --enable-decoder=h264 --enable-parser=h264 \
  --enable-avcodec --enable-avformat --enable-avutil
make -j8 && make install
```

Windows static libraries (MSVC, from an MSYS2 shell with the Visual Studio
environment loaded):

```
./configure --toolchain=msvc --prefix=C:/path/to/ffmpeg-win \
  --enable-static --disable-shared --disable-programs --disable-doc \
  --disable-network --disable-autodetect --disable-avdevice \
  --disable-avfilter --disable-swscale --disable-swresample \
  --disable-everything --enable-decoder=h264 --enable-parser=h264 \
  --enable-avcodec --enable-avformat --enable-avutil --disable-x86asm \
  --disable-debug --enable-w32threads
make -j8 && make install
```

Point `FFMPEG_DIR` at the prefix. CI builds these minimal libraries for every release target with `.github/scripts/build-ffmpeg.sh` and `.github/scripts/build-ffmpeg-msvc.sh`.
