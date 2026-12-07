# Native SDK v1 target contracts

**Design target, not a claim that these proposed interfaces compile today.** For upstream shared operations and direct-patch hook families see [shared API reference](shared-api-reference.md) and [direct patch reference](direct-patch-reference.md).
Actual current interfaces are in current-api.md and implemented-api.md.
Existing public names should remain compatible until an explicit migration.
Use Rust types and host-owned data, never Webpack/React shims. These are
semantic contracts: exact Rust names may change before the first stable
SDK version. The ID labels refer to vencord-api-matrix.md.

## 1. Registry, dependencies and lifecycle (SDK-01)

A descriptor provides a stable ID, display metadata, category/tags,
plugin version, supported SDK API range, schema version, required and
optional dependencies, conflicts, supported platforms, default state,
declared hooks, events and capabilities. Validate uniqueness, identifier
syntax, compatible version ranges, duplicate keys and default values at
registration. Store stable IDs in config; never persist vector indices.
Use semver only when introducing real version contracts, not fake versions.

Separate desired enabled preference from runtime status. Runtime states:
Disabled, Starting, Running, Stopping, Failed and Quarantined. Disabled
plugins allocate no background work. Start in deterministic topological
order, stop in reverse; detect missing/cyclic/conflicting dependencies
before side effects. Optional absent dependencies do not block startup.
Reject dependent disable or preview a user-approved cascading disable.
Failed start rolls back only newly started prerequisites, preserves
previous state, reports the causal error. Panic quarantine cleans
resources once and stops dependents. Retry is explicit. Account transitions
stop old-account resources before creating new scoped services. A per-plugin
activation generation and account generation invalidate all old handles.

Proposed shape:
    PluginDescriptor { id, version, sdk_range, schema_version, requirements,
                       capabilities, hook_mask, event_mask, category, platforms }
    LifecycleContext { account, scope, settings, services }
    start(&mut self, cx: &LifecycleContext) -> Result<(), PluginError>
    stop(&mut self, cx: &LifecycleContext) -> Result<(), PluginError>

Retain existing Plugin::start/stop and Rencord APIs through a compatibility
adapter; do not break existing native plugins in a single speculative rewrite.

## 2. Reactive settings and persistence (SDK-02, SDK-15, SDK-24)

Schema fields: stable key, type (bool, bounded integer/float, text, enum,
color, keybinding, optional structured value), label/help, default,
validator, global or account scope, optional visible/enabled condition,
restart-required flag. Reject malformed schema and invalid saved values.
No free-form code in user settings. Conditions are evaluated against the
current typed snapshot. Defaults must be valid and deterministic.

    SettingsChange { key, old_value, new_value, scope, revision }
    on_settings_changed(&mut self, cx: &LifecycleContext, changes: &[SettingsChange])
    migrate_settings(from_version, to_version, staged_values) -> Result<Values, Error>

Batch updates: validate all, stage, atomically persist, publish one revision,
then notify running plugin exactly once. Reentrant writes must queue for a
later transaction, not recursively call callbacks. A failed save changes
neither revision nor running values. A failing migration preserves previous
bytes and reports an error; newer unknown fields survive old versions.
Callback panic is quarantined after commit, not a silent rollback of already
persisted changes. Reset removes only known values; preserve future keys.
Account setting lookups must never fall through to another account.

Storage is JSON-safe, plugin/account namespaced. Existing limits: 16 accounts,
128 keys and 64 KiB per account; keys at most 64 characters. Target read/list,
get-many, set-many, delete-many, compare-and-update, clear namespace and
schema migration. Batch changes commit together or not at all. User
cleanup works with a disabled or revoked plugin. No direct filesystem paths
or credential values. Storage service results include explicit failure.
Backup/restore: preview scope and changes; validate version, size and keys;
never export authentication, grants, logs or another user's account data
implicitly. Import must not silently enable new capabilities. Optional cloud
sync needs a separate privacy, authorization and conflict-resolution design.

## 3. Commands and context targets (SDK-03, SDK-04)

One shared command identity: (plugin stable ID, command ID). Target types
include Global, Composer, Guild, Channel, Message, User, Member, Role,
Attachment, Reaction and VoiceParticipant with relevant enclosing IDs.
Global targets carry no Discord entity. Every target is issued by the host
and resolved against current authorized data; stale or foreign tokens fail.

Command definitions contain title/description, supported targets, options,
capability requirements, visibility conditions and execution mode.
Argument types: bounded text/integer/number/bool, enum choice, authorized
user/channel/role selection. Required/default semantics and nested
subcommands are validated at registration. Autocomplete is bounded,
cancellable, uses local authorized data, cannot trigger actions. Keyboard
shortcuts use host focus and accessibility policies; show conflicts and
allow opt-out. Local slash commands appear separately from real Discord
application commands and are never silently submitted to the Discord API.

    CommandSpec { id, label, description, targets, arguments, capabilities }
    CommandInvocation { token, typed_args }
    CommandResult = Noop | LocalText | HostAction | DeferredResult | Error

