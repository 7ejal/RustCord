# Rencord Native Plugin SDK — design specification

Status: active implementation, SDK-only phase. See [SDK completion plan](sdk-completion-plan.md), [Vencord API matrix](vencord-api-matrix.md), [current API](current-api.md) and [implementation status](implementation-status.md). Baseline: RustCord commit
6bb581f7e31b0a60c0bc7c4e27146f929a808aa0. Target branch: implementation/native-sdk.

## Objective

Make Rencord the single reusable Rust library through which first-party,
compiled-in plugins extend the real RustCord desktop client. Port applicable
Vencord behavior to typed native hooks, not JavaScript source translation.
Maintain one native egui executable; preserve Discord, voice, authentication,
and existing platform behavior.

The objective is verified functionality, not catalog count. No Vencord
JavaScript, QuickJS, Oxc, React compatibility layer, Electron, or separate
Discord web-client window is required or planned for plugins.

## SDK-only completion reference

These documents supersede the older mixed SDK/catalog milestone ordering.
No new catalog ports until shared APIs and final verification are complete.

| Document | Scope |
|---|---|
| [Vencord API matrix](vencord-api-matrix.md) | All 19 exported namespaces and eight supporting requirements, baseline gaps and explicit exclusions |
| [Shared API reference](shared-api-reference.md) | Operations and native equivalents for all 19 public API namespaces; shared contribution lifecycle |
| [Direct Discord patch reference](direct-patch-reference.md) | Upstream patch architecture, 18 native hook families, parent SDK requirements, real host callsites and acceptance tests |
| [Direct patch inventory](direct-patch-inventory.json) | All 135 patch-flagged catalog entries mapped to primary families and candidate source paths |
| [Native SDK v1 contracts](native-contracts-v1.md) | Detailed target contracts, lifecycle, settings, commands, native surfaces, services, security |
| [Store and event reference](store-event-reference.md) | Upstream store families, native authorization, field and event coverage |
| [SDK-only completion plan](sdk-completion-plan.md) | Dependency order, 27 acceptance gates, CI, native and benchmark verification |
| [Machine-readable requirements](sdk-requirements.json) | Traceable requirement IDs and current status |
| [Completion checklist and verification evidence](completion-checklist.md) | Phase gates, actual local results, benchmark and unresolved work |
| [Implemented API additions](implemented-api.md) | Actual contextual commands, collection queries and generic surfaces |

## Original design and supporting reference

| Document | Scope |
|---|---|
| [Architecture](architecture.md) | Current implementation, target crate boundaries, architectural decisions, lifecycle, state, permissions, performance |
| [Current API](current-api.md) | Implemented interfaces, behavior and limits |
| [API specification](api-specification.md) | Proposed Rust interfaces, event/store/UI/command/storage contracts and failure semantics |
| [Plugin developer guide](plugin-developer-guide.md) | How to author, configure, test and review a native plugin |
| [Implementation plan](implementation-plan.md) | Milestones, acceptance gates, migration of existing plugins, native extension map, catalog strategy |
| [Verification and release](verification-and-release.md) | Testing matrix, threat model, benchmark protocol, CI and release checklist |
| [Catalog ledger](catalog-ledger.json) | Initial inventory of all 174 pinned Vencord entries; evidence tracking, no false parity |

## Current baseline

Source inspected at the pinned commit: workspace Cargo.toml,
crates/rencord/Cargo.toml, crates/rencord/src/lib.rs, settings.rs, plugins/mod.rs
and plugin metadata modules. 22 built-in plugins, 20 declared Vencord
equivalents and two RustCord-only plugins (MessageSelect and BetterNsfwTag).
The baseline is not a new test run or behavioral certification.

## Engineering rules

- Prefer shared typed native APIs to plugin-specific branches inside app code.
- Preserve real server permissions; do not invent Discord data or bypass paid features.
- Compiled Rust plugins are reviewed trusted code, not a sandbox. The SDK
  constrains its own interfaces, not arbitrary Rust execution.
- Build, test, document, and commit each vertical slice with real app integration.
- Don't add a dependency merely because it appears in a proposed list.
- Retain existing native plugins, settings and voice functionality throughout migration.
- Treat every code sample in the API specification and developer guide labeled
  proposed as a contract to implement, not currently available functionality.
- Do not publish a stable release until the verification gates are satisfied.
