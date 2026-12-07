# Vencord shared APIs — upstream contract and native equivalent

This is the detailed shared-API half of the SDK specification. Read with
[vencord-api-matrix.md](vencord-api-matrix.md) for implementation status and
[direct-patch-reference.md](direct-patch-reference.md) for capabilities
outside these shared APIs. Reference is the pinned Vencord source
cc016948815d3eec824860949d1a53d7d428a807, not an assertion about a later release.
Upstream names below identify source behavior; the proposed native interfaces
are semantic equivalents, not a TypeScript ABI, and are not yet all implemented.

## Complete barrel export inventory

| SDK ID | Namespace | Shared upstream operations and responsibility | Native contract |
|---|---|---|---|
| SDK-01 | PluginManager | Plugin discovery/registry, enable checks, start/stop, dependency startup, Flux subscription, patch registration, restart and settings UI visibility checks | Descriptor and version validation, explicit runtime/desired state, deterministic dependency graph, scoped hooks/services, cleanup and diagnostics |
| SDK-02 | Settings | SettingsStore, plain/reactive settings, useSettings, definePluginSettings, plugin and setting migration; defaults, conditions, validators, custom controls | Typed versioned schemas, atomic batches, change events, safe native controls, migrations, restart policy, global/account scope |
| SDK-03 | Commands | registerCommand, unregisterCommand, command and option preparation, local command execution, built-in option placeholders and argument helpers | Namespaced local slash registry, typed options/defaults/choices/subcommands, authorized autocomplete, results, shortcut dispatch; no accidental server command execution |
| SDK-04 | ContextMenu | Add/remove context and global patches; find group children; inject/modify menu elements | Typed target, stable group anchors, validated item/check/radio/submenu and action tokens; preserve built-in security controls |
| SDK-05 | MessageEvents | Add/remove before-send, before-edit and message-click listeners; mutable outgoing options and async cancellation | Transactional drafts with channel/message/reply/upload context; bounded deferred preparation; typed click; host validation and cancellation |
| SDK-06 | ChatButtons | Add/remove chat bar button, render factory, icon and main/any-chat context | Composer toolbar slot, draft scope and selection, native icon/tooltip and click-only commands |
| SDK-07 | MessagePopover | Add/remove message hover buttons and construct popover elements | Authorized message hover slot, compact native button, stable layout, click revalidation |
| SDK-08 | MessageAccessories | Add/remove message accessories and modify rendered accessory list | Native bounded message footer/body items, deterministic placement, virtualized measurement and invalidation |
| SDK-09 | MessageDecorations | Add/remove message decoration factory and render alongside message metadata | Native inline header decoration and tooltip; same measure/paint ordering |
| SDK-10 | MemberListDecorators | Add/remove member decorators with optional guild/DM scope | Native member, DM and friend row decorators using visible user context |
| SDK-11 | Badges | Add/remove custom profile badge, placement and badge render data | Local custom badge provider, stable ordering, approved icon, tooltip and optional action, distinct from official badges |
| SDK-12 | ServerList | Add/remove render functions by server list position | Guild rail top/bottom placement, bounded native widgets and typed navigation/actions |
| SDK-13 | Notices | Show queued notices, optional action, dismiss/pop/next, color and notice identity | Scoped banner queue, origin, action token, deduplication, dismiss/expiry/cleanup |
| SDK-14 | Notifications | Request notification permission, show notifications, in-app rendering and notification log | Validated local toast and OS notification service, consent, history, privacy, bounded rate, dismiss |
| SDK-15 | DataStore | createStore, get/set, getMany/setMany, update, del/delMany, clear, keys/values/entries | Scoped atomic persistent data, typed errors and quotas, migrations, user purge, no global unnamespaced state |
| SDK-16 | Styles | Style map, require/enable/disable/toggle, compile styles and scoped class names | Semantic native style tokens, plugin-owned widgets, theme revision, cleanup; no CSS DOM |
| SDK-17 | Themes | Quick CSS theme-store integration; add/remove theme-change listeners | Effective native theme, safe host import, ThemeChanged revision and scoped styles |
| SDK-18 | UserSettings | UserSettings lookup, getUserSetting/getUserSettingLazy and typed definition access | Allowlisted preferences through native store views, narrow host-approved mutation service |
| SDK-19 | MessageUpdater | Local message update/invalidation | Authorized local presentation overlays and refresh; authoritative server message unchanged |

