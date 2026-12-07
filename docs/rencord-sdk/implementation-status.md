# Implementation evidence

## Foundation — server validation
Baseline source: 65780ebb; original RustCord: 6bb581f.
Environment: isolated main-server worktree, Linux, Rust 1.98.1, two build jobs.

- Registry: unique built-in IDs, indexed lookup, original registration order retained.
- Settings: validate type, enum, range, finite numbers and text size; invalid stored
  values use schema defaults; unknown saved plugin/settings data is preserved.
- Persistence: atomic same-directory tempfile replacement; corrupted config is
  preserved and writes refused; failed settings write rolls back runtime values.
- Lifecycle: explicit restart, account generation and stop/start on identity
  changes, best-effort panic cleanup and shutdown. Compiled plugins are trusted.
- UI: display config/update errors and a restart control; app-level verification
  is pending. Uploads are supplied to pre-send hooks before queue consumption.
- New dedicated SDK CI: three platform library jobs and Windows app build/tests.
- Tests: baseline Rencord 51; current Rencord 64, Discord 57, all passed.
  Clippy completed with six existing-style warnings; git diff --check passed.
  Local full app build unavailable due to missing GTK/WebKitGTK/ALSA dev packages.

This is a foundation, not the complete SDK. Dependency graph, subscriptions,
authorized store views, general native UI slots, permissions, managed async,
storage, per-plugin parity and native/live application verification remain open.
All 174 ledger entries retain their baseline status: 20 declared mappings,
154 unsupported, zero verified; two RustCord-only plugins remain registered.

## Dependency, event and UI extension slice
- Required dependency graph checks missing prerequisites, cycles and conflicts.
  The user explicitly enables prerequisites; disabling a required running
  dependency is rejected. Start/stop and account transitions use dependency order.
- Typed account, selection, and loaded/authorized message events with explicit
  event interests, sequence and account generation. Host adapter denies unknown
  permissions, hidden/private channels and stale cached or retained deleted
  messages; no raw credentials or gateway payload.
- Generic message-header contribution used by ShowMeYourName in actual app code.
- Rencord 71/71 and Discord 57/57 on main-server. Full application compilation
  and the new adapter integration test not yet run (local GUI prerequisites
  unavailable). Initial CI run 47715783090 cancelled at user's request;
  workflow now manual-only until SDK implementation is complete.
- Remaining: broader events/views, UI and command slots, capabilities/storage,
  managed task services, diagnostics, all native application verification.

## Capabilities, user commands, scoped storage, native composer slice
- Default-denied persisted grants for clipboard writes, external browser actions
  and account storage; Translate/ReverseImageSearch now require a browser grant.
- User commands scoped to activation/account generations, current host target
  and declared capability. Member/friend menu adapters and native clipboard
  action integrated; new CopyUserURLs port is unverified at UI level.
- Composer label API used by CharacterCounter; UTF-16 counts, selection, tone
  thresholds, setting and native chat composer source integration.
- Account storage in atomically written JSON, per plugin/account keys, quotas
  (128 entries/64 KiB per account, 16 accounts), current-account and grant checks.
  This is an initial manager API, not a complete task-aware plugin storage service.
- Plugin manager search and permission controls. Draft is preserved on plugin
  send cancellation. Rencord 76/76, Discord 57/57 locally; app/Windows pending.
- Catalog: 24 registered native plugins (22 declared catalog mappings),
  152 unsupported, zero fully verified; no stable release.

## Managed worker, scoped event services and broader store adapter
- Event handlers can queue bounded account-storage writes and supervised jobs
  on a lazily started shared worker. Tasks have deadlines, cancellation flags,
  output limits and activation/account scope; stale results are discarded on
  disable, restart, account change or grant revocation. Rust code is trusted
  and cancellation is cooperative, not a hard process sandbox.
- Native update loop polls pending results without blocking; hook counters,
  timings, panics and pending job counts are shown in plugin diagnostics.
- SDK now has typed read-only views for known users/members/roles, permissions,
  relationships, presences, voice occupants, read states, emoji/sticker
  metadata and account preferences. Unknown/private/stale data is denied.
  Real gateway callsites emit authorized invalidations for these domains.
  Not every Discord event or setting is represented yet.
