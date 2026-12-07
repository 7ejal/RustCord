# Vencord API coverage and native SDK completion matrix

## Scope and source

Reference snapshot: [Vencord cc016948815d3eec824860949d1a53d7d428a807](https://github.com/Vendicated/Vencord/tree/cc016948815d3eec824860949d1a53d7d428a807).
Inventory taken from the existing pinned source checkout, not a claim about
the latest Vencord release. Native implementation baseline: RustCord
9a13166a4510a34cfe0ede9c96360e2baf948bb6. All 19 namespaces exported by
[src/api/index.ts](https://github.com/Vendicated/Vencord/blob/cc016948815d3eec824860949d1a53d7d428a807/src/api/index.ts)
are included below. SettingsSync and native/Flux helpers are supporting
infrastructure, not additional barrel exports.

**Completion is functional native coverage, not a TypeScript ABI clone.** See [shared API reference](shared-api-reference.md) for operations and [direct patch reference](direct-patch-reference.md) for the additional native hook coverage required by direct Discord patches. The 18 patch families are subrequirements of this same SDK scope.
No additional catalog plugin ports are part of this SDK phase. Existing
built-ins can be migrated to shared APIs and used for regression coverage.
Synthetic fixture plugins are for tests only.

Status vocabulary: **partial** = native foundation exists but target
contract or host integration is incomplete; **missing** = no equivalent
shared contract; **implemented-unverified** = bounded contract exists
and has local evidence but full native validation is outstanding;
**excluded** = explicitly not a native SDK goal. None of the rows is
cross-platform certified at this baseline.

## Public API inventory (19/19)

| ID | Vencord namespace and upstream module | Native baseline | Required native equivalent |
|---|---|---|---|
| SDK-01 | PluginManager — PluginManager.ts | Partial: Plugin, Requirements, Rencord; deterministic lifecycle and required conflicts | Versioned descriptors, explicit lifecycle states, optional dependencies, scoped resource ownership, registry validation and recovery; no JS patch engine |
| SDK-02 | Settings — Settings.ts | Partial: typed bool/number/text/select, atomic config, reset | Reactive setting-change callbacks; validation of schemas, migrations, account/global scope, UI conditions, custom safe fields and restart policy |
| SDK-03 | Commands — Commands/index.ts, types.ts, commandHelpers.ts | Partial: user/context commands; token binding | Native local slash commands with typed options, choices, subcommands, autocomplete, results and cancellable execution; keyboard shortcut dispatcher |
| SDK-04 | ContextMenu — ContextMenu.ts | Partial: guild/channel/message, separate member/friend path | Unified contextual targets and grouped native contributions across message, channel/category/DM, guild, role, user/profile/member, voice and attachment |
| SDK-05 | MessageEvents — MessageEvents.ts | Partial: staged send/edit hooks and gateway events | Message click and authorized send/edit context incl. message ID, reply, attachments, options; safe bounded async preparation if needed; deterministic cancellation |
| SDK-06 | ChatButtons — ChatButtons.tsx | Partial: composer footer labels/buttons | Actual composer toolbar placement, tooltip, accessible icon, visibility, draft selection, correct main/thread/reply scope |
| SDK-07 | MessagePopover — MessagePopover.tsx | Missing: hover toolbar contract | Native per-message hover action buttons, authorized target tokens and fixed layout bounds |
| SDK-08 | MessageAccessories — MessageAccessories.tsx | Missing: generic message body/footer slot | Native bounded message accessories, links/buttons, layout measurement and virtualization |
| SDK-09 | MessageDecorations — MessageDecorations.tsx | Partial: header names/platform policy | Generic inline header decorations, badges and tooltips, same measurement/render ordering |
| SDK-10 | MemberListDecorators — MemberListDecorators.tsx | Partial: member header slot and platform policy | Per-user row decorator slots in guild member and DM/group/friend lists |
| SDK-11 | Badges — Badges.ts | Missing: generic plugin profile badge API | Ordered, local-only badges with host-approved icons, tooltip and optional action; distinguish custom badges from official Discord status |
| SDK-12 | ServerList — ServerList.tsx | Partial: rail read-all policy | General native rail top/bottom/footer contributions with stable ordering, accessible action tokens |
| SDK-13 | Notices — Notices.tsx | Missing: scoped banner queue | Host-rendered notices with optional action, dismiss, deduplication, priority, bounded queue and lifecycle cleanup |
| SDK-14 | Notifications — Notifications/* | Partial: validated local toast | Desktop/in-app routing, user grant plus OS permission, history and dismissal, bounded rate and privacy controls |
| SDK-15 | DataStore — DataStore/index.ts | Implemented-unverified: scoped JSON, atomic event write batch, quotas, user cleanup | General scoped get/set/delete/getMany/setMany/update/list/clear, error results and versioned data migrations; no global unnamespaced access |
| SDK-16 | Styles — Styles.ts | Partial: existing theme translation and native UI tones | Declarative semantic style tokens/overrides for plugin-owned UI, lifecycle cleanup, accessibility and theme reaction; no injected CSS/DOM requirement |
| SDK-17 | Themes — Themes.ts | Partial: existing native theme handling | Read-only effective theme, change events, scoped plugin-owned contributions, host validation of theme imports |
| SDK-18 | UserSettings — UserSettings.ts | Partial: account preference subset | Typed user and application preferences, read-only by default; explicit confirmation and normal authorization for supported mutations |
| SDK-19 | MessageUpdater — MessageUpdater.ts | Partial: native message hooks | Typed local presentation invalidation/update for loaded visible message; never forge server truth, authorship, privileges, payment status or gateway events |

## Supporting framework

| ID | Upstream source or concept | Native baseline | Native target |
|---|---|---|---|
| SDK-20 | webpack/common/stores.ts, common/internal.tsx, Flux subscriptions | Partial: StoreView, EventMask, authorized queries | Coverage matrix in store-event-reference.md; typed, versioned domain views and lifecycle/invalidation events |
| SDK-21 | utils/native.ts, main/ipcPlugins.ts, main/ipcMain.ts, native plugin handlers | Partial: clipboard, HTTPS links, toast | Reviewed host service requests, chooser-based file import/export, OS notification/window services, scoped cancellation and explicit consent |
| SDK-22 | Web networking, common REST utilities, main/utils/http.ts | Missing generic managed HTTP/authorized action service | Bounded opt-in HTTPS service for approved external providers; typed Discord host actions only, never arbitrary authenticated REST or raw tokens |
| SDK-23 | Webpack common/components.ts, menu.ts, modals.ts, React utilities | Partial: data-only SurfaceItem | Shared native widget vocabulary, dialogs, menu sections, accessibility, deterministic host rendering |
| SDK-24 | SettingsSync/cloudSetup.tsx, cloudSync.ts, offline.ts | Partial: atomic local config | Safe local settings export/import with schema validation and explicit preview. Cloud sync is optional separate product work, not required for SDK v1; no automatic network transfer |
| SDK-25 | JS promises, browser timer utilities, queue/lazy helpers | Implemented-unverified: shared worker, timers, scopes | Unified scoped service context for lifecycle, events, commands and results, cancellation and quotas; deterministic tests |
| SDK-26 | utils/types.ts, logger, diagnostics and manager UX | Partial: hook masks, manager, counters | Developer reference, manager bulk/dependency controls, per-hook diagnostics, meaningful error/status results |
| SDK-27 | Cross-platform builds and integration | Partial: manual CI workflow and isolated demo | SDK test matrix, complete desktop app compile/test on all supported OSes, native fixture UI and benchmark evidence |

## Deliberately excluded

Webpack discovery, arbitrary regex source rewriting, JS/TS evaluation,
React/DOM compatibility, Electron/Node runtime, native binary loading,
arbitrary process execution, raw credential or authentication-store access,
CSP bypass, impersonation, hidden/unavailable data, bypassing Nitro or
server authorization, automatic cloud sync and duplicating Discord's
entire internal client are not v1 requirements. Native Rust built-ins
remain trusted; capability gates constrain SDK operations only.

No API count, plugin count, source wiring or library test alone establishes
functional parity. A requirement closes only against the evidence checklist
in sdk-completion-plan.md. Upstream source is consulted for behavior, not
copied; RustCord's existing license and upstream licensing constraints
remain applicable.