The upstream registry also accepts declarative PluginDef fields that
automatically register shared contributions: commands, flux, contextMenus,
toolboxActions, managedStyle, userProfileBadge, messagePopoverButton,
chatBarButton, onMessageClick, onBeforeMessageSend, onBeforeMessageEdit,
renderMessageAccessory, renderMessageDecoration, renderMemberListDecorator.
These are convenience declaration paths, not additional independent APIs.
Native descriptors should expose equivalent registration in one reviewable
place. A native toolbox can reuse Global command contributions. Core
required/hidden/startAt/reporter metadata maps to host-owned internal
services, startup phases and test fixtures rather than arbitrary patch execution.

## Integration lifecycle common to every API

1. Registry validates the descriptor, settings defaults, dependency graph,
   capabilities and declared surfaces before activation.
2. The host supplies the current account/target and an immutable authorized
   context. Read-only contribution providers must not perform I/O or effects.
3. Manager collects bounded contributions, validates IDs, widget content,
   schemas, permissions and stable order. No callback retains a borrowed view.
4. The host renders native controls; only genuine click, submit, or scoped
   event/lifecycle triggers may request an allowed effect.
5. Revalidate generation, exact target, consent, grant and authoritative
   permissions immediately before execution. Service completion is reported
   to the owning activation only.
6. Disable, crash, account switch and revocation cancel scoped work and
   remove all contributions, overlays, timers and stale actions. Defaults
   restore host behavior without a restart where possible.

## Cross-API composition

- Chat button, message popover, badge, menu, notice action and shortcut all
  dispatch the same validated command contract, not different arbitrary
  callbacks with privileged host access.
- Message hooks are separate from post-mutation Flux-style events. A canceled
  send is not a gateway event. A local updater is not a server mutation.
- Store views return existing authorized data only. A plugin requesting
  unavailable or inaccessible data receives None/Unsupported, not a new
  entitlement. Queries have bounded pages and no fetch side effects.
- Settings change publishes a revision after atomic persistence, then
  updates surfaces and lifecycle resources. Styles and theme changes
  invalidate presentation without resetting authoritative application state.
- Storage, jobs, timers, notices and notifications belong to a plugin and
  account scope; no global data buckets or unmanaged background threads.
- Shared services can declare native platform support. Unsupported on a
  platform is explicit and testable, not a fake success.

## Supporting code beyond the public barrel

Vencord also has SettingsSync (local import/export, optional cloud sync),
Flux/store utilities, internal component/menu/modal helpers, native IPC,
HTTP helpers, developer logging, lazy lookup and task/queue helpers. These
map to SDK-20 through SDK-27 and the existing native-contracts-v1.md and
store-event-reference.md. Arbitrary Webpack module lookup and JS runtime
patches are not required implementation mechanisms for a native executable.

## Source and verification

Authoritative upstream files:
- https://github.com/Vendicated/Vencord/blob/cc016948815d3eec824860949d1a53d7d428a807/src/api/index.ts
- https://github.com/Vendicated/Vencord/tree/cc016948815d3eec824860949d1a53d7d428a807/src/api
- https://github.com/Vendicated/Vencord/blob/cc016948815d3eec824860949d1a53d7d428a807/src/utils/types.ts
- https://github.com/Vendicated/Vencord/tree/cc016948815d3eec824860949d1a53d7d428a807/src/plugins/_api

All 19 public namespaces are accounted for. This is a source-derived
functional summary, not a copied upstream API implementation. Their
acceptance tests remain the existing 27 requirements in
sdk-completion-plan.md; additional patch-family subgates are documented
separately. Nothing in this reference upgrades verification status.