- Rencord 81/81 and Discord 57/57 passed on main-server. Both adapter tests
  passed against the actual Store and plugin_host source in an isolated
  headless harness; unrelated presentation/diagnostic helpers were shimmed.
  This is not a native application build or Windows UI test.
- CI remains manual-only and has not been restarted.

## Transactional hook pipeline and native presentation policies
- Explicit built-in hook interests avoid invoking irrelevant hooks. The send
  and edit pipelines stage drafts; cancellation preserves the original and a
  panicking hook cannot commit its partial mutations. Message mutations use
  the same per-hook staging. Read-only UI faults are immediately excluded and
  cleaned up at the next mutable boundary.
- Message menu contributions are bounded and action execution rechecks the
  offered item and host channel visibility.
- Eight existing plugins now contribute typed native UI policies instead of
  requiring direct plugin-ID checks in their presentation paths: MemberCount,
  PlatformIndicators, NoBlockedMessages, BetterNsfwTag, GameActivityToggle,
  ReadAllNotificationsButton, TypingIndicator and CallTimer.
- Shared worker remains asleep when idle, eliminating the idle-retirement race.
- Local Rencord 85/85 and Discord 57/57; rollback, UI enablement and panic
  cleanup tests passed. Full native application and CI verification pending.
- Catalog unchanged: 24 native registrations, 22 declared catalog mappings,
  152 unsupported catalog entries, zero fully verified.

## Scoped native timer service
- Event hooks can queue one-shot or repeating native timers and cancel by tag.
  Four timers per plugin, 64 total, 50 ms to 24 h interval, eight callbacks
  per UI poll; repeating timers never replay missed intervals. The native
  update loop requests repaint only when a timer or worker result is pending.
- Timer and job generations are invalidated on stop, restart, account change
  or grant revocation. A failed permission-revocation save now leaves access
  revoked for the current session and reports the persistence failure.
- Deterministic scheduler and lifecycle tests passed: Rencord 89/89 and
  Discord 57/57. No full native application or CI validation yet.

## Native demo isolation preparation
- Centralized application directory selection; --demo uses RustCord-Demo for
  config, cache, logs, media, fonts and voice settings. Separate egui app ID
  and persistence name. Demo credential-store access, logout-all, updater,
  tray and replacement of running instances are disabled.
- A profile path separation test is present in the app suite, not yet executed.
  Existing native login/media web views are untouched; no plugin web runtime
  introduced. Demo is not a network sandbox. Do not launch until the native
  build and test environment have been reviewed.
- Rencord 89/89, Discord 57/57, headless actual Store adapter 2/2.
  The latter shims unrelated application presentation helpers. Full app build
  remains blocked locally by missing GTK/WebKitGTK/ALSA dependencies; native
  Windows test, benchmark and CI gates remain pending.

## Native image tooltip slice

- ImageFilename uses a reusable, bounded image-tooltip hook. RustCord calls
  it for rendered chat attachments, embeds, thumbnails and media galleries.
- The catalog entry records the pinned source, the full-URL setting and GIF
  host behavior. Native hover is pending. The registry now has 25 built-ins,
  including 23 catalog mappings. The ledger has 151 unsupported entries and
  zero fully verified entries.
- Main-server locked library tests passed, 90 Rencord and 57 Discord.
  The native app and manual CI workflow remain pending.

## Account storage manager slice

- Each event hook's queued account writes commit as one batch. A validation,
  quota or persistence error preserves the prior values.
- The manager can clear one plugin's data for the signed-in account after
  confirmation, including after disable or grant revocation. A successful
  clear invalidates that plugin's pending jobs and timers.
- Main-server locked library tests passed, 91 Rencord and 57 Discord.
  Native manager interaction and the manual CI workflow remain pending.

## Relative timestamps, remaining direct UI switches, and manager controls

- DontRoundMyTimestamps uses the native relative timestamp policy in chat
  markdown measurement/rendering and AutoMod relative time. Original rounding
  returns on disable. Other native relative-time surfaces and exact moment
  threshold parity require audit; this is not full upstream certification.
