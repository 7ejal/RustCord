# Architecture and engineering decisions

## 1. Baseline and gaps

| Area | Existing implementation | Target |
|---|---|---|
| Registry | builtin() returns Vec<Box<dyn Plugin>> | deterministic descriptors + factories; indexed lookup |
| Interface | Plugin: Send, no-op hook defaults | typed lifecycle, event interests, read-only views, action providers |
| Lifecycle | start/stop, set_enabled; set_me assigns ID | transactional enable/disable, account generations, cleanup, explicit restart |
| Message hooks | send/edit/create/update/delete, typing, reply mention | preserve hooks; add typed extension contracts across app surfaces |
| Menu | message_actions/run_message_action | all relevant native menu targets and validated actions |
| Settings | bool, number, text, select; Serde JSON | validation, migrations, atomic persistence, per-account scope |
| Error handling | catch_unwind on many calls | per-hook panic containment, transactional outputs, health status, safe recovery |
| State | Cx.me plus settings | least-privilege authorized views; revisioned snapshots when needed |
| UI | egui in application; some plugin-ID checks in UI | reusable registered presentation contributions and host-rendered widgets |
| Async | no SDK task interface | supervised bounded jobs and cancellation |
| Dependencies | chrono, discord, log, regex, serde, serde_json, url | reuse existing dependencies first |

Known structural gaps visible in baseline code: all enabled plugins are iterated
for hooks even if they do not implement the relevant operation; invalid settings
can be stored; writes use std::fs::write; lifecycle startup may happen before an
account is known; menu panic handling does not immediately quarantine through a
mutable manager; panic fallback is not automatically a rollback of mutations.
These are observations from source, not measured bottlenecks or confirmed exploits.
Audit app callsites, attachment ordering and account-reset behavior before changes.

## 2. Boundary diagram

~~~text
apps/rustcord (egui, account/session, actual store, UI, native platform)
      | owns runtime, validates and applies actions
      v
rencord host manager + app adapter
      | immutable data views, typed events, capability-checked services
      v
rencord SDK (public types and contracts)
      ^
      | implements Plugin; returns typed contributions/actions
rencord-plugins (reviewed built-in native plugins)
      |
optional compile-time registry descriptors
~~~

Keep crates/discord and crates/voice as the real protocol/media implementation.
Do not let plugins depend on application internals or call raw Discord clients.
Existing login/captcha/embed facilities are unrelated to plugin execution and
must not be removed casually.

## 3. Proposed layout and dependency direction

Begin as modules in crates/rencord to avoid breaking existing callers.
Split crates only after the public contract and test seams are stable.

~~~text
crates/
  discord/                 existing
  voice/                   existing
  rencord/                 SDK types, settings, lifecycle, registry, services
    src/
      api/                 context and typed host commands
      registry.rs          descriptors and deterministic registration
      manager/             lifecycle, dependencies, dispatch, health
      events.rs            event types and subscriptions
      stores.rs            narrow authorized views
      ui/                  menu/contribution models, stable widget IDs
      settings/            schemas, validation and migrations
      storage/             persistence and scoped storage
      tasks.rs             job supervision
      capabilities.rs      policy declarations and checks
      testing.rs           deterministic harness
      theme.rs             retain existing theme functionality
  rencord-plugins/         optional later split: built-in plugins by domain
  rencord-macros/          optional after stable registration API
apps/rustcord/src/
  plugin_host/             actual store mapping, backend commands, platform services
  ui/                      native rendering of SDK contributions
docs/rencord-sdk/
~~~

If a split is made: rencord-plugins depends on rencord; app depends on both;
rencord must not depend on rencord-plugins or app. A descriptor/factory list is
assembled in app or a registry module at the composition root. No cyclic Cargo
dependency. Start with the existing public API and provide a deprecation window.

## 4. Registration and dependency management

Use an explicit deterministic registry first. A declarative registry macro may
reduce boilerplate without third-party crates. Evaluate inventory or linkme
only if registration across multiple crates becomes burdensome. A registry
descriptor holds stable plugin ID, display name, description, author,
version, category, default enablement, supported targets, dependencies,
conflicts, declared capabilities and factory. Validate duplicate IDs,
unknown dependencies, version constraints and cycles before enable.

Manager builds a graph once; use deterministic topological sort with stable ID
tie-break. Required dependencies start first; dependents stop first. Enabling a
plugin is a transaction: validate graph, permission grants, settings and target;
start prerequisites; activate subscriptions; persist only when successful.
On failure, release resources and roll back newly started dependencies, not
previously running independent plugins. If disabling a required dependency,
show affected dependents and either cancel or stop them in reverse order.
Never silently override a user's explicit disable. Optional integrations must
not prevent an unrelated plugin from running. Conflicts are explicit.

Registration is not execution. Disabled plugins retain metadata and minimal
configuration but no subscriptions, tasks, timers, caches or expensive state.
Instantiate lazily where practical. No DLL loading, dynamic native ABI,
WebAssembly or remote code execution in this release scope.

## 5. Lifecycle, account isolation and scheduling

Runtime state: Disabled -> Starting -> Running -> Stopping -> Disabled;
Failed/Quarantined is observable and only retried by an explicit retry or
valid settings change. Each activation has a unique generation. Each signed-in
account session has a unique generation. Generation-scoped subscriptions,
tasks, timers and UI actions cannot act after cancellation or account change.

On logout/switch: block new account work, invalidate account generation,
cancel account-scoped tasks, remove subscriptions, dismiss stale UI, clear
account-specific caches and stop/restart only the plugins whose scope requires
it. A same-account network reconnect is not a new login. Account-independent
appearance settings may be global; credentials and account data must not be.
Host rejects stale completions even if a task ignores cancellation.

