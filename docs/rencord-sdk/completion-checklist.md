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

## Follow-up checkpoint after b1c05c2

All changes were committed to implementation/native-sdk without touching or
dispatching CI. No additional catalog ports. The 27 requirements and 18
direct-hook family gates remain intact.

| Commit | Change |
|---|---|
| 40f4934 | Dedicated workspace rustfmt commit (170 changed files) |
| f27d5ed | Transactional confirmed dependency-enable batch and rollback tests |
| 4db8382 | Per-hook metrics, batch disable and authorized group member row |
| 87ee6f6 | Reviewed Clippy fixes (33 files); preserve platform-specific and restricted activity behavior |
| 2d546ed | Patch vulnerable serde_json, url and cookie dependencies |
| 6743159 | Draft selection, generic native dialogs and window attention |
| d42c162 | Dedicated native composer toolbar and bounded local style tokens |
| dad17b6 | Consent-gated OS notifications and validated public provider responses |
| 953437e | Accessibility XML adapter uses quick-xml 0.41.0, preserved upstream MIT license |

Current code checkpoint 953437ef2098cd185f477cc8783f0f10e20e5b71.
Isolated Linux debug executable SHA-256:
627226725d017e9c3453918f2f7d7ba02636cd2095be9427698dfd8ee47e0bd4.

- Full Linux build and locked workspace suite: 57 Discord + 130 Rencord +
  206 application + 134 voice + 1 doctest = **528 passed, 0 failed,
  7 ignored** in the default suite. Separate standalone vendored zbus_xml
  tests: 2 passed. No tests disabled or counted as passing when ignored.
- Workspace rustfmt check and git diff whitespace check pass.
- Strict Clippy run at dad17b6 failed: 29 voice errors and 4 Discord errors
  before all targets could be checked. Remaining application diagnostics
  have not been certified. No global lint suppression.
- cargo-audit installed in isolated build cache. Initial 8 vulnerabilities,
  4 after registry patch updates, 2 after the real XML parser upgrade.
  Current lockfile still contains RUSTSEC-2026-0387 (crypto-bigint 0.5.5)
  and RUSTSEC-2026-0620 (curve25519-dalek 4.1.3), plus 11 unmaintained and
  one unsound advisory warning (glib 0.18.5). Security gate fails.
  The crypto findings require compatible upstream cryptography/MLS upgrades
  and regression testing, not a lockfile override or advisory suppression.
- At dad17b6 the real offline Xvfb demo reached READY (390 ms in one
  smoke run), rendered the dedicated toolbar and channel menu, dispatched
  fixture notice and dialog commands via pointer input, and displayed
  the dialog-submitted notice after typing and submitting synthetic text.
  Evidence filenames: demo-dad17b6-dialog.log, toolbar-dad17b6.png,
  channel-menu-dad17b6.png, dialog-dad17b6.png, dialog-submit-dad17b6.png.
  These are local verification files; they are not release artifacts.
  No real account, credentials or external HTTP service was used.
- New provider mock tests passed for malformed/private/mismatched and
  oversized response, non-200/redirect, cancellation and slow body deadline.
  Tests exercise the same response parser/reader as production.
- Original 9a13166 benchmark remains outstanding. The earlier limited
  comparison against 9e194c0 cannot substitute for the requested baseline.

### Unclosed gates

A: full lifecycle/failure-injection matrix, mixed atomic manager operations
and long-running resource ownership. B/C: all store/event domains and
native shortcut, command, send/edit, selection, preference and context
target interaction tests. D: complete UI variants, focus/accessibility,
virtualization/measure/paint, styles/theme revisions, actionable badge and
remaining direct-hook coverage. E: native chooser and notification delivery,
typed own-media actions, platform tests and service revocation/failure
matrix. F: final API reference/examples and manager stress. G: strict lint,
crypto and unsound dependency remediation, debug/release full matrix,
remaining ignored tests, original-baseline active/idle/frame and memory
soak performance evidence. H: final CI only after these local gates close.

