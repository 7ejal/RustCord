# Experimental native JavaScript adapter
RustCord preserves its native Rust/egui UI, native voice and Rencord plugins.
On Settings > Rencord Plugins, enable Native JavaScript (experimental), then
paste a locally authored plugin expression. Try this in demo mode first:

    definePlugin({
        name: "Example",
        beforeSend: m => m.content.toUpperCase(),
        beforeEdit: m => m.content.trim()
    })

The hooks take a frozen content-only object. A string replaces content,
false cancels, and true or undefined leaves it unchanged. One script slot is
available. The minimal definePluginSettings helper exposes default values
only, not dynamically rendered settings. This is an independent adapter
inspired by Vencord's definition style, not a drop-in Vencord implementation.
TypeScript imports, React, Webpack patches, Flux, Discord stores, incoming
events, context menus, persistent plugin state, and async functions are not
supported. The separate integrated web mode remains available.

The runtime uses QuickJS via rquickjs (MIT) with no host network, filesystem,
credentials, IPC or module loader, a 16 MiB runtime heap limit, 256 KiB JS
stack limit, 25 ms interrupt deadline and bounded text/source. These limits
are not a security audit or proof of sandbox safety; enable trusted scripts
only. Each outgoing hook gets a fresh runtime. Failures are ignored and the
failing source is skipped until changed or re-enabled. No script or message
content is written to logs by the adapter. Native API and outgoing message
content may be changed by enabled scripts.

Windows artifact: see the branch's Windows prototype GitHub Actions job.
Do not install an unsigned prototype over upstream RustCord. Full Vencord
plugin coverage, live-account behavior, and the upstream license permission
remain unverified. No official Vencord JavaScript assets are bundled here.

## Full Vencord catalog
Settings > Rencord Plugins includes all 174 entries from the verified official Vencord devbuild metadata snapshot (asset 838534036), including core and target-specific plugins. The catalog is searchable and filterable; only exact native Rencord port matches have working toggles. Web candidates are untested and cannot be enabled in native mode. Desktop-specific targets are marked unsupported. This is a static snapshot, not a live plugin marketplace or a claim of native parity.

## Native Vencord translator
Four independently enabled Vencord Import slots under Native Rencord accept trusted local ES modules exporting default definePlugin. The in-memory resolver supports @utils/types and @api/Settings only. Content mutations and cancellation in synchronous onBeforeMessageSend(channelId,message) and onBeforeMessageEdit(channelId,messageId,message) map to actual native hooks, including real IDs as strings. Settings overrides are JSON. Validation checks imports and plugin structure, not all possible runtime behavior. Unsupported lifecycle, patches, stores, UI, network, async and other imports are rejected. Send options and props are intentionally unavailable; the message object only contains content. No third-party plugin source is bundled. For erasable TypeScript, use Node 22.13+ and `node strip-vencord-types.cjs local-plugin.ts > local-plugin.mjs` then paste the resulting module. This is not a general TS/TSX compiler. A failed hook leaves original content untouched and stops retrying until config changes or the slot is toggled. Imported code is opt-in and should be reviewed. There is no claim of arbitrary Vencord plugin compatibility.

## Native expansion
See [VENCORD-NATIVE-COMPATIBILITY.md](VENCORD-NATIVE-COMPATIBILITY.md) for the complete per-entry backlog. The catalog distinguishes native implementations from patch ports, source/API audits and host-specific work. Registered native implementations do not guarantee identical upstream behavior. The web engine remains optional and is not used by native ports.
