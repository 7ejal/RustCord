# Native plugin parity audit

Baseline: RustCord d2d76cfbbe09d3410337e2a23d8c483b536866a1; Vencord metadata asset 838534036 (SHA256 recorded in the ledger); source candidate cc016948815d3eec824860949d1a53d7d428a807 (last main commit before upload, all paths resolved; exact release-build identity not independently verified).

The machine-readable ledger [native-plugin-ledger.json](native-plugin-ledger.json) records every catalog entry, source path and hash, imports and imported symbols, static settings, dependencies, plugin declaration properties, Flux subscriptions, context-menu IDs, patch and command declarations, JSX and host-API indicators, and actual native registry/settings exported by Rust code. It is a **static audit**, not a feature-parity certification. Dynamic settings, shared external helpers and actual behavior require manual tracing. No upstream source code is redistributed here.

## Acceptance gate

- Complete: upstream behavioral cases and native integration, persistence, lifecycle and platform UI evidence all pass.
- Partial/unverified: a registered native implementation exists but lacks complete parity evidence.
- Unsupported: no registered native implementation.
- Core/browser-only and permission-sensitive features need a documented native equivalent or justified exception; no unauthorized access or paid-feature bypass is an acceptable implementation.
- Current verified complete count: **0/174**. Partial/unverified: **24**. Unsupported: **150**.

## Baseline architectural findings

- 135 upstream entries declare Discord Webpack patches. A native egui client has no matching React/Webpack module graph. Patches require explicit native hook replacements and parity tests, not a generic text substitution.
- Current JavaScript sessions expose only an allowlist of local APIs; no general dependency loader, TSX renderer, external async I/O, timer scheduler, complete Flux or Discord store layer. Persistent state is per session, not arbitrary disk storage.
- The previous optional WebView path is not a native port. Disable that shortcut in the native distribution; login/captcha views are separate existing authentication functions.
- The catalog's older labels treated registered implementations as native ports without evidence of full parity. Distinguish implemented from verified.
- Existing plugin settings use a single global config and direct writes; interruption may truncate it. Account changes discard module runtimes but settings remain global. Do not silently expose tokens, history or arbitrary host APIs.
- Demo mode used the same application directories as the real client. Isolate it before running UI tests on a PC with an active client.
- Full GPL/PolyForm redistribution compatibility cannot be established from the user's reported maintainer permission alone. No upstream source/bundle may be shipped as part of this native implementation without documented permission and compatible licensing.

## Existing port revalidation: settings inventory

Matching setting names are only a diagnostic, not proof of equivalent behavior; native settings can use different names or represent only part of an upstream option. All 24 remain partial/unverified until behavioral evidence is recorded.

| Plugin | Upstream static settings | Native settings | Missing identical keys |
|---|---:|---:|---|
| AlwaysTrust | 2 | 0 | domain, file |
| AnonymiseFileNames | 4 | 3 | anonymiseByDefault |
| CallTimer | 2 | 1 | showInHoverCard |
| CharacterCounter | 1 | 1 | — |
| ClearURLs | 0 | 2 | — |
| CopyUserURLs | 0 | 0 | — |
| GameActivityToggle | 2 | 0 | location, oldIcon |
| MemberCount | 3 | 2 | voiceActivity |
| MessageLogger | 11 | 9 | collapseDeleted, logDeletedAttachments |
| NoBlockedMessages | 2 | 1 | applyToIgnoredUsers, ignoreMessages |
| NoReplyMention | 4 | 1 | inverseShiftReply, roleList, shouldPingListed, userList |
| NoTypingAnimation | 0 | 0 | — |
| PlatformIndicators | 1 | 3 | — |
| ReadAllNotificationsButton | 0 | 0 | — |
| ReplyTimestamp | 0 | 0 | — |
| ReverseImageSearch | 0 | 1 | — |
| SendTimestamps | 1 | 1 | — |
| ShowMeYourName | 4 | 1 | displayNames, friendNicknames, inReplies |
| SilentMessageToggle | 2 | 0 | autoDisable, persistState |
| SilentTyping | 4 | 1 | contextMenu, isEnabled, showIcon, showTypingIn |
| TextReplace | 3 | 2 | regexRules, replace, stringRules |
| Translate | 10 | 1 | autoTranslate, deeplApiKey, kagiSession, manageTranslateSettings, receivedInput, receivedOutput, sentInput, sentOutput, service, showAutoTranslateTooltip |
| TypingIndicator | 5 | 2 | includeBlockedUsers, includeIgnoredUsers, indicatorMode |
| Unindent | 0 | 0 | — |

