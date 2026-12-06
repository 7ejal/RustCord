# Verification, security, performance and release policy

## 1. Evidence rules and catalog ledger

Use catalog-ledger.json as durable tracking, not an implementation count.
Initial seed contains 174 names from the previous pinned catalog inventory
and 20 declared baseline Vencord mappings (22 built-ins total). It does not
claim a fresh upstream behavioral audit. For each entry fill:
source_commit and source_paths, audit_status, feature records with behavior,
settings and defaults, dependencies, required native APIs, applicability,
implementation references, tests, platform, verified result and exceptions.
Attach exact commit SHA and CI/artifact/run or test file/case IDs.

Statuses:
- unreviewed: source behavior not individually reviewed on this branch;
- unsupported: no native implementation;
- partial_unverified: some actual implementation but missing required evidence;
- verified: all applicable audited features satisfy acceptance gates;
- justified_exception: precise inapplicable/restricted behavior with
  evidence and alternative assessment; count separately, not verified.

A row may be audited yet unsupported. Track per-feature states and aggregate
without inflating. A plugin with an unresolved applicable feature cannot be
verified. A safe partial native alternative is not full parity. Invalidate
evidence when source, settings, API behavior or target platform changes.
Keep previous evidence as history with superseding revision, not deletion.

## 2. Test layers

| Layer | Required cases |
|---|---|
| Pure feature unit | upstream-derived cases, defaults, invalid input, boundaries, exact transforms |
| SDK unit | registration, duplicate IDs, graph cycles, lifecycle, settings, rollback, panic |
| Store integration | real app adapter, revisions, missing vs denied, no hidden data, account changes |
| Event integration | ordering, subscriptions, unsubscribe, coalescing policy, queue pressure, reentrancy |
| Host actions | validation before submission/application, stale generation, denial, rate limits |
| Persistence | legacy migration, restart roundtrip, unknown fields, malformed data, failed atomic replace |
| UI | real egui slot, hover/click/menu/focus, toggle/settings, accessibility and theme/DPI |
| Plugin combinations | deterministic conflicts, dependency ordering, compatible behavior |
| Async/resources | deadlines, cancel, cleanup, stale worker completion, timer/job quotas |
| End-to-end demo | actual Windows executable and real UI actions with synthetic account/data |
| Live authorized | login, message/edit/reaction, profile/navigation, voice/media, reconnect and logout |
| Long-run | compatible fleet repeated enable/disable, event bursts, resource counts, idle/active |

Use deterministic unit clocks/fixtures, but tests that depend on actual host
rendering must exercise real host integration. Mock a provider/network
boundary for deterministic behavior only; do not claim real external
provider/Discord validation from mocks. Skipped tests require a reason and
cannot satisfy a required acceptance gate.

## 3. Threat model and review

Compiled Rust built-ins are trusted source reviewed with app. A native
plugin is not a security sandbox. A panic may be caught; memory safety
violations, aborts, deadlocks and resource exhaustion cannot be fully
contained in-process. Do not promise untrusted DLL safety or forced
termination of arbitrary synchronous Rust. No arbitrary source loading.

Mandatory review: direct fs/process/network calls in plugin modules, raw
Discord client access, token handling, logging, hidden data, secret storage,
unsafe blocks, dependency provenance, side effects on enable/disable.
Capability policy is checked at SDK/host boundary; reject stale account/
activation/target actions. Restrict data to authorized store views. Do not
invent permissions or bypass entitlements. User-facing consent for sensitive
network/clipboard/storage/desktop operations; revoke cancels pending tasks.
Use bounded queues, payload sizes and storage quotas. No secret values in
logs or diagnostic reports. Do not touch production account/profile by
default in tests.

Test adverse cases: panicking handler before/after mutation, malformed
settings, duplicate registration and invalid dependency, stale UI click
after disable, permission loss between render and action, account switch
mid-task, queue overflow, cancellation races, denied network/file access
through SDK, invalid URL, path traversal in scoped storage, corrupted
config, interrupted replacement, repeated resource allocation/release.
Review any legitimate native implementation of privacy-sensitive upstream
features for user authorization and retention behavior.

## 4. Benchmark protocol

