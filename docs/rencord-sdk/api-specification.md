# SDK API specification (proposed)

> Original design. For the expanded Vencord-derived v1 target use [native contracts](native-contracts-v1.md) and [store/event reference](store-event-reference.md); for implemented interfaces use [current API](current-api.md).

This document specifies desired contracts. Names and signatures below are
design-level Rust sketches; they are not currently implemented. Preserve the
existing Plugin trait during migration or add compatibility adapters.
Use actual Discord model types where safe, not duplicated fake models.

## A. Existing API compatibility

Current Plugin methods: meta, settings, start, stop, before_send,
before_edit, message_create, message_update, message_delete, typing,
reply_mention, message_actions, run_message_action. Cx contains me and settings.
Rencord currently stores an ordered Vec<Entry>. Preserve behavior and saved
IDs while adding richer context; migrate only when integration tests exist.

## B. Descriptor, registration and lifecycle

~~~rust
// Proposed contracts, not compilable current API.
pub struct PluginDescriptor {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub authors: &'static [&'static str],
    pub version: &'static str,
    pub category: Category,
    pub dependencies: &'static [Dependency],
    pub conflicts: &'static [PluginId],
    pub capabilities: &'static [Capability],
    pub events: EventMask,
    pub default_enabled: bool,
    pub scope: PluginScope,
    pub factory: fn() -> Box<dyn NativePlugin>,
}

