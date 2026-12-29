# Zenith Windows runtime sources

The Windows installer places this guide under `notices`. The adjacent `windows-binaries.sha256` records every staged DLL and executable. In `runtime`, numbered text files contain original upstream notices. Line 1 of `runtime-notices.sha256` gives the SHA-256 and source URL of `001.txt`, and so on. The Qt attribution files also describe optional components.

## Qt 6.8.3

The Windows build uses the 64-bit MSVC 2022 libraries and deploys Qt Quick, QML modules and plugins using windeployqt. The Qt libraries remain separate from the application.

- [Qt 6.8.3 complete source archive](https://download.qt.io/archive/qt/6.8/6.8.3/single/qt-everywhere-src-6.8.3.tar.xz) and [upstream checksum](https://download.qt.io/archive/qt/6.8/6.8.3/single/qt-everywhere-src-6.8.3.tar.xz.sha256). SHA-256 `cdd3a69967208276bb01af7ace7dba0ba53e679f886a4cbe624225c60fb73f2c`.
- [Qt Base](https://github.com/qt/qtbase/tree/c07c2d5a527a644d36e7853d55132ae38921682f) and [Qt Declarative](https://github.com/qt/qtdeclarative/tree/2ec235a2235a119887683e55787b93f99dc5f12f) at the release revisions.

## Recording and export

Zenith uses the shared Windows GPL build of FFmpeg, with version 3 enabled. The installation includes FFmpeg, ffprobe and their shared libraries. See `FFmpeg-LICENSE.txt`. Run `ffmpeg.exe -buildconf` in the installation directory to inspect the configuration.

- [FFmpeg source at 4811625b5f](https://codeload.github.com/FFmpeg/FFmpeg/tar.gz/4811625b5f4e5aed528aed9225d0ca868a8e6e96).
- [Build scripts and patches](https://codeload.github.com/FFmpeg-Builds/FFmpeg-Builds/tar.gz/5031c6f1082414e53688d39e521849905071070d) for [the pinned win64-gpl-shared release](https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/tag/autobuild-2026-10-31-12-59).

## Playback

The installation uses `libmpv-2.dll` from [the x86_64 development build of 2026-11-11](https://github.com/shinchiro/mpv-winbuild-cmake/releases/tag/20261111). This library includes its own FFmpeg build.

- [mpv source at bcde6b93cc](https://codeload.github.com/mpv-player/mpv/tar.gz/bcde6b93cca4d128d84e1a60d1a6db2cd81c889e) and [Windows build scripts and patches](https://codeload.github.com/shinchiro/mpv-winbuild-cmake/tar.gz/bda10a2816ce9908d419b3f4b564227330457e76).
- [Embedded FFmpeg source at cd4e96eb3](https://codeload.github.com/FFmpeg/FFmpeg/tar.gz/cd4e96eb314630788b7ff2f9820c395788c023e2).
- [libplacebo base revision](https://codeload.github.com/haasn/libplacebo/tar.gz/c2cf6e72daee00cbb8ef089059a5d12c06018cbd). Its embedded version string ends in `-dirty`. The base revision alone cannot identify local changes.

## Release verification

The above links identify upstream projects and recipes. Some recipes pull dependencies from moving branches. Before redistribution, reconcile the actual embedded libraries, exact revisions, modifications, notices and corresponding source with the final binary inventory. Retain the matching source and supply durable download access alongside the binaries.
