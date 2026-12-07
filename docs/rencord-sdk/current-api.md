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

The initial desktop action set included local notification toasts. Subsequent checkpoints below add consented filesystem dialogs, a reviewed network provider, generic dialogs, window attention and OS notifications. Audio control and full native interaction tests,
broader UI slots, migration of remaining plugin-specific host paths, and
individual catalog verification are tracked in the
[implementation plan](implementation-plan.md) and [status](implementation-status.md).

## Phase A foundation API

- Descriptor, Version, VersionRange, DependencyVersion, Platform and
  RuntimeState define validated static registration metadata. Optional
  dependencies order selected plugins but never auto-enable them.
- Entry::desired_enabled persists independently from active runtime state.
  Plugin::try_start/try_stop report structured errors; legacy start/stop
  are adapters. Retry is explicit and normal shutdown preserves preferences.
- Plugin::migrate_settings and migrate_storage run on staged data.
  Unknown plugin/setting/root fields are retained; unsupported or invalid
  saved schema stays unregistered and its original data is preserved.
- Settings support global/account scope, bool, text, float, integer,
  select, RGB color and key-chord syntax, visibility/enabled conditions,
  atomic multi-setting writes, revisions and change callbacks. Restart-
  required fields remain pending in the saved snapshot until activation.
  Keybinding dispatch belongs to Phase C, not this validation API.
- ServiceContext (alias of EventContext) supplies activation/account scope,
  settings, phase, optional authorized store and bounded storage/task/timer
  services in on_started, event, scoped settings, user/menu command,
  task-result and timer callbacks. Stop is cleanup-only: no new work can
  be scheduled from stop. Service effects are discarded on callback panic.
- Storage supports staged read/update, get-many, keys, entries, set-many,
  namespace clear and atomic per-account commits with quota and migration
  checks. Cross-service effects are not a distributed transaction; rejected
  persistence prevents related staged timer/task admission and is reported
  in diagnostics.
- export_settings_backup, preview_settings_backup and apply_settings_backup
  support local global-settings-only JSON (256 KiB max), with strict schema,
  plugin and revision validation and explicit confirmation. No enablement,
  grants or per-account data are exported. Native manager source includes
  copy/paste preview and confirmation; file chooser and cloud sync are not
  part of this operation.
- Local Phase A foundation tests pass. Native GUI compilation and UI
  interactions are not yet verified; CI remains manual-only.

## Phase B: expanded authorized store and events

- StoreView adds user/guild/channel/message details, paginated attachment
  metadata and reactions, participant flags, nonexpired typing, activities,
  loaded profiles/badges/public connections, notification preferences, locale,
  configured local preferences, selected draft and unread state.
- ID collections additionally support emojis, stickers, voice participants
  and attachments. Offset pages cap at 100 items; ID pages retain their existing
  bound. All reads are local; no network requests, raw session data, file paths,
  signed attachment URLs, hidden or stale message metadata.
- Profile cache is supplied only by the host; getters validate visible user
  and guild context. Public connection metadata is suppressed in streamer mode.
  Draft reads are limited to the selected authorized channel. Reply references
  require a loaded visible message. No selection or attachment-byte access.
- ConnectionState and events ConnectionChanged, Ready, StoreRefreshed,
  MessageHistoryChanged, ProfileChanged, PermissionsChanged, ThemeChanged
  and VoiceConnectionChanged extend typed subscriptions. Connection state
  is sanitized; lifecycle callbacks do not borrow an arbitrary store.
- Real app source dispatches these events after relevant state changes;
  also covers member chunks/lists, thread/recipient changes, voice moves
  and departures, read/unread changes, settings, and typing expiration.
  Expiration polling runs only while an enabled typing subscriber exists.
- Full native app build and integration verification remain pending. Future
  host services include preference writes, richer actual media state, draft
  selection/shortcuts and effective theme/style APIs. Unsupported or not-yet-
  loaded data remains unavailable rather than fabricated.

### Phase B follow-up
- LocalPreferenceWrite is denied by default. A contextual command may request
  Hour24 or ReducedMotion; the native host displays requester, old and new
  values and requires confirmation. A consumed 60-second approval ticket is
  bound to account, activation, capability, target and previous value. A host
  persistence error reverts the in-memory change. Reduced motion cannot be
  changed while following OS settings. Legacy user commands do not support
  this path. No security/privacy/account-server writes or raw settings RPC.
- StoreView adds thread(), embeds(), own_voice(); all use current visibility
  checks. No signed media URLs, raw media, voice session secrets or tokens.
- ClientPreferencesChanged, OwnMediaStateChanged and DraftChanged are
  subscription-driven frame-coalesced invalidations. Draft fingerprint checks
  only the selected channel and do not persist content. Initial snapshots
  establish baselines; no event on unrelated account switch.
- At this earlier checkpoint scheduled-event data was not retained. The
  scheduled-events section below records subsequent implementation.

### Phase C: typed local commands and draft hooks

- Plugin::local_commands declares up to 32 local commands with a one- or
  two-word path, typed named options, required fields and optional validated
  defaults. Use /rencord PluginId command [subcommand] name=value; double
  quotes support spaces. Unknown or malformed local commands remain local,
  rather than falling through to Discord. Suggestions are bounded to 32.
  Entity arguments resolve only against authorized loaded StoreView data.
- MenuTarget now includes Global, Composer, User, Member, Role, Attachment,
  VoiceParticipant and Profile as well as the existing guild/channel/message
  targets. Native friend/member/voice menus use the new contextual tokens.
  Other new target variants still require their native callsites.
