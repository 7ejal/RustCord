# Optional Vencord companion — prototype

RustCord retains the original native client, Rencord, Linux, Windows and macOS
builds. An optional settings section under Rencord Plugins launches an
independently installed Vesktop application. Install it from
https://github.com/Vencord/Vesktop/releases, then use Switch to Vesktop or select
its executable manually. On macOS use the conventional Applications location
or select the executable inside the application bundle. On Linux an executable
AppImage is also selectable; Flatpak installations may not be discoverable.

CLI: rustcord --vencord [absolute executable path]
Without this flag, normal native startup is unchanged.

This is an external-client handoff, NOT direct loading of Vencord JavaScript
in egui. Compatibility is that of the separately installed Vesktop version.
Vesktop manages its own login and settings. RustCord does not transfer tokens
or copy or bundle any GPL Vencord code. Switching from settings requests native
client shutdown after successful process creation; a brief overlap is possible.
An existing external client may already be running. No global singleton is
claimed. Only select an executable you trust. Discord may restrict unofficial
clients. Upstream attribution and license remain in place.

Prototype CI artifacts are not signed releases. The upstream updater remains
unchanged; Windows prototype artifacts are portable and do not include the
upstream uninstaller. Do not use these artifacts as an in-place upgrade of an
upstream installation. Combined distribution or tighter code integration
requires a license compatibility review.
