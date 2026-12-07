# Native SDK completion checklist — 2026-12-07

**Release gate: OPEN.** This checkpoint records real implementation and local
verification, not certification of the entire roadmap. No GitHub Actions
workflow was added, changed, or dispatched. CI is deferred until phases A–G
meet their acceptance criteria. Native Rust remains the architecture.

## Phase gates

| Phase | Implementation evidence | Unclosed acceptance work |
|---|---|---|
| A — Core | Existing typed lifecycle, schema/settings, storage, task/timer scopes and dependency validation; dependency preview/error reporting | Complete lifecycle/fault/rollback stress and compatibility audit |
| B — Stores/events | Scheduled event READY and live updates, unavailable-guild cleanup, authorized views, effective theme, preference confirmation/apply | Complete domain/event matrix; dialog interaction and mutation rollback verification |
| C — Commands/hooks | Typed local commands, reserved shortcuts, 11 context targets, grouped menu, scoped presentation and transactional message hooks | Complete live command/shortcut/menu/send/edit and selection coverage |
| D — UI | Native widget vocabulary, composer menu, message hover/header/accessory, profile, rail, member/friend/DM/group-channel rows, settings/status/voice/search/forum/sidebar, reaction/attachment; notice queue/actions | Dedicated toolbar, group-member row, style overrides, generic dialogs, layout/virtualization/accessibility and interaction matrix |
| E — Desktop | Consent-gated import/export/navigation, bounded approved public HTTPS provider using shared worker | Native chooser, OS notifications/window services, reviewed provider mock/failure/cancellation tests, remaining typed host services |
| F — Manager | Demo-only native fixture, category/version/dependency preview, validated lifecycle | Per-hook diagnostic detail, atomic bulk UX, long-running leak/isolation verification, final examples |
| G — Local | Real Linux executable, full workspace tests, offline Xvfb smoke and widget callbacks, Clippy, limited performance comparison | Formatting cleanup, dependency security audit, ignored device tests, complete native interactions and performance matrix; Windows/macOS local verification |
| H — CI | Intentionally untouched | All required platform builds, tests, security/format/lint checks, packaging and green final CI after A–G |

The [machine-readable checklist](sdk-requirements.json) retains all 27 SDK
requirements and all 18 direct-hook families. A passing workspace suite does
not automatically make a requirement verified. The detailed acceptance
matrix remains in [sdk-completion-plan.md](sdk-completion-plan.md).

## Implemented commits in this execution

- fdbc9ef — scheduled-event data retention and authorization.
- 7941c22 — scoped local message annotations and lifecycle cleanup.
- 9e194c0 — reserved shortcuts, grouped menus and all 11 contextual targets.
- 8ac043e — typed native widgets, extension surfaces and preference fixes.
- 373dd97 — scoped native notices and effective theme view.
- ffe4096 — confirmed file/navigation services and reviewed HTTPS provider.
- 34cc701 — demo-only fixture and plugin dependency preview.
- 8319be6 — bounded composer controls and synthetic callback traces.
- 86560a3 — optional scoped notice actions, severity ordering, DM/group-channel
  row decorations, and retention of dependency failures.

## Local native evidence

A disposable Debian trixie image supplies GTK, WebKitGTK, ALSA and native
build dependencies without installing packages on the production host.
Build containers have 2 CPU/8 GiB memory limits, isolated source/cache
mounts, and no network during compilation/tests. The Xvfb demo uses a
synthetic account, disposable HOME, software rendering and no network.

At code commit 8319be60863969230bd96dbb4e4154db25a03d06:

- Full desktop debug executable built successfully. SHA-256:
  fec51bc74abf8cf8c270e7992ec93063ba228fa5aa9410a654e98c361367b2de.
- Workspace tests: 57 Discord + 124 Rencord + 203 app + 134 voice + 1 doctest
  = 519 passed, zero failed, seven ignored (two app, four voice, one camera).
  Ignored tests were not changed or counted as passes.
- Workspace Clippy completed with warnings; not warning-free.
- Workspace rustfmt check failed (171 files reported formatting differences).
  No mass unrelated reformat or disabling of checks was performed.
- Offline demo at 1280x800 loaded READY. Screenshots showed native fixture
  contributions and the composer popup. A narrow-layout regression was fixed
  by moving composer controls into a bounded native menu. Real pointer input
  produced fixture toggle and text-field callback logs. Slash-command,
  preference dialog, notice-action and chooser interaction were not fully
  demonstrated in the running app.
- No dependency vulnerability audit completed; cargo-audit was unavailable.

Fixture reproduction (debug build, isolated demo profile only):
RUSTCORD_SDK_FIXTURE=1 rustcord --demo. The fixture is not registered in a
normal account, and never changes the production plugin registry.

### Latest code checkpoint: 86560a3

At 86560a3f8c9a2c0b0b25e08ccf2191ae812fde24 the full Linux desktop build
and workspace test suite ran again successfully: 57 Discord + 125 Rencord +
203 app + 134 voice + 1 doctest = **520 passed, zero failed, seven ignored**.
The new notice-action binding/expiry test accounts for the additional test.
Clippy completed with warnings. Debug executable SHA-256:
4835a22edffcf5bcc8d2a1b3ed14e8b629c4436edd797ddc3c888b87abfff688.
The native UI and performance measurements below remain evidence from the
earlier 8319be6 binary, not proof of new notice-action/DM-row interactions.

## Limited performance evidence

Three fresh offline demo runs per executable, identical 1280x800 Xvfb and
llvmpipe setup, fixture disabled, two CPU limit. Sampled process CPU jiffies
over eight seconds after six seconds of startup, and RSS at sample end.
Comparison is between 9e194c0 and 8319be6, not the original 9a13166 baseline.

| Metric (median) | 9e194c0 | 8319be6 |
|---|---:|---:|
| CPU, percent of one logical core | 3.0% | 3.0% |
| RSS, KiB | 234932 | 235744 |
| READY elapsed, ms | 401 | 393 |

RSS difference +812 KiB (~0.35%). Raw CPU ticks (100 Hz): baseline
24/23/24; candidate 24/24/25. Raw final RSS: baseline
234612/236048/234932; candidate 236480/235744/235148. No claim of a
complete regression gate: no frame-time percentile, active-plugin memory
stress, long soak, hardware GPU or cross-platform measurements.

## Remaining environmental and release limitations

- Windows: insufficient free space on the available desktop and no verified
  MSVC build environment; earlier cross-build stopped in native Opus/header
  tooling. No Windows executable certified here.
- macOS: no local build/test environment available.
- Production packages, services and real Discord accounts were not modified.
- Reviewed Rust plugins are trusted compiled code, not an arbitrary-code
  sandbox. Host APIs enforce their own grants/authorization; no unsupported
  promise of process isolation or unrestricted Vencord patch compatibility.
- Public HTTPS provider supports only reviewed GitHub public metadata, not
  arbitrary authenticated REST, and no external request was sent in tests.
- No CI or release artifacts published. CI must remain last.
