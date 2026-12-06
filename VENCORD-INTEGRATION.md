# Integrated Vencord web-mode prototype
Native RustCord, Rencord and all platform packaging remain intact. This mode
uses the existing wry WebView (WebView2 / WebKitGTK / WKWebView). It does not
launch Vesktop or require a separate client. No native account backend, voice
engine or token handoff is started by the web mode. Navigation is restricted;
no native IPC or arbitrary file access is exposed. Web mode uses a separate persistent browser profile; media support is not yet verified. Popups and downloads are intentionally disabled. Desktop-specific
Vencord plugins, web CORS behavior and platform WebKit compatibility are not
guaranteed. This is an experimental browser-mode integration, not native
egui plugin execution.

Run the binary with --vencord or use Settings > Rencord Plugins > Switch to
integrated Vencord. Use the native toolbar button to switch back. Before use,
obtain the exact upstream files Vencord.user.js and browser.css using the
asset IDs in prototype/fetch-vencord-assets.py; place them in vencord-assets
next to the executable or set RUSTCORD_VENCORD_ASSETS to that absolute folder.
The engine verifies both SHA-256 hashes before injection. Do not use a Discord
account for initial tests; unofficial clients can trigger restrictions.

Licensing: upstream RustCord notices and license are preserved. The user
reports maintainer permission, but the exact exception and copyright-holder
scope have not been provided. The public source branch contains original
integration code only; no Vencord assets are checked in or published as part
of a combined binary. Document the GPL-compatible permission and associated
source obligations before distributing a combined release.

## Automatic setup and plugin selection
Open Settings > Plugins > Vencord > Open Vencord Plugins. The app checks verified adjacent files first, otherwise fetches the pinned official assets directly into the per-user config directory. The Vencord Plugins toolbar button opens the upstream plugin manager after Discord is ready. The separate browser profile now retains web login and settings; use Discord web logout for that profile. Native logout does not clear it. Desktop-only plugins, popup-dependent features and browser-incompatible plugins are not guaranteed. No GPL assets are bundled in the portable ZIP.
