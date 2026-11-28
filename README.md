# Selebriti Karaoke Hub

Rust Windows desktop host and child apps with independent karaoke rooms. Packages: `dist` is x64; `dist/x86` is 32-bit Windows 10. Each includes its matching WebView2Loader.dll and YouTube helper. Keep components from the same package together. Microsoft WebView2 Runtime is required. Responsive red/white screens use the Selebriti logo. Local videos and YouTube links share each room's queue. Both apps use the installed WebView2 engine inside native windows; an external browser is not required.

## Start

1. Run **dist/EZ Karaoke Hub.exe**, keeping WebView2Loader.dll beside it. Windows needs Microsoft Edge WebView2 Runtime.
2. Open **Library & YouTube settings**. Select a music folder on this PC or an accessible server share such as `\\FILESERVER\Karaoke`. Refresh the library after adding files.
3. Create a room in the host console. Enter its session minutes and click **Activate**.
4. Copy **dist/EZ Karaoke Child.exe** and **dist/WebView2Loader.dll** to each Windows room PC. The PC also needs Microsoft Edge WebView2 Runtime. Staff run the Child EXE, paste its room connection once, and connect. Future launches reconnect automatically to that room, retrying while the host is offline. Customers do not enter links or logins.
5. The child opens its player automatically. On a second monitor it starts fullscreen; on a single monitor it starts minimized so customers can select songs. Use **TV player** to bring it forward. Choose songs in **Local songs** or **YouTube**, then press **Start singing**. The queue stays at the side; drag songs or use the up/down buttons to reorder them.

The child uses a compact top bar and source buttons, with a large search field. Tap **⌨** to open its built-in touch keyboard; touching a text field also opens it on touchscreens. The keyboard supports letters, numbers, symbols, backspace, clear and form submission, including staff-code entry. Hide it to give the song list more space.

The TV player displays the video without app header/footer information. Use **Fullscreen** in the child controls to change its display mode. Local video can also be double-clicked while the session is active. YouTube's own embedded-player overlays are controlled by YouTube.

On the host, rooms appear as compact rounded cards. **Search rooms** and **All rooms / Active / Inactive** filter them. **••• → Rename** changes a room's name immediately, persists it, and updates its child without changing the room connection, queue or timer. Cards stay at their compact size. **Connection & staff code** replaces the controls inside only the opened card. **••• → Delete** asks for confirmation and requires the room to be inactive; its old connection becomes invalid.

Keep the entire **tools** folder beside the host EXE. It contains yt-dlp and its license notices. Children do not need that folder. Browser access remains optional for phones/tablets; it is not required for the Windows desktop workflow.

## Staff access and customer safeguards

Each room has an eight-digit **Staff access code**, visible in that room's expandable section on the host dashboard. It is not included in child state responses and is not saved on the child PC. In the child, **Staff access** authorizes closing the app/player, changing the room connection, or toggling app fullscreen. The host checks the code, limiting repeated attempts to one every two seconds. Room codes survive host restarts.

Closing the child or TV window normally opens the staff dialog instead of terminating playback. Once paired, navigation is restricted to the assigned room screen, external popups are rejected, and WebView developer tools, context menus and browser accelerator keys are disabled. A disconnected child disables customer controls; its player pauses after a failed request (four-second request timeout). Normal reconnection restores access according to the host's current timer, not the child's clock.

These are app safeguards, not Windows lockdown. An unrestricted Windows account can still use Task Manager, run other programs, or access local connection files. For public unattended terminals, use a dedicated restricted Windows account and an appropriate Windows kiosk/restricted-app policy. This build does not change Windows settings. If the host is offline, in-app staff authorization is unavailable; staff with Windows access can still end the process. The LAN connection is HTTP and room connections remain bearer credentials, so deploy on a trusted private network.

The host manages configuration, room activation, time extensions and deactivation. Each child manages its own songs, queue order, play/pause, restart, skip, volume, YouTube captions and player refresh. Singer-name entry is removed. **Skip** immediately advances to the next queued song without a confirmation dialog; repeat clicks are blocked while that request is pending. Each room has a separate queue and one active player. The host dashboard has no song queue.

## Language and help

The globe button switches **ID / EN**; Indonesian is the default. The preference is saved on that device. Host, child, library settings, pairing screen and touch keyboard use the selected language. Song titles and user-entered room names are preserved.

**Call help / Panggil staf** works even when the room is inactive. It shows a highlighted Help request on that room's host card until staff select **Mark handled / Sudah ditangani**. Repeated requests do not accumulate; the pending flag survives a host restart. A working host connection is required.

