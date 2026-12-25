# Minimal FFmpeg for phonedriver

`phonedriver-video` decodes H.264 with FFmpeg's `libavcodec`, `libavutil`, and
`libavformat` 9.1. The libraries are built from the upstream FFmpeg `release/9.1`
source with only the H.264 decoder and parser enabled, no programs, no network,
and no external libraries. FFmpeg is under the GNU Lesser General Public License
2.1 or later (`COPYING.LGPLv2.1`). The Windows build also needs
`libwinpthread-1.dll` from mingw-w64 (`COPYING.winpthread`).

macOS static libraries:

```
./configure --prefix=/path/to/ffmpeg-mac --enable-static --disable-shared \
  --disable-programs --disable-doc --disable-network --disable-autodetect \
  --disable-avdevice --disable-avfilter --disable-swscale --disable-swresample \
  --disable-everything --enable-decoder=h264 --enable-parser=h264 \
  --enable-avcodec --enable-avformat --enable-avutil
make -j8 && make install
```

Windows shared libraries (cross-compiled with mingw-w64):

```
./configure --prefix=/path/to/ffmpeg-win --cross-prefix=x86_64-w64-mingw32- \
  --arch=x86_64 --target-os=mingw32 --enable-cross-compile \
  --enable-shared --disable-static --disable-programs --disable-doc \
  --disable-network --disable-autodetect --disable-avdevice --disable-avfilter \
  --disable-swscale --disable-swresample --disable-everything \
  --enable-decoder=h264 --enable-parser=h264 --enable-avcodec \
  --enable-avformat --enable-avutil --disable-debug --enable-stripping \
  --disable-x86asm --disable-pthreads --enable-w32threads
make -j8 && make install
```

Point `FFMPEG_DIR` at the prefix. The Windows release package also carries
`avcodec-63.dll`, `avformat-63.dll`, `avutil-61.dll`, and `libwinpthread-1.dll`
beside `phonedriver.exe`.