- MessageSelect and AlwaysTrust now contribute typed UI policies. The UI no
  longer calls Rencord::enabled by plugin ID. Existing opt-in link-prompt
  behavior is preserved; no new browser or network permission is introduced.
- Manager includes enabled/disabled/error filters, installed/enabled counts,
  dependency/conflict descriptions, and atomic restore-default settings.
  Unknown future settings survive reset, and failed writes roll back.
- Local tests: Rencord 95/95, Discord 57/57, actual Store adapter headless 2/2.
  Native app controls still need full build and live UI verification.
- Corrected stale catalog aggregate from preceding ImageFilename commit:
  26 native registrations, 24 catalog mappings, 150 unsupported, zero verified.
  Final CI remains manual-only.

## General contextual command and local desktop notification APIs
- Shared MenuTarget, MenuCommand and opaque CommandToken contracts for
  channels, guilds and authorized loaded messages. The manager bounds and
  deduplicates menu contributions, ties click tokens to account/activation
  and exact target, and revalidates the visible store and granted capability
  before execution. Host rendering is connected in the guild, channel and
  message context menus; no new catalog port was added.
- LocalNotification is a default-denied grant. A bounded validated Notify
  action uses the native toast renderer; clipboard and external URL actions
  share the same host executor. Only explicit menu activation triggers it.
- Local validation: 97 Rencord and 57 Discord tests, two headless actual-store
  adapter tests. Native app compilation and actual menu UI verification
  remain pending. CI remains manual-only. Registry remains at 26 built-ins.

## Bounded store collection API
- StoreView::collection now supports cursor-based pages of authorized guilds,
  channels, messages, known members, roles and relationships. Page sizes are
  capped at 100 and sorted deterministically by snowflake ID. The host uses
  existing loaded data only, with current permission checks; no network fetch,
  raw credentials, stale message cache or hidden channel IDs are exposed.
- SDK pagination test and the two actual Store adapter tests passed, including
  hidden/unknown channel, stale/deleted message and membership restrictions.
  Rencord 98/98, Discord 57/57, headless adapter 2/2. Native app and CI pending.
- The cursor is an exclusive ID, not a snapshot across store mutations.

## Generic native surface API
- Declarative native labels and action buttons for composer footer and
  member-list header. Bounded contribution count, IDs and text; widgets
  namespaced by plugin; buttons use the existing permission-checked,
  target-bound command API. Both real egui callsites are wired in source.
- SDK fixture verifies disabled/unauthorized surfaces, duplicate and
  invalid contributions, grant checks and stale command rejection.
- Local tests: Rencord 99/99, Discord 57/57, actual Store adapter headless 2/2.
  Native executable and UI rendering still require verification.
- Added implemented-api.md to distinguish usable source contracts from
  proposed interfaces and enumerate remaining gaps. No new catalog ports.

## SDK-only documentation baseline
- Inventory: all 19 public Vencord API namespaces plus eight supporting requirements, pinned to cc016948. New v1 target contracts, store/event mapping, 27 acceptance gates and machine-readable requirement ledger.
- Native code unchanged from 9a13166; previously measured 158 local passes retained as historical evidence, no additional test run. No catalog port or CI dispatch. SDK remains incomplete.

## Shared API and direct-patch documentation expansion
- Detailed reference for 19 public namespaces and their cross-API lifecycle. Direct patch architecture and 18 native hook-family subgates mapped to existing 27 SDK requirements; all 135 patch-flagged entries have preliminary primary-family routing and descriptor-name source candidates. Individual behavioral audits remain pending.
- No code changes, no additional plugin ports, no CI dispatch or new test run. Native SDK implementation and cross-platform verification remain incomplete; prior code baseline 9a13166.

## Phase A — descriptor, lifecycle and reactive settings foundations
- Added versioned descriptors, schema/ID/default validation, registration diagnostics, optional dependency ordering and bounded version ranges.
- Saved desired enablement is separate from runtime lifecycle state. Quarantine and normal shutdown do not overwrite desired enablement; retry is explicit. Manager UI shows runtime state.
- Versioned settings migration on staged values; failed/newer schema retains original stored data. Atomic multi-key settings changes publish a revision and callback after persistence.
- Local validation: 103 Rencord + 57 Discord + 2 actual Store adapter tests. Full app compile and CI deferred. No new catalog ports.