## Session expiry

- When time expires, child controls lock immediately on the server. On its next refresh, the child shows a clear **Your session has ended / Waktu sesi habis** popup with **Call help** and **Got it**. It explains whether the final song is still playing. Acknowledging the popup does not unlock controls and does not reopen it on every poll. Adding time closes it automatically.
- The TV player rolls the remaining session time along its top edge, clear of lyrics: for 30 seconds at the ten-minute mark, then continuously during the last five minutes (red in the final minute). After expiry it announces the last song while that song finishes. Adding time removes it. The rest of the TV video remains unobstructed.
- A playing song finishes; playback then stops without starting the next queued song. Manual host deactivation is distinguished from timer expiry and keeps the Inactive banner.
- A paused song is stopped when the expired room next contacts the server.
- **Add time** unlocks the room again. **Deactivate** stops the current song immediately on the next player update.
- Closing the host stops the server. Players pause when their next request fails. While any room is in session or finishing its last song, closing the host window first asks for confirmation (ID/EN, **No** by default).

## YouTube

Pasted YouTube links (or 11-character video IDs) automatically look up the title through YouTube oEmbed when available. Supplied titles take priority. Lookup shares the search concurrency/rate limit and bounded cache; offline, busy or unavailable lookups fall back to “YouTube karaoke.” Paste into the link dialog or paste a video link while not typing in a field.

YouTube links use the official embedded player without a search API key. They are not downloaded. Restrictions, ads, availability and browser autoplay rules still apply.

In-app title/artist search uses the bundled **yt-dlp** helper on the host. **No Google API key is needed.** This replaces the previous Data API search. Existing saved API keys are ignored and removed on the next settings save.

Search returns titles, channels and thumbnails, with 12 results per page (up to 10 pages). Results are cached for five minutes; only one uncached search runs at a time across all rooms, with a two-second request interval and a 30-second process timeout. The helper fetches metadata only, without video downloads or browser cookies. YouTube can still rate-limit or change its site; this is not guaranteed unlimited access. If searches stop working, the host can update the helper using `./tools/yt-dlp.exe -U` from the packaged app folder. Playback continues to use the YouTube embedded player.

## Storage and recovery

`%LOCALAPPDATA%\EZ Karaoke Hub\settings.json` stores host settings. Each `room-<id>.json` stores that room's timer deadline, queue, current song, position, volume, audio/caption preferences and pending Help request. Writes replace files atomically. Playback position is checkpointed about every five seconds. After restarting, recovered songs are paused. Deadlines remain absolute: restarting does not grant extra time.

## Audio and old-app controls

**Audio channel** selects Original stereo, Left or Right for local videos. Left/Right sends the selected channel to both speakers. This can select music-only audio when the file puts vocals and accompaniment on separate channels. It is not vocal separation: ordinary mixed audio still contains vocals, and additional embedded audio tracks/stems are not selected by this control. YouTube audio cannot be processed through this local channel selector.

The old app's drag reorder, remove, play/pause, volume, skip, stage opening/fullscreen, refresh player, captions and automatic pasted-link titles are available in the child. **Refresh player** rebuilds the player while retaining the room queue, playback position and fullscreen window. **CC** requests captions where YouTube provides them; caption module behavior can change and does not remove lyrics burned into a video.

The old external-browser extension and browser chooser are replaced by the in-app YouTube listing and native WebView2 windows. They are not shipped as compatible extensions. The native player automatically chooses a second monitor; the old manual monitor-coordinate setup is not ported. Use windowed mode to move the player to the desired display, then fullscreen it. Physical display placement and live YouTube caption availability need a venue check.

## Running hosts

Run one host server for a set of rooms. A per-profile file lock rejects a second host process even on another port, preventing conflicting saves. Multiple local host-console pages may view that same server; administration from a second computer is not implemented. Independent servers can run with separate Windows profiles/data directories and different ports, but their rooms are separate and do not synchronize.

## Supported files and remaining limits

- Local MP4 (H.264/AAC recommended), M4V and WebM, including subfolders and accessible server shares. Lyrics must be present in the video. Codec support depends on the browser/WebView2.
- No MP3+CDG/ZIP renderer, UltraStar/LRC lyrics, key/tempo shifting, singer rotation, recording or billing integration yet.
- Room links are bearer access links: anyone with a room's link can control that room while it is active. They are not bound to an individual device. Staff codes protect normal desktop exit/setup; they do not authenticate every customer request. Use a trusted private LAN; there are no individual customer accounts or TLS.
- Allow private-network access through Windows Firewall. Wi-Fi client isolation can prevent connections. With multiple adapters/VPNs, replace an incorrectly inferred address with the host's actual LAN address.
- Layouts use fluid percentages, grid/flex and breakpoints with minimum readable text/touch sizes; not every unit is a percentage. The child UI has been rendered and tested at 1440, 1024 and 390 pixels wide. Real child-app local playback, timer expiry and automatic reconnection are tested. Embedded YouTube playback and the physical TV/monitor arrangement still need checks at the venue.