- prepare_send and prepare_edit provide staged typed draft hooks, immutable
  routing/reply/edit context and bounded filename/text/silent transformations.
  Legacy native send hooks are limited at the actual host boundary to safe
  draft fields; routing, nonce, reply and original upload bytes stay host-owned.
  The app checks length and existing send permissions after transformation.
  Canceled/invalid edits retain the original edit draft. MessageClicked is a
  typed, authorized observational event.
- Keyboard shortcut dispatch, grouped menus, local presentation overlays,
  remaining native target callsites and end-to-end UI verification remain open.

### Native surface expansion

- Additional shared surfaces: MessageHover, MessageHeader, MessageAccessory,
  ProfileBadges, RailTop and RailBottom. Message hover buttons use a maximum
  of two available cells, rail controls use up to three compact buttons,
  and profile badges are visibly identified as local. Header and accessory
  rows use the existing measured native layout and scoped action dispatcher.
- surface_layout_revision changes on activation, settings and account
  changes and invalidates cached row measurements; store-driven dynamic
  content is remeasured when visible. Full virtualization/layout regression
  and additional per-row decoration/toolbar variants remain unverified.

### Scheduled events
Compact READY preserves guild_scheduled_events and thread arrays. The Store
retains validated guild-only scheduled event metadata (up to 1024 per guild)
and applies full create/update/delete dispatches. Collection::ScheduledEvents
and StoreView::scheduled_event expose loaded metadata only, requiring visible
guild and any linked channel. Unknown lists are unavailable; attendee identity
and external location are excluded. ScheduledEventsChanged is a guild-level
invalidation; guild loss/unavailability or fresh READY clears stale state.
Subscriber-count delta events invalidate the cached count rather than guessing a value.

### Local message presentation
ServiceContext::annotate_message stages an owned local annotation for a live
authorized message. Up to four staged requests per callback, 32 annotations
per plugin and 256 total; no authoritative message mutation. Host reads
message_annotations after authorization; annotation revisions invalidate
cached chat measurements. Message edits/deletions, disablement and account
changes invalidate relevant overlays. Native rendering identifies local origin.

### Shortcuts and contextual grouping
Plugin::shortcuts registers at most seven Ctrl/Command+Shift+F6..F12
local command bindings. A shortcut cannot have required input arguments;
host shortcuts take precedence and conflicting active plugin bindings are
unavailable. Native dispatch skips focused widgets, dialogs and repeat keys.
MenuGroup defines Copy, Display, General and Tools ordering. All 11
MenuTarget variants have authorized adapter fixtures; actual source menu
callsites include the composer, profile, role list, attachments, global
plugin actions, friend/member/voice and existing guild/channel/message menus.


## Native integration checkpoint (2026-12-07)

Additional implemented SDK contracts include:

- Effective theme and authorized scheduled-event views.
- Local message annotations with lifecycle and authorization invalidation.
- Typed extension widgets (labels, buttons, groups, separators, icons, links,
  toggles, text fields and local badges), with scope- and revision-bound tokens.
- Native composer menu, row decorations and extension surfaces.
- Scoped notices including optional revalidated contextual command actions,
  priority ordering, expiry, dismissal, quotas and rate limiting.
- Host-confirmed file import/export and channel navigation, plus a reviewed
  public GitHub metadata provider. File service returns bounded UTF-8 data,
  never an arbitrary filesystem path. HTTP service is not a generic REST client.
- Demo-only NativeSdkFixture and manager dependency preview.

These additions compile in the real Linux desktop application. See the
[completion checklist](completion-checklist.md) for the precise test evidence
and unclosed acceptance work; the full SDK is not release-certified.

## Native SDK follow-up (953437e)

- Batch enable validates dependency closure and versions, stages persistence
  and worker admission, starts in topological order and rolls back newly
  enabled plugins if startup or commit fails. Batch disable commits desired
  states once, then stops in reverse dependency order and reports cleanup
  errors. Trusted plugin callbacks are not a distributed transaction; mixed
  enable/disable and long-running failure injection remain acceptance work.
- Entry::hook_metrics exposes fixed-size per-hook call/panic/total/max timing
  counters including read-only render and lifecycle callbacks. Manager
  displays them. No unbounded sample collection.
- DraftSelectionView exposes UTF-8 byte ranges only for the authorized
  selected channel and unchanged draft. Account and channel changes clear
  the selection. StoreView::group_member restricts reads to the selected
  authorized group DM.
- ComposerToolbar is a bounded native command menu in the composer frame.
  StyledLabel uses host semantic colors, limited size and strong/monospace
  styles; no unrestricted global style mutation.
- LocalDialog and WindowAttention are separately granted, explicitly
  approved desktop requests. Dialog text is bounded (message 512 bytes,
  text 1024 bytes maximum), rejects control characters and cannot return
  an incompatible result type. Window attention is informational, not a
  claim of OS display. Approval expires in 60 seconds.
- DesktopNotification requires a separately granted, confirmed ordinary
  text request (256 bytes maximum), obeys notification/streamer/DND
  settings and a five-second host rate limit. The shared worker dispatches
  to native platform backends. A backend acceptance is not delivery proof;
  unsupported or failed backends return failure.
- Reviewed GitHub metadata requests accept only the fixed public provider,
  enforce JSON/status/size/deadline rules, reject private or mismatched
  repositories and return the limited typed metadata fields. No ambient
  credentials, redirects or unrestricted REST surface. Offline mock tests
  cover success, failure, response bounds, cancellation and deadline.

Linux build and unit tests pass. Real GUI fixture rendered toolbar and
dialog and dispatched toolbar and text-dialog callbacks. Native OS delivery,
all UI variants, resource stress, release/performance/security quality
gates remain open; see completion-checklist.md.