## Implementation batch 1 — native-only manager and lifecycle foundations

- Release main entrypoint no longer launches the old Vencord web client; old web bootstrap fixture tests remain in test-only code. Login/captcha/embed functionality is unchanged.
- Native catalog search includes categories, shows only actual native enable switches, and offers plugin restart. Configuration writes use same-directory synced atomic replacement.
- Demo uses separate RustCord-Demo application directories, does not close real client windows, and does not start tray or update services. Live Windows verification of this change is pending CI.
- Outgoing uploads are supplied to plugin hooks before send; cancellation no longer consumes the upload queue or reply target. This repairs a native AnonymiseFileNames integration bug. UI regression evidence pending.
- One catalog deserialization test initially failed because the categories file was encoded as pairs rather than an object; fixed the data format without changing the test. Retest: 61 Rencord + 45 rencord-js passed, plus 6 JavaScript checks.

No parity certification is granted by this batch. The ledger retains 0 verified complete / 24 partial / 150 unsupported.

## Implementation batch 2 — native presentation ports

Implemented five independently configurable native presentation features: ForceOwnerCrown, NoProfileThemes, NoPendingCount, ImageFilename, and MessageLatency. Each has unit tests and an identified native UI integration site. See ledger entries for specific evidence and gaps. NoPendingCount suppresses actual friend/message request badges without removing pages; premium-offer badges are absent from native RustCord, so that upstream setting is not falsely represented as a functioning control. MessageLatency uses the message's real nonce and snowflake timestamp; it does not query users' devices. The previous --vencord argument now opens native mode rather than a web client.

Registry: 29 partial/unverified implementations, 145 unsupported, zero complete. Tests: 67 Rencord + 45 rencord-js passed. Actual rendering and live Discord parity remain pending.

## Implementation batch 3 — runtime and native import

- In-memory relative ES module imports for explicit bundles; at most 16 modules and 64 KiB total source. No automatic package installation, filesystem module resolution or network fetching.
- Local session timer queue, bounded scheduling and callback execution, cancellation, application polling and shutdown cleanup. Promise jobs remain bounded; external async I/O and async hooks waiting on host timers are not supported.
- Native Oxc 0.161.0 TypeScript and TSX transformation via a file picker while disabled. Compiles and executes typed message-hook test. TSX compilation does not implement React rendering; unsupported JSX runtime imports are rejected. No Node runtime required for these imports.
- Local tests: 67 Rencord + 52 rencord-js, all passing. Dependency lock adds Oxc and its dependencies, including allocator-api2 0.2.21 required by the resolver. Rust 1.98 minimum for Oxc.
- Prior batch 1 Windows CI succeeded (47705541780); artifact 16010374421 verified against packaged SHA256. Isolated demo launch on Windows: first attempt sampled title too early and failed the test; retry waited for the actual RustCord (demo) title, opened in 473 ms, survived a five-second idle sample (9.0 MiB process working set; 0.31% of one CPU core; 29 threads), closed, and preserved the existing client process. These are single-run demo measurements, not whole-system memory, a baseline comparison, live Discord validation or plugin UI tests. No production release published.
- The ledger records architecture and authorization constraints on Webpack/Chromium/Vesktop-specific entries and permission/entitlement-sensitive entries. The listed alternatives require separate implementation and testing. They are not certified complete.

