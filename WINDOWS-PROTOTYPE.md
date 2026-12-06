# Windows-only dual-client prototype 0.1.0
Based on RustCord 0.4.45 (upstream 6bb581f7e31b0a60c0bc7c4e27146f929a808aa0).
Original copyright, LICENSE and notices remain intact.
Target: Windows 10/11 x64, MSVC. No Linux/macOS distribution in this prototype.

This is a first-stage launcher, NOT a Vencord port. It can start the native
RustCord executable in demo or normal mode, or start a user-selected independent
Windows companion executable. No Vencord code is copied or bundled, no tokens are
exchanged, and no WebView2 bridge is implemented yet. The launcher waits for
the selected child; it does not enforce a global singleton or control external
process launches. Use demo mode for initial checks. This is not a signed release.

From a Windows Visual Studio developer prompt with Rust installed:
    cargo build --locked --release -p rustcord
    rustc --edition=2021 -O prototype/windows_launcher.rs -o target/release/RustCordLauncher.exe
    target/release/RustCordLauncher.exe --demo
    target/release/RustCordLauncher.exe --companion "C:\path\to\independent-client.exe"

The companion must be independently obtained and installed. The native executable
is portable in this experiment; do not add the upstream uninstaller alongside it
as that would enable the upstream automatic updater.

Next: Windows demo smoke test, independently licensed compatibility host, plugin
inventory and tests, restricted IPC, session isolation, licensing review before
any combined distribution.