A click/submit verifies account, activation, target, required grants,
descriptor and argument types again. Denied/stale commands do nothing.
Host action submission is not proof of server success; normal result
callbacks report success/failure. Tokens must never be transferable across
plugins or targets. Keep local execution distinct from network mutations.

Context menu contributions: stable ID, group/anchor, label, approved icon,
tooltip, enabled state, submenu or check/radio where applicable. Deterministic
placement and limits; avoid empty separators and duplicate IDs. Host retains
built-in permission-critical controls and actual menu ownership. No unrestricted
mutation of native menu trees. User-facing delete/hide actions must identify
their local vs server scope. Existing MessageAction for local retained-message
cleanup needs a dedicated authorized local presentation path.

## 4. Message hooks and local updater (SDK-05, SDK-19)

Pre-send/edit contexts include channel, original draft, message ID for edit,
reply reference, available upload metadata and host-validated options.
Keep send/edit staging transactional: successful stages may transform the
working draft; cancel preserves original input; panic drops that stage.
Host validates final channel, sender, message limits and permission before
queueing. Plugins may not alter credentials, impersonate sender, claim paid
capability, or manufacture hidden data. Click hooks receive only a typed
visible message and input intent (button/modifiers), not raw UI state.

If a future asynchronous preparation hook is needed, use the managed
task context, explicit timeout and an immutable snapshot. Resume only if
the same draft revision/target is still valid. No indefinite UI stalls.

MessageUpdater equivalent is a local display overlay and invalidation
service, not a mutable fake server store. Presentation changes may include
local annotation, decoration, accessibility text and approved rendering
flags. Original authoritative message remains intact. Clear overlays on
disable/account change/revision invalidation. Retained deleted content stays
outside general StoreView and may be cleaned locally by its owning plugin.

## 5. Native surfaces and shared widgets (SDK-06–SDK-12, SDK-23)

Use a general typed Surface with a host-issued target and immutable
RenderContext. Each plugin contributes a bounded list of WidgetSpec
values; the host owns egui, layout, accessibility, theme, input and action
dispatch. Current SurfaceItem Label/Button is the starting point.

    WidgetSpec = Label | Icon | Badge | Button | Toggle | Group | Separator
                 | Link | BoundedTextField
    RenderContext { scope, surface, authorized_store, theme, available_width,
                    focus, motion_preference, revision }
    Contribution { stable_id, placement, widget, optional_command }
    DialogSpec { title, body, fields, confirm_command, cancel_behavior }

Widget inputs are bounded and schema-validated; no arbitrary HTML, native
widget pointers, callbacks with app mutability, remote code or arbitrary
image loaders. Icons come from a reviewed host set or bundled assets.
External media requires a separately approved service and host policy.
All custom badges use distinct local identity, never mimic staff/Nitro.
A text field keeps local edit state in the host, keyed by plugin/surface/
target/ID, and only commits validated values. Toggles and links route through
commands. Tooltip text and accessible labels are mandatory for icon-only
buttons. Dialogs show explicit origin and cannot obscure critical host
security prompts.

Surface inventory and real integration requirements:

| Native slot | Vencord equivalent | Host source area | Required behavior |
|---|---|---|---|
| Composer toolbar/footer | ChatButtons | ui/chat.rs, compose_tools.rs | Draft/selection-aware, main and thread contexts, no send on render |
| Message hover toolbar | MessagePopover | ui/chat.rs hover_toolbar_ui | Visible target, stable layout, click-only actions |
| Message header inline | MessageDecorations | ui/chat.rs | Name adjacent decoration; same measure/paint contract |
| Message body/footer | MessageAccessories | ui/chat.rs, embeds.rs | Bounded height, virtualized list measurement, invalidation |
| Message reactions/attachments | Additional native hook | ui/chat.rs, reactions.rs, embeds.rs | Existing visible metadata, no forged reactions |
| Member row and list header | MemberListDecorators | ui/members.rs | Guild visibility; inline decoration without row-height jitter |
| Friend/DM/group row | MemberListDecorators | ui/friends.rs, sidebar.rs, group_dm.rs | Known relationship/recipient context |
| User profile badges/actions | Badges | ui/profile.rs, badges.rs | Authorized visible profile, local distinct badge |
| Server rail top/bottom | ServerList | ui/sidebar.rs | Stable placement, no fake server |
| Channel/folder/DM sidebar | Additional native hook | ui/sidebar.rs | Authorized visible targets; stable order |
| Voice panel/participant | Additional native hook | voice_call.rs, ui/call.rs, voice_menu.rs | Current visible call state; no audio capture/recording service |
| Search/forum/settings/status | Additional native hook | ui/search.rs, forum.rs, settings.rs | Scoped read-only render data and typed commands |
| Notices and notifications | Notices/Notifications | app.rs, ui/mod.rs | Bounded host queue and dismissal |

