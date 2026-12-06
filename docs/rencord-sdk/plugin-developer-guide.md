# Native plugin developer guide

Status: baseline usage is real; proposed SDK examples are not implemented yet.
Contributors should follow the implementation plan, not assume the new types
already exist.

## 1. Existing baseline example

A current plugin is a Rust type implementing rencord::Plugin, registered
inside crates/rencord/src/plugins/mod.rs::builtin(). Example:

~~~rust
use crate::{Cx, Plugin, PluginMeta};
use discord::model::OutgoingMessage;

pub struct UppercaseExample;
impl Plugin for UppercaseExample {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: "UppercaseExample",
            name: "Uppercase Example",
            description: "Uppercases outgoing message text.",
            authors: &["RustCord contributors"],
            vencord_equivalent: None,
            default_enabled: false,
        }
    }

    fn before_send(&mut self, _cx: &Cx, message: &mut OutgoingMessage) -> bool {
        message.content = message.content.to_uppercase();
        true
    }
}
~~~

This demonstrates actual baseline trait shape; it is documentation, not a
registered plugin. In the improved SDK, registration metadata and factory
move into a descriptor; draft mutation becomes a validated hook output.

## 2. Target development workflow

1. Choose catalog entry, pin upstream source commit and inspect all relevant
   source, settings, helpers and patches. Describe intended behavior without
   copying incompatible source. Check permissions and applicable platforms.
2. List dependencies, native surfaces, store fields, event interests and
   required capabilities. Prefer existing extension APIs. If missing, implement
   one reusable host hook with tests and document the contract.
3. Implement a small Rust module for feature logic. Pure functions for data
   transforms; typed contributions for presentation. No direct backend/token
   access and no ad hoc plugin-ID tests in app UI unless explicitly transitional.
4. Register stable ID, metadata, category, settings, event interests,
   dependencies, capabilities, factory; default off unless justified.
5. Implement start/stop only for resources actually used. Use scoped task/
   subscription handles. Do not spawn unmanaged background threads.
6. Test pure behavior and settings, then the manager and actual native UI
   callsite. Test enabled, disabled, restart, account change, conflict and
   error cases. Test authorization/entitlement checks and cleanup.
7. Update ledger with exact evidence, source references, limitations and
   applicable test platform. Commit code + tests + docs together.

## 3. Proposed plugin module convention

~~~text
rencord-plugins/src/
  messages/
    text_replace.rs
    no_reply_mention.rs
  appearance/
    image_filename.rs
  voice/
    call_timer.rs
  privacy/
    silent_typing.rs
  lib.rs
~~~

Use grouped modules, not 174 workspace crates; split only when build
isolation or independent distribution requires it. Until the crate split,
put implementations inside existing crates/rencord/src/plugins. Keep
public SDK independent from built-in plugin code.

Each plugin module should include:
- Behavior requirements and upstream source reference.
- Descriptor and factory.
- Typed settings schema with stable keys.
- Feature logic and actual integration hooks.
- Unit tests and pointers to integration/UI tests.
- Explicit limitations when native behavior differs.

## 4. Example design: ImageFilename

Requirements: hovering supported image/media surfaces displays the filename;
option displays full original URL; media providers with no meaningful
filename follow documented native behavior. Exact upstream behavior must
be inspected at the pinned revision.

Use ImageHover contribution slot or typed tooltip provider. Host supplies
authorized attachment/embed URL only. Pure function parses URL and returns
bounded display text. Do not fetch URL or send it externally. Settings
showFullUrl defaults according to audited upstream specification. Host
renders tooltip on actual image surfaces using native theme. Test extensions,
case, query strings, malformed URLs, GIF provider host boundaries, file
URLs, disabled setting and real tooltip appearance. Document whether all
surfaces are covered. Do not mark complete if galleries/embeds remain untested.

## 5. Example design: SilentTyping

Hook BeforeTyping with selected channel context; return a scoped suppression
policy. Explicit setting for channel exceptions where applicable. No extra
network requests. Tests: enabled vs disabled, exception list parsing,
account switch, actual backend command suppressed only when intended,
normal sending unaffected. Any upstream toggle, composer icon or context
menu behavior requires actual native control and separate evidence.

## 6. Example design: Translate

Use a typed user-initiated translation action, provider configuration and
host-owned authorized network service. Confirm destination, what text will
be sent and privacy implications. No background export of messages or
implicit transmission unless explicitly configured and authorized. Provider
credentials must use an appropriate secret store, not log or plain JSON.
Bound input size, concurrency, retries and response; ignore stale results on
account/target/activation change. Use test provider for deterministic unit
tests, real authorized provider smoke test if available. Never label an
external browser search shortcut as full in-app translation.

## 7. Testing and debugging

Use deterministic fixtures built from synthetic Discord models, not real
tokens/messages. Inject clocks, service fakes and cancellation points at
defined boundaries; test real native integration separately. Example
target tests:

~~~text
enabled feature behaves as expected
disabled feature leaves baseline unchanged
settings default and migration roundtrip
invalid setting rejected without silent mutation
dependencies and conflicts resolved deterministically
account switch clears stale state and pending results
panic/error isolates plugin and preserves host state
resource counts return to baseline after disable
real UI renders control and applies correct action
~~~

Useful commands (verify workspace package names and platform prerequisites):

~~~sh
cargo fmt --all -- --check
cargo test --locked -p rencord
cargo clippy --locked -p rencord --all-targets
cargo test --locked -p rustcord --bin rustcord
cargo build --locked --release -p rustcord
~~~

Run native demo with isolated profile only after isolation is implemented
and verified. Do not run baseline demo against an existing active profile
without checking paths and instance handling. Use CI for missing platform
dependencies; do not install packages onto production infrastructure as a
shortcut.

## 8. Review checklist

Reviewer checks source license/credit, correct upstream behavior, all
applicable settings, narrow authorized data, typed extension reuse,
deterministic interactions, bounded work, cleanup, migration and native UI
evidence. Check disabled paths and no new core dependency on a plugin module.
Reject stubs, inert controls, fake data, registration-only claims and
untested parity. Review new dependencies and release notices.

Do not publish native third-party binaries or present this as safe arbitrary
code loading. Compiled-in plugins are part of the trusted application.
