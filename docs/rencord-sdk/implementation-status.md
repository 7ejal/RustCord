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
