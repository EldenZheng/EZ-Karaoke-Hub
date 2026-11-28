# Karaoke feature assessment — current build

Updated 7 November 2026. This is a lightweight Rust room system with desktop host/child windows, local video playback and YouTube. The products reviewed do not establish one universal “best” architecture or a mandatory feature list for all karaoke software.

## Room architecture

The current app uses one LAN host to own room time, configuration and saved queues. Each room PC runs its assigned native Child EXE with an embedded WebView2 interface and a separate player window. The operator configures rooms on the local host. Optional browser access uses the same server; it is not required for desktop operation.

KaraFun Business also assigns an app to a room created in an operator dashboard. Its guest remote opens in a phone browser. That supports the general room/controller split, but it does not mean KaraFun uses this app's local Rust-server design. [Room assignment](https://business.karafun.com/helpcenter/app_441.html), [browser remote](https://business.karafun.com/helpcenter/app_443.html).

For this project's priorities—lightweight Windows clients, local/server files, offline local playback and timed rooms—the LAN-host design is a reasonable fit. It has no distributed host synchronization, billing, commercial catalog or Windows kiosk enforcement. An overnight venue trial and physical TV checks remain necessary before treating it as production-ready.

## Migration from D:\EZ-Karoke-Red

| Old capability | Current implementation |
| --- | --- |
| Separate stage and fullscreen | Native child player, automatic second-monitor selection, show/fullscreen controls |
| Drag queue order and remove | Drag reorder plus touch/keyboard arrow buttons; revision checks prevent stale moves |
| Play/pause, skip, volume | Child transport controls; restart added |
| Refresh player | Rebuilds the player document, retaining room queue, position and player lease |
| YouTube captions | CC toggle using the old app's caption-module calls; depends on available captions and YouTube behavior |
| Pasted-link title retrieval | Bounded oEmbed lookup, supplied-title priority, cached results and fallback when unavailable |
| Paste a link outside the input | Queues the recognized video while the room is active |
| Browser extension queue mode | Replaced by built-in yt-dlp search/listings and paste-link entry; old extension is not compatible |
| Browser choice and manual monitor coordinates | Native WebView2 replaces browser launching; automatic display selection/window movement replaces setup. Manual coordinate configuration is not ported |

## Current scope

Implemented: mixed local/YouTube queues, separate per-room players, persisted queues and deadlines, drag/arrow ordering, host activation/extension/deactivation, finish-current-song expiry, host-only settings, room rename/delete, pending Help requests, ID/EN controls, touch keyboard, staff-gated desktop exit/setup, local left/right channel selection.

Missing: CDG/MP3+G/ZIP and UltraStar renderers, pitch/tempo DSP, vocal stem separation, alternate embedded audio-track selection, singer rotation/history, recording, mic mixing, billing and multi-host synchronization. The local channel selector can select an instrumental channel already present in a file; it cannot remove vocals from mixed audio.

The official YouTube player exposes transport and volume controls but does not provide raw audio for this app's local audio processing. Some videos block embedding and live caption behavior needs a venue check. [YouTube IFrame API](https://developers.google.com/youtube/iframe_api_reference).

## Validation

Backend checks cover room isolation, persistence, Help lifecycle, deletion, profile locking and expiry. Headless Edge checks cover responsive ID/EN UI, drag reorder, real local-video refresh and rendered Web Audio channel outputs. The native Child EXE is tested with an isolated profile for actual MP4 playback, channel switching, expiry and reconnection. YouTube search/title tests contact the live service; caption integration is mocked and does not prove live captions for every video. The short resource soak is bounded repeat-use evidence, not proof that no memory leak can ever occur.
