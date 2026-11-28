# Validation — 7 November 2026

Packages: `dist` contains x64; `dist/x86` contains Windows 10 x86. Each includes Host and Child EXEs, its matching WebView2Loader.dll, and its matching yt-dlp helper. Host and Child select their role by filename. See build-info.json for the current executable hashes.

The build checks PE machine architecture (0x8664 for x64, 0x14c for x86) for EXE, loader and helper, and verifies the helper's upstream checksum. Build hashes are in each package's build-info.json. The x86 EXE imports Windows system libraries and WebView2Loader.dll; no extra MinGW runtime DLL is required.

32-bit validation on 64-bit Windows through WOW64: backend smoke/rooms, media streaming and ranges beyond 4 GiB, live yt-dlp search/cache/pagination and title lookup, actual Child EXE local playback/audio switching/expiry/reconnection passed. The native x86 Host/audience playback check, expiry-popup UI checks, and x64 Host with x86 Child playback/expiry/reconnection also passed. Physical 32-bit Windows 10 hardware has not been tested. Install Microsoft WebView2 Runtime on the destination computer.

Expiry/skip update: backend room checks, responsive child UI checks, actual Child EXE playback/expiry/reconnection, and tests/expiry-ui.cjs pass. The new focused check covers real server expiry, one-time ID/EN popup with Help, saved queue/current-song preservation, extension dismissal, inactive versus expired state, staff-dialog deferral and immediate skip with duplicate-click protection. Previews: expiry-ui-preview.png and expiry-phone-preview.png.

Earlier feature validation (the resource soak below predates the expiry-popup change):

- Rust unit tests (5).
- Backend smoke and room integration checks: persistence, stale queue revisions, room isolation, Help lifecycle, deletion, single-profile host lock, captions/audio state, expiry and deactivation.
- Headless Edge UI at 1440, 1024 and 390 pixels: translated labels, independent fixed-size room cards, three-dot menus, help flags, queue drag, white header, touch keyboard and settings.
- Actual Child EXE with isolated Windows profiles: real MP4 playback, left-channel switching without a player error, expiry finishing the current song, remaining queue preservation and automatic reconnection.
- Real local player reload preserves position, queue and player lease. OfflineAudioContext rendering verifies stereo, left/right duplication and mono behavior.
- Live yt-dlp search/cache/pagination and YouTube oEmbed title lookup/cache using a publicly embeddable fixture. Videos that refuse oEmbed can fall back to the default title.
- Mocked YouTube caption-module integration. This does not prove live caption availability or embedded playback for every song.
- Two-minute repeated-use check: 8 rooms, 120 library songs, 458 rounds; Rust private memory 4.46 → 5.93 MiB, handles 216 throughout, child JS heap 1.82 → 1.98 MiB, listeners 283 throughout. Results: resource-soak.json.

Limits: the short resource check excludes native WebView2 media decoding, live YouTube playback and overnight operation. Physical TV placement and live captions require a venue check. No production room profiles or operating-system kiosk policies were changed.

## YouTube startup correction

Replaced cue followed immediately by play with loadVideoById for playing songs, retaining cue for paused songs. A CUED event honors play requested while loading. Late YouTube readiness no longer resets a local song, and successful YouTube playback clears an earlier error.

Validation: tests/youtube-startup.cjs simulates delayed cue completion and source transitions. tests/youtube-desktop.mjs passed with both x64 and x86 native Host/audience executables: a local clip ended, the live YouTube API demo M7lc1UVf-VE started and advanced without pause/resume, and skip returned to local playback. tests/features-ui.cjs and tests/expiry-ui.cjs also passed. This verifies the tested video/network, not availability of every YouTube video. Embedded ads and internet dependence remain unchanged.
