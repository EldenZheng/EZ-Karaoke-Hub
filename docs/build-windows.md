# Windows builds

`./build.ps1 -Architecture x64` packages into dist. `./build.ps1 -Architecture x86` packages into dist/x86. Minimum target: Windows 10. The build verifies the architecture of the EXE, loader and helper, checks the helper checksum, and writes build-info.json.

Development prerequisites: Rust i686-pc-windows-gnu target (`rustup target add i686-pc-windows-gnu`) and the x86 MinGW compiler at .tools/mingw-x86/mingw32/bin/gcc.exe. This workspace uses WinLibs GCC 16.2.0, MinGW-w64 UCRT 14.0.0 r3. Archive SHA256: e7579b167bce7f16358874133eac11dc369eb02f1735ec33695d4f5b0da77fda. Source: https://github.com/brechtsanders/winlibs_mingw/releases/tag/16.2.0posix-23.1.3-14.0.0-ucrt-r3

The x86 helper is upstream yt-dlp_x86.exe 2026.10.26, stored as vendor/yt-dlp-x86/yt-dlp.exe. Its checksum and license notices are included. WebView2Loader.dll comes from the pinned Rust WebView2 bindings and matches the build target.

Tests accept EZ_TEST_HOST and EZ_TEST_CHILD environment variables to select a package. Test profiles are isolated. Tests on a 64-bit Windows computer exercise x86 through WOW64; they do not replace a trial on physical 32-bit Windows 10 hardware. Large-media tests use a sparse file beyond 4 GiB and verify streaming lengths and byte ranges.