No requirement is marked verified merely because the broad suite passes.
The next reproducible security task is to inspect the actual locked crypto
dependency paths (cargo tree --locked -i crypto-bigint@0.5.5 and
cargo tree --locked -i curve25519-dalek@4.1.3), upgrade the compatible
HPKE/MLS/ECDH/signature stack in an isolated snapshot, run the complete
voice and workspace tests, and rerun cargo-audit without ignores.

### Supplemental ignored-test and original-baseline evidence

At 953437e, all six runnable ignored tests passed in an isolated container:
voice resampling_cost, list_devices, rnnoise_cost, echo_cancellation_cost;
application render_files (synthetic moving circle, actual contact sheet
produced) and talks_to_a_running_registry (isolated Node memory registry,
loopback only). No production registry was used. Camera test remains
unexecuted: it opens a real camera and no such device is available in the
isolated environment. The default suite still reports seven ignored; these
six supplemental passes are separate. Totals: 528 default workspace tests,
6 supplemental tests, 2 standalone XML tests = 536 passes, zero failures
in these successful test runs. Debug-mode audio cost measurements are not
release performance certification.

Requested original baseline comparison: both 9a13166 and 953437e built
with the same toolchain, isolated Debian image, two CPU limit and debug
profile. Three fresh synthetic demo runs each, 1280x800 Xvfb, llvmpipe,
fixture disabled, no network; sample eight seconds after six seconds of
startup. Actual medians:

| Metric | Original 9a13166 | Candidate 953437e |
|---|---:|---:|
| CPU (% of one core) | 3.000 | 2.875 |
| RSS (KiB) | 235400 | 237280 |
| READY (ms) | 394 | 395 |
| Median of reported frame CPU means (ms) | 11.56 | 16.72 |

Raw CPU percent: 3/2.875/3 vs 2.875/2.875/2.75. Raw end RSS:
236768/235400/234896 vs 238244/236692/237280 KiB. RSS changes over
sampling window: -332/-236/+240 vs -244/+216/-356 KiB. READY:
390/394/400 vs 395/414/392 ms. Frame CPU report means:
11.56/10.09/12.65 vs 16.72/11.14/17.42 ms. The higher frame-CPU means
require investigation; three means are not frame-time percentiles or
proof of a meaningful sustained regression. No release build, active
scrolling benchmark, multi-plugin load/unload benchmark or long soak
certified. Raw comparison CSV and logs retained in the local isolated
build evidence directory. Release and CI gates remain open.

Baseline debug binary SHA-256:
9a88a14355c7bb029158eaa1b0cebc353199875b61d55e422a9503e8edf6569f.

### Windows personal test build at 2019cc5

Exact source commit 2019cc54f4ce85a0049ef4a87235e114a473f61d,
locked Windows x86_64-pc-windows-msvc release build on the existing
Linux cross-build cache; opt-level 3, thin LTO disabled, 16 codegen
units, no incremental compilation. No source changes for the package.
Cross-build-only fixes: Windows SDK Intsafe.h case alias, explicit
SSE4.1 flags for the Opus per-ISA translation units, and host-derived
libm linkage resolved via the genuine MSVC CRT import library.
Portable executable PE32+ AMD64 GUI, 49,660,416 bytes, SHA-256
9dadf0a054e284fe4a7905df8be7c33499f765309b561b223760d41ba96c293b.
Archive SHA-256 e2893a06bdccfb867d20ba72d0d85cc33e53fd4b4a5c733e33d3ce8009af7f8d.
Includes official VC++ x64 redistributable and demo launcher.
Actual Windows desktop smoke: hashes matched, installer signature
Valid (Microsoft Corporation), installed vcruntime140 and
vcruntime140_1 version 14.51.36247.0. Executable launched with --demo,
window RustCord (demo) had a nonzero native window handle and remained
responsive after three additional seconds. No production account used
or runtime installer executed. Demo left running for personal testing.
This is not a Windows full workspace test or official release; remaining
cryptographic advisories and full cross-platform acceptance are open.
CI unchanged.

At the subsequent resume, strict Rencord Clippy's two remaining test
diagnostics were corrected using the existing Events type alias and
contains_key. Targeted strict lint and SDK tests passed.
