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

## Stateful native module sessions (experimental)
Imported modules now run in a bounded QuickJS session per enabled slot and signed-in account. State survives between message hooks until settings change, the slot is disabled, the account changes or the session fails. Source/settings are persisted; live JavaScript state is not written to disk. Account reset discards the runtime, including listener closures. Modules have no host network, filesystem, process, token, React, DOM, timer, or arbitrary Webpack access.

Supported native subset:
- `start`, `stop`, `onBeforeMessageSend`, `onBeforeMessageEdit`.
- `@api/MessageEvents`: add/remove pre-send and pre-edit listeners.
- `@webpack/common`: only `UserStore.getCurrentUser()`, returning the current user's ID, or null. Other stores are not provided.
- `flux`: MESSAGE_CREATE, MESSAGE_UPDATE, MESSAGE_DELETE; reduced snapshots of messages already delivered to the native account. Delete dispatch contains IDs only. No arbitrary dispatch or history access.
- Existing `@utils/types` and `@api/Settings` imports.
- Promise-based computation that settles within 128 local jobs and a 25 ms deadline per evaluation. External asynchronous operations are unavailable.

The native import slots have a local JS/MJS file picker (while disabled), structural validation and runtime status. Review code before enabling. A failing module leaves the original outgoing message untouched, discards its session and does not retry until settings or enablement change. Validation does not guarantee that runtime code works. Unsupported upstream patches and desktop APIs remain unsupported.

## Selected native store bridge
`@webpack/common` additionally exports ChannelStore, GuildStore, SelectedChannelStore and SelectedGuildStore with bounded access to the actual selected channel/guild only, and UserStore with basic current-user fields. Lookup of other IDs returns undefined. Guild channel snapshots require known VIEW_CHANNEL permission; channels flagged hidden are excluded. No arbitrary message history or hidden channel metadata is exposed. Snapshot refresh precedes message hooks and follows channel selection. Live sessions receive CHANNEL_SELECT on selected context changes; new sessions can read the latest snapshot at start. Store snapshots are unavailable during top-level module evaluation. This is not Discord's full store API.

## Native-only manager and local compilation (current implementation)
The release entry point no longer launches an alternate Discord web client. Older statements about the optional integrated web mode refer to earlier prototypes. All 174 catalog rows are discoverable; only registered native ports are enableable. See the evidence ledger for actual completeness.

The four module slots accept JS/MJS, TS/TSX and explicit JSON bundles while disabled. Oxc 0.161.0 compiles TypeScript locally without Node or source execution. TSX syntax transforms to JavaScript, but React/JSX runtime imports remain unsupported. Compilation is not proof of plugin compatibility. Source and compiled output are each capped at 64 KiB. Bundles are objects with format `rencord-module-bundle-v1`, an `entry` JS/MJS relative path, and `modules` mapping relative JS/MJS paths to source strings; at most 16 modules. Relative module imports resolve only within the provided map; other imports must be allowlisted native modules. No automatic package downloads or filesystem traversal.

Stateful modules now have bounded local `setTimeout`, `setInterval`, `clearTimeout` and `clearInterval`; each session has at most 32 timers with a 50 ms minimum delay. Polling executes at most four due callbacks per pass; repeating timers do not catch up missed ticks. Stop and runtime disposal clear timer state. The native UI schedules the next poll. Promise jobs must settle within the existing bounded evaluation budget; awaiting a future timer inside an outgoing hook is not supported. External I/O and desktop APIs are not exposed. Only enable reviewed trusted code.

`@webpack/common` exports `FluxDispatcher.subscribe(type, callback)` and `unsubscribe(type, callback)` for `MESSAGE_CREATE`, `MESSAGE_UPDATE`, `MESSAGE_DELETE`, and `CHANNEL_SELECT`. Use the same callback reference to unsubscribe. Each session supports up to 32 distinct event and callback pairs. Declarative `flux` handlers run first, followed by a snapshot of dynamic listeners in registration order. Stop clears the subscriptions. Plugin-originated dispatch and `waitFor` are unsupported.