pub trait NativePlugin: Send {
    fn start(&mut self, cx: &mut StartContext<'_>) -> Result<(), PluginError>;
    fn stop(&mut self, cx: &mut StopContext<'_>) -> Result<(), PluginError>;
    fn on_event(&mut self, cx: &mut EventContext<'_>, event: &Event<'_>)
        -> Result<(), PluginError> { Ok(()) }
}
~~~

StartContext provides validated settings, permitted service handles,
subscription registration and generation-scoped resource ownership.
StopContext permits cleanup but not starting new work. Manager alone owns
activation, grants, account identity and generation. Do not expose public
mutable Entry internals in new API. Keep registration metadata separate from
active instances. Plugin errors carry safe error category, plugin ID, hook and
optional diagnostic code; never raw auth, private message or request body.

Manager operations: inspect/list, resolve_dependencies, enable, disable,
restart, apply_settings, set_account, grant/revoke, dispatch, shutdown.
Mutating commands return a Result and structured status; never use invisible
default values to hide failures. Lifecycle status is distinct from config
desired_enablement. Start failure must not leave an active subscription.
Stop failure still invalidates resources and records failure.

## C. Typed Discord event dispatcher

EventEnvelope: monotonically increasing per-session sequence number, account
generation, event source (gateway/local/host), actual revision, typed payload.
Dispatch after store mutation so event and read views agree. Before-action
hooks are separate synchronous decisions, not ordinary broadcast events.

| Domain | Events to support and verify |
|---|---|
| Session | AccountReady, AccountChanging, AccountCleared, ConnectionChanged, Shutdown |
| Navigation | ChannelSelected, GuildSelected, RouteChanged |
| Messages | Created, Updated (before/after where available), Deleted (ID + authorized local state if needed) |
| Reactions | Added, Removed, Cleared |
| Channels | Created, Updated, Deleted, PermissionChanged |
| Guilds | Joined, Updated, Left |
| Members/roles | Added, Updated, Removed, RoleCreated/Updated/Deleted |
| Users | UserUpdated, ProfileUpdated, RelationshipChanged, PresenceChanged |
| Voice | VoiceStateChanged, ConnectionChanged, SpeakingChanged, StreamChanged |
| Read/notification | ReadStateChanged, MentionChanged, NotificationEmitted |
| UI/config | ThemeChanged, LocaleChanged, SettingsChanged, PluginHealthChanged |

Subscription APIs: static EventMask for normal hooks, optional dynamic
subscribe/unsubscribe with RAII token; auto-remove at generation invalidation.
Only permitted authorized event payloads. No arbitrary gateway dispatch and
no ability to forge system events. Local plugin-to-plugin messages, if needed,
use separate typed namespaced events with validated schemas and bounded queue.
Prevent re-entrant dispatch: queue follow-up actions after current pass.
Event delivery is not guaranteed for unknown/missing upstream data; represent
unknown explicitly.

## D. Authorized store views

Provide synchronous scoped views such as:

~~~rust
// Proposed signatures.
pub trait StoreView {
    fn current_user(&self) -> Option<UserView<'_>>;
    fn selected_channel(&self) -> Option<ChannelId>;
    fn selected_guild(&self) -> Option<GuildId>;
    fn user(&self, id: UserId) -> Result<Option<UserView<'_>>, AccessError>;
    fn channel(&self, id: ChannelId) -> Result<Option<ChannelView<'_>>, AccessError>;
    fn guild(&self, id: GuildId) -> Result<Option<GuildView<'_>>, AccessError>;
    fn message(&self, channel: ChannelId, id: MessageId)
        -> Result<Option<MessageView<'_>>, AccessError>;
    fn permissions(&self, channel: ChannelId) -> PermissionView;
}
~~~

Use actual crate ID types or typed wrappers over them with lossless conversion.
Known missing vs unauthorized vs not loaded must be handled without revealing
hidden existence; error design must not let plugins probe inaccessible IDs.
Views expose only relevant fields, not arbitrary mutable references or raw
auth. For large listings use bounded iterators/pages. Never initiate a
network fetch merely to satisfy a missing local getter. Host fetches require
explicit authorized operation, cancellation and normal rate limits.

| Store family | Minimum contract and examples |
|---|---|
| User/self | Current account ID, authorized display name/avatar and profile fields |
| Channel/guild | Visible list, selected IDs, loaded channel/guild metadata |
| Messages | Authorized loaded messages, replies, attachments, embeds, reactions |
| Members/roles | Authorized loaded members, role metadata, effective permissions |
| Relationships | Friends, blocked/ignored status, pending requests where available |
| Presence/activities | Locally known presence and activity metadata |
| Voice | Actual local connection state, known voice users, stream state |
| Read states | Unread/mention counts, last read where available |
| Emoji/sticker | Authorized available items, entitlement info, favorite ordering |
| Settings/theme | Read-only relevant preferences, current theme/locale |
| Navigation | Actual selected view and route |

Use revision tags to invalidate caches; do not fabricate online counts,
membership, permission or entitlement state. Never expose hidden-channel
metadata or inaccessible message history. Sensitive fields are excluded by
construction. Cross-account snapshots invalidated on logout/switch.

## E. Before-action hooks and conflict rules

BeforeSend and BeforeEdit receive a narrow working draft, not a raw backend
client. Plugins return Continue, Cancel(reason), or typed changes. Attachment
descriptors must be present before attachment-related hooks; cancellation
preserves original queued uploads and reply target. Validate content length,
permissions, flags and entitlements at host boundary. A failed hook does
not commit partially mutated state. Use copy-on-write or validated change set
when needed; benchmark common path.

BeforeTyping and BeforeReplyMentions return scoped policies. User's explicit
reply mention choice has final authority. Display changes must not mutate
authoritative Discord state. For message filtering, hide locally and preserve
normal store/read semantics. Deletion retention must be local, opt-in and
subject to permissions/privacy policy; no server-side deletion bypass.

Ordering: dependency constraints first, then documented priority, then stable
plugin ID. Cancel stops outgoing pipeline and gives an attributable reason.
Merge additive contributions; singleton overrides have explicit conflict rule
and manager diagnostics. Do not let an unrelated disabled plugin influence
rendering or network activity.

## F. UI and context menu extension contract

~~~rust
// Proposed typed contribution API, not current source.
pub enum UiSlot {
    MessageHeader, MessageBodyAccessory, MessageToolbar, Composer,
    AttachmentPreview, EmbedMedia, ReactionBar,
    UserProfile, MemberRow, ChannelRow, GuildRow, GuildFolder,
    DmRow, FriendsRow, VoiceHeader, VoiceUserRow,
    Notification, SearchToolbar, SettingsPage, AppStatus,
}
pub enum MenuTarget {
    Message { channel: ChannelId, message: MessageId },
    User { user: UserId, guild: Option<GuildId> },
    Channel(ChannelId), Guild(GuildId), VoiceUser(UserId),
    Attachment(AttachmentId), Emoji(EmojiId),
}
pub struct MenuItem {
    pub id: ActionId,
    pub label: String,
    pub enabled: bool,
    pub tooltip: Option<String>,
    pub danger: bool,
}
~~~

A contribution includes plugin ID, slot, stable local ID, priority,
optional target object ID and generation. Host-owned widgets: labels,
buttons, checkbox/switch, input/textarea, select/radio, bounded slider,
table/list, icon, color, tooltip, modal, toast, layout container.
Read-only views describe presentation; user callbacks produce a typed
PluginAction, not arbitrary direct access to app state. Action invocation
rechecks current activation, target, permission and capability before applying.

Define a renderer for each actually supported slot. Include keyboard/focus,
theme, DPI/scale, truncation, accessible labels and disabled-state handling.
Popup/menu lifetimes end on target invalidation, logout or plugin disable.
Limit text lengths, items per slot and UI refresh frequency. Avoid plugin
code in tight draw loops if cached typed contributions suffice. Complex custom
widgets may be implemented in reviewed Rust with a documented host interface,
not arbitrary HTML or React.

Menu providers: register targets and predicate, generate bounded items,
resolve action ID. Menu actions are namespaced and may request a typed host
action (copy, navigate, toast, confirm, send) with revalidation. Never create
a menu item for unauthorized actions.

## G. Commands and desktop services

Use a shared command registry for local commands, keybinds and UI actions.
Descriptor has name/ID, scope, args schema, validation, handler, capability,
help text. Commands are local unless user explicitly submits a permitted
Discord action; avoid slash-command collisions and respect native input focus.

Typed services:
- Clipboard: user-initiated copy/read, restricted MIME/size; no background harvesting.
- File picker/download: explicit user selection/destination, safe filenames and size limits.
- External URLs: HTTPS and validated scheme/host; retain native confirmation policy.
- Notifications/toasts: local and attributable; rate-limited.
- Navigation: permitted current account targets, no arbitrary native handles.
- Voice/audio: use actual voice controller and normal limits; no entitlement overrides.
- Media/image: existing native decoder/worker with size/time budgets.
- Network: explicit scoped destination allowlist and request schema; no arbitrary token-bearing requests.
- Storage: plugin/account namespace, quota, migration and clear-data command.
- Shortcuts/tray/window: host-owned; user-configurable, no global interception without permission.

Every service returns Result with explicit denied, unavailable, stale,
invalid, rate-limited, timed-out or failed outcomes. Validate at submission
and completion/application. Never use fake successful results on unsupported OS.

## H. Settings and persistence

Schema: stable key, label, description, kind, default, validation,
scope, requires_restart, optional dependency/visibility predicate. Add
integer/float range, enum, string max length, list and secret-reference
as needed; do not store secret material in plain plugin JSON. Validate
saved values before use; preserve unknown values for downgrade recovery.
Explicit migration from schema N to N+1 and tests for every supported migration.
Preview proposed change, validate, apply callback, persist atomically;
on callback/persistence failure rollback or report consistent recoverable state.
Settings changes use revision, not uncontrolled mutable maps.

Example configuration format (proposed; migrate old JSON without data loss):

~~~json
{
  "schema_version": 2,
  "plugins": {
    "ClearURLs": {
      "enabled": true,
      "schema_version": 1,
      "settings": {},
      "grants": []
    }
  },
  "theme": {},
  "accounts": {}
}
~~~

Persist preference and desired state, not live session objects or access
tokens. Never erase old config silently if parsing fails; retain corrupt file
for recovery and surface error. Separate large plugin data from preferences.
Write through one host persistence owner to avoid racing writes.

## I. Tasks, resources and diagnostics

Task API: submit named bounded work with activation/account generation,
deadline, cancellation token and permitted service request. Host controls
queue concurrency, per-plugin budget, result size and dispatch. Return a
handle; cancel on stop/logout/revoke. Use cooperative cancellation; invalidate
generation even if a worker returns late. Never block egui thread on task
completion. Timers use monotonic time, bounded count, no catch-up storms and
host scheduling. Cleanup applies to subscriptions, timers, jobs, UI, caches.

Diagnostics: expose per-plugin status, last safe error, starts/failures,
hook count and aggregate latency, outstanding resources, queue pressure.
Do not log private content, tokens or full URLs containing secrets.
Per-plugin memory is not reliably attributable in a shared native process;
label estimates or use controlled differential benchmarks, not invented
precise counters.

## J. Extension API stability

Public API versions are explicit and documented; built-ins compile against
same workspace version. Avoid promising stable Rust ABI or dynamic binary
compatibility. Introduce new slots behind tested feature gates if useful.
Document changed signatures, migration steps and compatibility adapters.
Every new API requires implementation, native callsite, unit test and
integration evidence before marked available.