All surfaces obey disabled/default no-op behavior. Bound initial contribution
count (8/plugin, 16/surface), text size (256 bytes), nested groups and layout
cost. For large virtualized lists, cache by relevant revisions; do not clone
whole stores or allocate per-row tasks. Invalidate on setting/theme/store
changes. Native UI tests must exercise measurement, focus, accessibility,
disable cleanup, permission revocation and account switching.

## 6. Notices, notifications, styling and themes (SDK-13, SDK-14, SDK-16, SDK-17)

NoticeSpec: stable key, plain text, severity, optional action token,
dismiss policy, lifetime. Queue only from mutable scoped callbacks, not
render. Deduplicate by plugin/key, bound queue (proposed 32), expire,
dismiss by owner, clear on scope change. No blocking prompts that impersonate
the host. Actions revalidate tokens at click.

NotificationSpec: title/body, severity, local toast or OS channel, optional
click action, timeout, privacy class. Require LocalNotification for toast,
separate DesktopNotification and OS authorization for OS delivery.
Respect focus, reduced-motion/accessibility, streamer/privacy settings and
quiet preferences. Suppress sensitive message previews by default. Bound
rate and history; no background messages after disable. User may clear
history. Native backend returns Unsupported when the OS lacks the facility.

ThemeView: resolved semantic colors, typography, density, contrast and
motion. ThemeChanged event with revision. Plugin style overrides apply
only to plugin-owned widget IDs, never globally modify application styles
or security indicators. Theme import is existing host functionality, not
a capability to inject arbitrary CSS/HTML. Scoped styles disappear on stop.
No arbitrary DOM or CSS API is required for native SDK parity.

## 7. Services and capabilities (SDK-18, SDK-21, SDK-22, SDK-25)

Use typed requests issued through a scoped service context and async result
callbacks. Keep platform and Discord I/O in app/backend, not in plugin
crate. Each request has plugin, account generation, activation, capability,
target and request ID; validate on admission and before side effects.
On scope change cancel pending work and discard late results. A successful
queue operation is distinct from completion.

| Service | Capability and boundary |
|---|---|
| Clipboard text | Existing ClipboardWrite; validated bounded text, explicit user click |
| Open link | Existing ExternalBrowser; validated HTTPS URL, user click and normal host link policy |
| Local toast | Existing LocalNotification; bounded text and rate |
| OS notification | Proposed DesktopNotification; separate grant and OS permission |
| File import/export | Proposed UserFileImport/UserFileExport; host chooser, bounded size/type, opaque handle, no arbitrary path access, explicit overwrite confirmation |
| Plugin data | Existing AccountStorage; atomic scoped namespace |
| Read preferences | Typed authorized subset, no credentials or tokens |
| Change preferences | Proposed narrow PreferenceWrite, normal host validation, explicit intent |
| Navigation | Typed known visible channel/profile targets, host revalidation |
| External HTTPS | Proposed ExternalHttp; reviewed provider allowlist, exact destination and purpose, no Discord auth headers, no ambient cookie jar, bounded response/timeout/redirects, deny private/local endpoints, explicit consent for content sent |
| Discord actions | Individual typed capabilities where needed, use existing host workflows and normal permissions; no raw authenticated REST proxy |
| Window/dialog | Native host-mediated UI, no arbitrary process, shell, OS control or unrestricted file access |

Existing worker: lazy shared thread, 16 total pending jobs, 2/plugin,
30-second maximum deadline, 16 KiB result; cancellation cooperative.
Timers: 64 overall, 4/plugin, 50 ms–24 h delay, eight callbacks per poll,
no catch-up burst. Target service context usable from start, event,
settings, command, task result and timer, with atomic effects staged until
successful hook return. Avoid exposing arbitrary synchronous Rust as a
sandboxed service: trusted plugins may still block their worker.
Document each request's allowed phase, quota, result type, cancellation,
unsupported-platform and permission failure. Platform-independent
fixtures validate effect requests before actual OS integration.

## 8. Store/events and diagnostics (SDK-20, SDK-26)

See store-event-reference.md for domain coverage and field authorization.
Events are post-mutation typed invalidations, except explicitly pre-action
hooks. Include account generation and sequence. Deliver in deterministic
dependency order, interested running plugins only. No unrestricted gateway
JSON, authentication state or user settings protobuf. Query current store
through a borrowed view; never hand out mutable Discord models. Avoid
network side effects during render or read-only queries.

Diagnostics expose lifecycle state/reason, per-hook calls/total/max and
bounded percentile sampling, task/timer counts, queue rejection, service
failures, grant state and SDK version. Do not imply exact per-plugin RAM
attribution in a shared Rust process. Show aggregate RSS/CPU and tracked
SDK-owned allocation counts separately. Exclude sensitive content and
credentials from logs. Bulk manager operations preview dependencies,
conflicts, permissions and restart requirements; fail atomically or report
individual failures with no silent permission escalation.