SDK work on egui's UI thread must be short, synchronous and nonblocking.
All network/disk work happens on a host-owned bounded worker/executor; results
return as typed messages. Reuse existing application async infrastructure
before adding Tokio to the SDK. No per-plugin runtime or thread pool.
Use cancellation tokens and deadlines; join with bounded timeout during shutdown.
Rust cannot forcibly interrupt arbitrary synchronous compiled code safely.
Reject slow/unsafe code during review; quarantine failing hooks where possible.
Do not claim a hard timeout for a native synchronous hook.

## 6. Data and event flow

Backend receives and validates real protocol data -> application updates
authoritative store -> plugin host derives authorized typed event/view ->
subscribed enabled plugins run in deterministic order -> host validates
returned actions/contributions -> native client applies permitted actions.
No raw gateway blobs, raw auth headers, account tokens, client internals or
unknown/private channels in plugin context.

Use borrowed views for synchronous hooks, Arc-backed immutable narrow snapshots
for tasks, revision numbers for cache invalidation, and targeted subscriptions
rather than cloning entire stores. Event interest masks/indexes skip inactive
and unrelated plugins. Do not use unbounded event queues. Preserve ordering
for structural mutations; coalesce replaceable presence/typing/UI invalidations
only when semantics permit. Report dropped/coalesced low-priority events.
Do not reorder sends, edits or deletions.

## 7. Native UI and Webpack replacements

No literal Webpack graph exists in egui. Every upstream patch is an intended
behavior to port via an explicit native extension. Host defines slot ID,
context, contribution type, render order and supported interaction. Plugins
return typed views, menu items, decorations or host actions, not app internals.
Core validates sizes, IDs and action scope. Prefer declarative controls for
settings and ordinary UI; allow restricted egui adapters for reviewed complex
built-ins only after a need is demonstrated. The app owns layout, focus,
theme, scaling, accessibility and final drawing.

Pure visual flags should become reusable style/decoration policies rather
than name checks spread across UI. Add slots in real callsites, not placeholder
APIs. Multiple plugins may contribute; deterministic order by slot priority,
dependency order and ID. Namespace widget IDs by plugin, slot, object and
instance. No plugin may intercept another plugin's callback.

## 8. Settings, storage and permissions

Validated typed settings preserve stable keys and migration versions.
Use bounded schema-defined values; distinguish absent, invalid and redacted.
Atomic same-directory replacement with temp file, fsync where supported and
backup/recovery path. Persist only committed configuration. Keep unknown
plugin settings during downgrade. Store account-specific preferences under
an account-scoped key; never leak across account switches.

For ordinary settings use existing Serde JSON. Add SQLite only for genuinely
large indexed plugin data with measured need; prefer one host storage service,
per-plugin namespaces, transactions, quota and deletion. Plugin-scoped
persistent storage must not become an unrestricted filesystem API.

Capabilities are declarative API permissions checked by host service and
again at action application. Sensitive capabilities default denied and
require explicit user authorization. Show reason and scope in manager.
Network integrations require explicit destination/purpose, bounded payload,
timeouts and no credential forwarding. Clipboard reads require user action;
writes/downloads/external URLs must be explicitly attributable to an action.

Trusted-code boundary: a built-in Rust plugin linked into the process can call
std or other crates directly, and catch_unwind does not contain abort, UB,
deadlock, OOM or arbitrary native code. Review, dependency hygiene, restricted
public interfaces and tests provide defense in depth. Never label this a
sandbox for untrusted third-party binaries. External plugins would require
a separate threat model and isolation design, outside this plan.

## 9. Library decisions

| Choice | Decision |
|---|---|
| Existing Rencord trait and egui | Keep; native integration is the core advantage. |
| Serde/serde_json | Keep existing config format; add migrations and validation. |
| log / tracing | Keep log initially; add tracing only if structured spans justify migration. |
| linkme / inventory | Optional; deterministic explicit list first; measure startup/link compatibility. |
| Tokio | Reuse existing runtime when available, no SDK-specific runtime; evaluate worker adapter. |
| thiserror | Optional for typed errors; prefer simple standard types initially. |
| bitflags | Optional for event masks; use existing dependency if present. |
| petgraph | Not required for small dependency graph; use simple tested sort; adopt if complexity grows. |
| tempfile / atomic replacement | Evaluate cross-platform atomic persistence and failure recovery; test Windows replacement. |
| rusqlite | Deferred until indexed persistent data needs justify it. |
| syn/quote | Deferred; ergonomic macros only after API contract settles. |
| libloading/abi_stable/Extism | Not needed for compiled-in native SDK; no dynamic loader in this release. |

Before adopting a dependency: document license/SPDX, maintainership,
supported OS and Rust toolchain, transitive dependency changes, security
advisory result, binary/runtime cost and simpler alternatives. Pin through
Cargo.lock. Do not copy incompatible GPL upstream implementations into the
PolyForm-Noncommercial project without verified license compatibility and
permission. Independently implement native behavior from requirements and
test cases, credit sources and verify notices.

## 10. Performance policy

Measure before changing architecture. Dispatch only interested plugins.
Keep disabled plugins lightweight; avoid full message/store clones in common
paths, per-frame disk writes, per-event alloc-heavy formatting, and unnecessary
repaints. Cache pure presentation results by object revision and settings
revision; invalidate on changes. Batch/coalesce where allowed. Capture
per-plugin hook duration and queue health with opt-in aggregate diagnostics,
not message content. Quantify overhead using the protocol in
verification-and-release.md before claiming improvement.