Coverage remains 0/174 verified complete, 29 partial/unverified, 145 unsupported. Full manual behavioral audit, native UI/React equivalents, broad stores/events, secure host permission APIs, dependency lifecycle across plugins, and live-account/full-fleet validation are outstanding.

## Runtime verification and Flux subscriptions

- At baseline `98163c1`, Windows, Linux, and macOS CI passed. The Windows CI executable matched its packaged SHA-256. A single isolated demo launch reached the expected window title in 1,237 ms. A 10-second sample after three seconds of warmup measured 38,866,944 bytes in the working set, 29,040,640 private working-set bytes, 17.68% of one CPU core, and zero child processes. The executable was 52,910,080 bytes. The launch reported missing Discord voice cue assets. This sample covers startup and early idle behavior.
- In the same baseline Windows build, the native manager showed 174 catalog entries and 29 native matches. A pasted synthetic plugin passed structural validation, modified an outgoing demo message, retained the behavior after a process restart, and stopped modifying messages after disablement. The test source was cleared from the demo profile.
- Local imports can subscribe and unsubscribe through `@webpack/common` for native message creation, update, deletion and channel selection. Each session owns its subscriptions and receives the existing filtered event payloads. Declarative handlers run first and dynamic callbacks run in registration order under the same invocation budget. Session stop clears registrations. Plugin-originated dispatch and broader events remain unsupported.
- Windows library tests passed with Rust 1.99.1 (67 Rencord and 54 rencord-js). They cover subscriber order, callback deduplication, unsubscription during delivery, bounds, restart cleanup and the Rencord manager's account reset path. Four bootstrap fixture checks also passed.
- No catalog entry has been promoted on the strength of this bridge. Coverage remains 0 verified complete, 29 partial/unverified and 145 unsupported.

## Native relative timestamp rounding

DontRoundMyTimestamps now uses a single native rounding mode for chat and embed timestamp chips, relative edit timestamps, and the server member table. RustCord applies the toggle to its own formatter and preserves existing defaults when disabled. Tests cover past and future values, singular durations, and enable/disable across config reloads. The formatter uses RustCord's existing English strings and approximate month and year lengths. Exact upstream locale and threshold parity remain unverified. [Pinned upstream source](https://github.com/Vendicated/Vencord/blob/cc016948815d3eec824860949d1a53d7d428a807/src/plugins/dontRoundMyTimestamps/index.ts)

Windows library tests passed with Rust 1.99.1 (69 Rencord and 54 rencord-js). The ledger contains 0 verified complete, 30 partial/unverified and 144 unsupported entries.

## Candidate verification

- Windows demo at `20baa2e` delivered `CHANNEL_SELECT` to an imported subscriber. The first selection recorded channel 13. After the callback unsubscribed itself, the current channel switched to 12 and the recorded subscription result remained 13. [Windows run](https://github.com/7ejal/RustCord/actions/runs/47710386836)
- Windows demo at `e4568e0` re-rendered the same synthetic chat timestamp from 8 years ago to 7 years ago when DontRoundMyTimestamps was enabled, then returned to 8 years ago on disable. The artifact checksum matched. Windows CI passed 199 app tests with two ignored, in addition to 123 library tests and four bootstrap fixture checks. Linux and macOS CI passed at the same code revision. [Windows](https://github.com/7ejal/RustCord/actions/runs/47711058175) · [Linux](https://github.com/7ejal/RustCord/actions/runs/47711058249) · [macOS](https://github.com/7ejal/RustCord/actions/runs/47711058161)
- Linux CI's 75-second virtual-screen demo measured process RSS of 217 MB at 5 seconds and 231 MB at 75 seconds, with a 234 MB reported peak. This short sample does not establish long-running stability. [Linux memory check](https://github.com/7ejal/RustCord/actions/runs/47711058249)
