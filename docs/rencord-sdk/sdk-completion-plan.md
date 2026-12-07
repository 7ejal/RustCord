# SDK-only implementation plan and completion gate

## Current decision

Finish the shared SDK before further catalog ports. All tasks below apply
to APIs, host integration, synthetic test fixtures and migration/regression
of existing built-ins. The old catalog milestones in implementation-plan.md
are deferred. Do not add Vencord plugin implementations to claim SDK progress.

Baseline: 9a13166a4510a34cfe0ede9c96360e2baf948bb6, 99 Rencord + 57 Discord
library tests + 2 isolated actual-Store adapter tests (158 total). That is
previously measured evidence, not a new test run. Native app compilation
and full OS verification are outstanding. The documentation commit does
not change code or test results.

## Definition of done

Every in-scope requirement has a real contract, implementation, authorized
native callsite (when host integration applies), fixture tests, documented
limits/failure modes and a verified result. Source-only wiring is not
certification. Use test fixtures rather than additional catalog ports.
A requirement may be excluded only when the reason and safe native
substitute are documented, not because implementation is difficult.

The 18 direct-hook families in [direct patch reference](direct-patch-reference.md) are mandatory subgates of their parent SDK requirements for applicable supported behavior. The [direct patch inventory](direct-patch-inventory.json) routes all 135 flagged entries; each family must have fixture and host-callsite evidence or a justified exclusion. Inventory routing does not establish plugin parity. No new catalog ports are required to pass the SDK implementation gate.

Track the 27 requirement IDs in sdk-requirements.json. The state moves from
partial/missing/implemented-unverified to verified only after the relevant
tests and integration gate pass; evidence must record commit, environment,
command/test, outcome and remaining caveats. Do not assign a percent from
test counts or unweighted task counts.

## Implementation sequence

| Phase | Deliverables | Dependencies | Exit |
|---|---|---|---|
| A — lifecycle and settings | SDK-01, 02, 15, 24, 25, 26 foundations | Existing manager and scoped storage | Transactional config, validated schema, lifecycle/ownership, errors, compatible existing built-ins |
| B — read and event contract | SDK-20, 18 | A | Authorized getters/pages, explicit event sources, invalidation and account tests |
| C — commands/actions | SDK-03, 04, 05, 19 | A, B | Typed args, local commands, scoped targets, message click/edit/send and presentation update |
| D — native UI | SDK-06–12, 23, 16, 17 | B, C | Actual slots and shared widgets, theme/measure/paint/cleanup tests |
| E — host services | SDK-13, 14, 21, 22 | A, C, D | Notice/notification, chooser and bounded consented service paths; unsupported platforms explicit |
| F — manager/docs | SDK-26, all | A–E | Search/categories, filters, bulk preview, errors, reference and compilable fixture examples |
| G — final verification | SDK-27, all | A–F complete | Manual CI, native OS tests, regression and performance evidence; no stable claim before gates |

Dependencies are engineering order, not optional requirements. Work in
small source/test/documentation commits and push normal non-force updates
to implementation/native-sdk. Do not modify production services on
main-server. Run local library and headless tests per change; final full
CI is user-directed and remains manual-only until implementation closes.

## Acceptance test matrix