Measure a pinned clean baseline and final candidate, same hardware, OS,
driver, power mode, resolution/scale, build profile, commit, demo dataset
and window focus. Record CPU model/logical cores and test environment.
Use release binaries, avoid other interfering workloads, repeat at least
five times; warm up and use median/p95 where sample size supports it.
Record raw measurements and units, not just a percentage claim.

| Metric | Measurement |
|---|---|
| Startup | Process launch to first painted usable demo window, not first process handle |
| RAM | Private working set, working set and process-tree total; note shared memory limitations |
| Idle CPU | Settled five-minute sample, normalized to one core and total machine separately |
| Active CPU | Repeat deterministic scroll/search/compose/message-event scenario |
| Frame responsiveness | p50/p95/p99 frame time and long-frame count; input-to-visible response where possible |
| Dispatch | Events/sec and latency distribution with disabled/one/compatible fleet |
| Plugin overhead | Controlled difference vs all disabled, per-feature workload; no false exact heap attribution |
| Lifecycle | Enable/disable/restart time, task/listener/timer counts |
| Stability | Repeated lifecycle cycles, prolonged idle and active traffic; compare RAM trend |
| Binary size | Executable byte size and compressed artifact size, same profile |
| Voice | Authorized call/reconnect/media regression; latency/underruns where existing instrumentation permits |

Recommended provisional budgets (review against measured baseline):
all-disabled no extra background work and negligible memory; median idle
CPU regression <= 1 percentage point on one-core basis; startup median <=
10% above baseline; p95 frame time <= 10% above baseline on same workload;
no sustained unbounded growth in long-run tests; no disabled resource
retention. These are proposed release gates, not measured results.
If a budget fails, investigate profile, optimize or document user-visible
tradeoff and revise gate explicitly; do not change measurement to hide a
regression. Resource quotas and cancellation verified independently of timing.

Benchmark scenarios: all plugins disabled; existing 22 enabled in compatible
groups; each migrated plugin alone; compatible full fleet by scenario;
stress event flood and repeated lifecycle; account switch and stale job;
application restart with saved config. Full fleet does not mean enabling
incompatible or permission-restricted features.

## 5. CI and Windows verification

Use existing supported Rust toolchain and lockfile. Add SDK test jobs and
artifact checks as needed. Run cargo fmt, clippy, locked library tests,
app tests, dependency advisory/license checks and cross-platform builds.
Record existing warnings separately; fix meaningful new warnings without
silencing assertions. Do not disable tests for green CI. OS-specific
unsupported tests must state why.

Build release portable Windows executable; include license/notice,
changelog, checksum and commit identity. Verify SHA256 after download
before launching. Use a separate output directory and isolated demo data,
do not kill existing instances or overwrite configuration. Confirm actual
painted native UI and test:

- Startup and clean shutdown; existing client unaffected.
- Plugin list/search, toggles, settings, dependency/capability controls,
  persistence after restart, failure recovery and disabled states.
- Real message/composer/attachment/menu/tooltip/profile/voice list actions
  for each applicable feature. Capture evidence without private content.
- Keyboard, focus, scale/theme and responsiveness.
- Authorized test account login, real message/edit/reaction, permission
  enforcement, voice/media, reconnect/logout if available. If not available,
  record as unverified; never claim live parity.

Keep demo and live results distinct, with commit/artifact hashes.
No background testing claims unless a real job exists. No stable publish
while required verification is missing.

## 6. Release gate and final report

Required: catalog feature resolution, SDK contracts implemented and used,
all original plugin regressions passing, native manager tested, no
translator/plugin web-client mode, permission and account isolation
verified, acceptable performance, no release-blocking bugs, Windows build
and actual app verification, required platform CI green, compatible license
and notices. Use authorized live environment for required live behaviors;
record genuine unavailable tests as blockers, not passes.

Changelog: SDK version/API changes, plugins verified, new features,
migrations, behavior differences, justified exceptions, known limitations,
security and performance results. Publish stable release only with
verified executable, SHA256, provenance and approved licensing.

Report: catalog total/audited/verified/partial/unsupported/exception counts,
feature-level evidence, SDK API coverage numerator/denominator, tests
passed/failed/skipped, demo vs live results, benchmark comparison, release
commit, CI runs, artifact and release links. No percentages without a
defined denominator; no guessed CPU/RAM values.
