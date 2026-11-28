# Room terminals: comparison and deployment

Reviewed against official documentation on 6 November 2026.

KaraFun Business staff create rooms in a dashboard, sign into the playback app, and select the room assigned to the device. This is persistent room assignment, rather than asking every customer to establish a new connection. Source: https://business.karafun.com/helpcenter/app_441.html

KaraFun Box provides dashboard session scheduling, starting, changing session duration, and cancellation. KaraFun Business also supports dedicated room passwords and out-of-session modes including a blocked app with muted audio. Sources:
- https://business.karafun.com/box/features/session-management.html
- https://business.karafun.com/helpcenter/room-management_433.html

Browser remotes are an optional customer interface: a QR code opens controls on a phone, while the room device remains the karaoke player. Source: https://business.karafun.com/helpcenter/app_443.html

This app uses a local host rather than a cloud account. Staff assign the child PC a room connection once; the child remembers it, reconnects automatically and opens its native TV player. The host enforces activation, time extensions and deactivation. Expiry preserves this project's requested behavior: lock controls immediately, finish the playing song, then stop without starting another. A host-visible room staff code protects normal exit and reassignment.

The local connection address is still a URL internally because the Rust host and child communicate over HTTP. A URL does not require an external browser; the EXEs embed WebView2. Room credentials are not hardware-bound and HTTP does not prevent network interception, so this remains a trusted-LAN deployment.

App-level controls do not prevent someone with an unrestricted Windows account from using Task Manager, changing files, starting another program or rebooting. Microsoft's restricted user experience can allow only a configured set of apps and apply AppLocker rules. Windows single-app Assigned Access has different app-type requirements; do not assume any arbitrary Rust EXE can be selected in the simple kiosk wizard. Windows edition and deployment configuration need checking on venue PCs. No Windows policies were changed by this project.

Source: https://learn.microsoft.com/en-us/windows/configuration/assigned-access/