| ID | Minimum specific acceptance evidence |
|---|---|
| SDK-01 | Duplicate/invalid schema and ID rejection; missing/cycle/conflict/optional dependency tests; deterministic start/stop; failure rollback; panic cleanup; account switch; desired vs runtime state |
| SDK-02 | Wrong type/range/default; per-account isolation; migration forward/rollback; atomic batch save failure; exactly-once change callbacks; reactive conditions; restart preference |
| SDK-03 | Typed args/defaults/choices/required validation; local slash suggestion and execution; subcommand; shortcut focus/conflict; no unintended Discord submission |
| SDK-04 | Fixture action in each target family; stable menu group ordering; token cannot cross account/target/generation; revocation/disappearance denied |
| SDK-05 | Draft and edit transactional cancel/panic; attachment/reply metadata visible; message-click fixture; final authorization check; bounded deferred behavior if supported |
| SDK-06 | Native composer toolbar in main and thread/reply context; tooltip/selection; no render side effect; disable removes controls |
| SDK-07 | Actual hover toolbar fixture; correct message target; no layout overflow; stale message denied |
| SDK-08 | Native accessory fixture; virtualization measurement/paint agreement; long text/height limits; no stale overlay |
| SDK-09 | Inline header decoration; name/header measurement matches paint; multiple plugins stable ordering |
| SDK-10 | Guild and friend/DM row fixtures; fixed row layout; correct visible member; no hidden member leakage |
| SDK-11 | Profile badge fixture; tooltip and action; visible target only; distinguish from official Discord badges |
| SDK-12 | Rail top/bottom fixture; deterministic ordering; account switch and disable cleanup |
| SDK-13 | Notice queue bound, dedup, action, dismiss, expiry, origin and lifecycle cleanup |
| SDK-14 | Local toast and OS permission handling; privacy/quiet settings; history/dismiss; rate bound and unsupported backend |
| SDK-15 | Atomic multi-key writes; update/delete/list; limits; persistence failure; data migration; user purge; current-account and permission boundary |
| SDK-16 | Plugin-owned style and semantic tokens; contrast/motion; no global override; cleanup |
| SDK-17 | Effective theme view; theme revision event; host theme import validation; theme switch without stale render cache |
| SDK-18 | Typed preferences allowlist; read and supported change path; denied write; normal host consent/authorization; no credential access |
| SDK-19 | Authorized local display overlay/invalidation; source message unchanged; deleted/hidden target denied; stop/account cleanup |
| SDK-20 | All required domain views and event families; positive/negative visibility; stale and unknown data; stable paging; ordering and scope; actual Store adapter |
| SDK-21 | Reviewed desktop action tests; file chooser cancellation, type/size bounds and user-selected path; OS permission; revocation before effect; no raw filesystem/process API |
| SDK-22 | Mock HTTP provider, allowlist, consent, timeout/response bounds and redirect policy; no ambient credentials; typed Discord host action auth; no live external transfer in fixtures |
| SDK-23 | Widget vocabulary, stable IDs, labels/tooltips/focus, dialog confirm/cancel, layout bounds, command-based actions; real native fixture |
| SDK-24 | Local export/import with preview, schema compatibility, malformed/oversize inputs, preservation of data; no grant escalation or credentials; cloud out of v1 |
| SDK-25 | Job/timer quotas, deadline, cooperative cancellation, stale result rejection, callback contexts and idle behavior; no per-plugin threads |
| SDK-26 | Manager filters/categories/bulk dependency preview, status/errors/permission controls; accurate hook stats, bounded logs, no false memory attribution; documentation examples compile |
| SDK-27 | Linux/macOS/Windows library and app builds/tests; actual isolated demo UI fixtures, benchmark comparison, release artifact checksum and clean git state |

## Verification protocol

1. Local: cargo test --locked -p rencord -p discord --lib; add doctests and
   integration tests for real fixtures. Run cargo clippy for relevant targets
   and git diff --check. Preserve actual output; distinguish warnings.
2. Headless: compile actual Store and adapter in reproducible repo-owned
   harness (current scratch harness shims presentation helpers). Add
   fixtures for no account, hidden channels, stale messages, private thread,
   roles, pagination, permissions, target invalidation. No real credentials.
3. Final CI: update dedicated native-sdk.yml to build and test desktop
   app on Linux, macOS and Windows with platform-specific dependencies
   on disposable runners, plus library matrix and doctests. Only dispatch
   once implementation gates A–F close. Current workflow has full app
   build/test on Windows only; Linux/macOS app coverage is not yet present.
4. Native smoke: isolated demo profile, no production account, tray,
   updater or credential-store interference. Exercise all shared UI slots
   with test fixture contributions, toggles, settings, action rejection,
   dialogs and notifications. Record screenshots/checks as appropriate.
   Demo is not a network sandbox; use synthetic/mock service fixtures.
5. Performance: compare exact code baseline and candidate on same OS,
   machine, build profile and synthetic data. Record startup time, idle CPU
   (one-core normalized), RSS/PSS as applicable, frame p50/p95, queues and
   repeated enable/disable memory behavior. At least three repeated runs;
   report variability and raw measurements. Provisional guardrails from
   original design: idle CPU increase <=1 percentage point, startup/p95
   frame <=10% regression, no unbounded growth, no background work when
   all disabled. Investigate breaches, do not hide them by averaging.
6. Regression: existing plugins, native login/reconnect, messaging,
   attachment drafts, voice, settings and theme functionality. Real
   account smoke only with separate explicit authorization and safe scope;
   do not claim live-server verification from demo results.
7. Release gate: source revision matches tested artifacts, checksums,
   review licensing/security and document unsupported surfaces. SDK
   completion is separate from catalog parity and a public stable release.

## Final report format

Commit and branch; SDK-01 through SDK-27 statuses with evidence;
actual test counts and CI jobs/results; native demo coverage; benchmark
comparison; failures/warnings/blockers; explicit exclusions; remaining
tasks if any. Never use "complete" when an in-scope requirement or
verification gate remains unverified.
