# Current native API

Built-ins implement `rencord::Plugin` and register in
`crates/rencord/src/plugins/mod.rs`. Keep stable IDs and settings keys. The
[API specification](api-specification.md) describes future contracts.

| Area | Implemented interface |
|---|---|
| Registration and lifecycle | `Plugin::meta`, `settings`, `requirements`, `start`, `stop`; manager operations `set_enabled`, `restart`, `set_me`, `shutdown` |
| Hooks | `HookMask` selects send, edit, create, update, delete, typing, reply, message menus/actions and presentation hooks. Send and edit stage drafts and preserve the original on cancellation. |
| Events | Declare interests with `event_mask`. Handle `on_event(&EventContext, Event)`. The context exposes settings, account generation, event sequence and an optional borrowed store view. |
| Contextual commands and surfaces | Authorized channel, guild and loaded-message MenuTarget, opaque CommandToken, generic ComposerFooter and MemberListHeader labels/buttons. See [implemented API](implemented-api.md). |
| Collections | StoreView::collection exposes bounded ID pages for authorized guilds, channels, loaded messages, members, roles and relationships. |
| Stores | `events::StoreView` exposes current user, selection and known channel, guild, message, member, role, permission, relationship, presence, voice, read-state, emoji, sticker and account preference data. A missing optional value can mean unavailable or unauthorized. |
| Native UI | `message_header_names`, `composer_label`, `image_tooltip`, `ui_policy` and `message_actions` supply data to egui. Image tooltips accept the first nonempty contribution up to 4,096 bytes for an image the host already renders. |
| Desktop actions | `user_commands` and `run_user_command` operate on host-supplied visible users in member/friend menus. The host handles clipboard text, HTTPS browser navigation and local notification toasts. Execution checks the grant, declared action, account and activation again. |
| Account storage | Declare and obtain `Capability::AccountStorage`. Event hooks can read the current account’s namespace and queue atomic write batches. The native manager can clear that account’s plugin data after confirmation, even after revocation. Each plugin has up to 16 stored accounts, each with 128 entries and 64 KiB serialized data. |
| Background jobs | `EventContext::spawn(TaskRequest)` queues cooperative work and delivers `TaskResult` to `on_task_result`. Jobs share one worker, with at most two pending per plugin and 16 overall. Requests have deadlines and a 16 KiB result limit. |
| Timers | `EventContext::schedule_timer` and `cancel_timer` manage tagged one-shot or repeating timers. Callbacks run through `on_timer`. Four timers per plugin, 64 overall, with a 50 ms to 24 h interval and no missed-interval replay. |
| Diagnostics | The manager shows lifecycle errors, permissions, service errors, hook timings, panic counts, and pending job and timer counts. |

SDK jobs and timers use account and activation generations. Disable, restart,
account changes and grant revocation invalidate work owned by the old scope.
A worker must check its cancellation flag when it performs longer work.
Compiled-in Rust code runs with the application's privileges.

The current desktop action set includes local notification toasts, but does not include OS notifications, filesystem dialogs, audio control or managed network requests. Native interaction tests,
broader UI slots, migration of remaining plugin-specific host paths, and
individual catalog verification are tracked in the
[implementation plan](implementation-plan.md) and [status](implementation-status.md).