## Phase A — unified scoped callbacks
- ServiceContext is available in committed startup, event, settings, command, task-result and timer callbacks; legacy callback signatures are adapted. Storage changes, timer requests and tasks are staged and discarded on callback panic. Rejected tasks are deferred to the next poll, not delivered recursively. Stop remains cleanup-only and cannot submit work.
- Scoped storage supports staged reads, key listing, update and bounded atomic multi-key writes. Account changes, revocation and disable invalidate queued effects. Local tests: 105 Rencord, 57 Discord, two actual Store adapter tests. Full app and CI remain deferred.

## Phase A — account settings, storage migrations and safe local backup
- Added separate saved and effective runtime settings, global/current-account
  scoped values, reactive visibility/edit conditions, typed integer/color/
  key-chord fields, and actual restart deferral. Native manager source shows
  runtime/schema/errors and provides scoped controls and backup preview.
- Added validated platform/command descriptor metadata, cached hook interests,
  explicit startup/cleanup errors, unknown config-field preservation,
  independent storage schema migrations and account-local clear/list/read-many.
- Settings-only backup uses a strict bounded JSON envelope and a stale-proof
  preview; enablement, capabilities and other accounts are excluded.
- Phase A foundation implementation is locally tested: 111 Rencord, 57 Discord,
  two isolated actual Store adapter tests (170 total). Native settings UI
  source was parsed, not compiled. GTK, WebKitGTK and ALSA development
  prerequisites are missing on main-server; do not install them on production.
  No CI dispatch or additional catalog ports. Final host/OS integration
  verification and later manager/diagnostics enhancements remain open.

## Phase B: store and event implementation batch

Added 17 StoreView methods, four ID collection kinds, bounded ordered
pages and typed connection/event coverage. Expanded actual Store adapter
fixtures cover visibility, stale caches, history permission revocation,
known/unknown profiles, voice departures, expired typing and selected
draft/account isolation. Real app source is wired for the new events;
full GUI compilation and native event-loop verification are deferred.

Local tests: 113 Rencord + 57 Discord + 7 actual Store/adapter tests
(177 total); SDK library and headless adapter compilation passed.
Existing GTK, WebKitGTK and ALSA development dependencies are missing.
No catalog ports, production changes or CI dispatch.

Remaining: SDK-18 supported preference mutation path and finer-grained
preference notifications; SDK-20 remaining domain views when legitimate
host sources exist (e.g. media state, thread/event metadata, precise
draft selection), full native event verification. No claim that every
private upstream store has an equivalent or that Phase B is certified.

## Phase B follow-up: preference writes and remaining supported store domains
Implemented confirmed local display preference changes, thread and embed
metadata, actual own voice state and subscriber-only coalesced draft,
preference and media invalidations. Tests: 114 Rencord + 57 Discord + 8
actual Store/adapter = 179 local passes. Native application source parsed,
not built; native dialog and event-loop verification remains unverified.
Scheduled events are not supported by the current host; compact gateway
drops their data. No new catalog ports and no CI dispatch.

## Phase C implementation batch: local commands, targets, message hooks
Added a namespaced local slash registry with typed validation, subcommands
and native composer source wiring. Extended contextual targets and wired
friend/member/voice menus. Added bounded transactional typed send/edit
hooks and message click events; preserve routing, upload bytes and reply
identity at host send boundary. Local verification: 117 Rencord, 57 Discord,
8 actual Store adapter tests (182 total). Native UI source parsed only;
full native application verification pending. No new catalog plugins or CI.

## Phase D initial native surface integration
Added six actual source-wired UI surfaces for message hover/header/accessory,
profile badges and server rail top/bottom; bounded local-only badge rendering
and cache invalidation. Local verification: 118 Rencord, 57 Discord, 8 actual
Store adapter tests (183 total). Desktop source syntax parsed, native compile
and UI interaction still outstanding. No additional plugin ports or CI dispatch.