## Build and checks

Run `./build.ps1 -Architecture x64` for `dist`, or `./build.ps1 -Architecture x86` for `dist/x86`. Node is only needed for tests, not at runtime. `start.cmd` starts the desktop host. `--music PATH` selects a folder; `--port 8080` chooses a port; `--headless` runs the server without a desktop window. Open `/host` on localhost for administration.

Checks: `cargo test`, `node --check web/app.js`, `node --check web/screen.js`, `node tests/smoke.mjs`, and `node tests/rooms.mjs`. Room tests cover independent queues, persistence, host-only configuration, expiry locks, finishing without advancing, extensions and immediate deactivation. `node tests/youtube-live.mjs` performs online search, cache and pagination checks without a key. `node tests/child-desktop.mjs` uses a short MP4 in `.tools/media-qa` to test the actual Child EXE, native player and expiry behavior with isolated profiles. `--child --connect ROOM_URL --audience` supports launching a paired desktop client and player directly; the named Child EXE selects child mode automatically.

`tests/expiry-ui.cjs` checks immediate skip and duplicate-click protection, real server expiry, ID/EN popup text, help requests, dismiss/reopen behavior, time-extension dismissal, paused/recovered expiry, manual inactivity, staff-dialog deferral and popup layout at desktop/phone sizes.

`tests/ticker-ui.cjs` checks the TV time-left ticker: hidden with time to spare, rolling ID/EN countdown in the last five minutes, urgent final minute, last-song notice after real expiry, and removal on extension or deactivation (about 70 seconds).

`tests/features-ui.cjs` checks ID/EN switching, independent compact cards, three-dot rename/delete, Help and acknowledgement, drag reordering, settings, real local player reload, actual rendered Web Audio channel outputs and mocked YouTube caption integration.

`tests/child-ui.cjs` checks responsive layout, search and queue actions, staff-code rejection/rate limiting, expiry, network-loss locking and recovery. It uses Node 22+ and Playwright installed under `.tools/ui-check` with headless Edge. These test-only tools are not shipped. See `docs/child-ui-preview.png` for the rendered desktop view and `docs/room-terminals.md` for the comparison with commercial room systems and Windows kiosk boundaries.

## Connections and memory

A saved room URL is an address/credential, not an accumulating allocation. The server retains room state and the library while running; open child/player windows use memory and send periodic state requests. Closing those windows releases their process resources. A room address can remain valid without any child window being connected.

The library map is shared by reference across rooms instead of copied for every request. Queues are capped at 200 songs per room, YouTube search caches at 50 responses, and one search subprocess runs at a time. Polling does not overlap when a previous request is still running. The player reuses a single local video element and YouTube player; the touch keyboard reuses one panel. Host room cards update in place.

`tests/resource-soak.cjs` runs a two-minute repeated-use check with eight rooms and 120 library entries, recording Rust-host private memory, UI JavaScript heap, DOM/listener counts and server threads in `docs/resource-soak.json`. This short check covers the host and headless Edge UI, not native media-engine memory, live YouTube decoding or an overnight session. It cannot prove the absence of all memory leaks.

## Common karaoke formats

- **MP3+CDG / MP3+G:** paired audio (`.mp3`) and synchronized graphics/lyrics (`.cdg`), often combined in a ZIP. [PowerKaraoke format reference](https://docs.powerkaraoke.com/books/common-pages/page/supported-file-types).
- **MP4:** video with audio and visible lyrics. Supported now by this app.
- **UltraStar TXT:** text containing song metadata, lyrics, timing and pitch notes, plus separate audio and optional video. Community sites such as [USDB](https://usdb.animux.de/) provide song definitions; a TXT alone is not a complete playable song. See [UltraStar song documentation](https://github.com/UltraStar-Deluxe/Play/wiki/Songs).
- **KAR/MID:** MIDI karaoke, another format supported by some karaoke software. Not currently supported here.

Free community contributions and open song formats do not necessarily include freely licensed audio. This app currently plays video files; it does not render UltraStar or CDG song packages.
