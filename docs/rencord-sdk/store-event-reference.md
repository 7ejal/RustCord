# Store and event reference — SDK-20

## Contract

Reference: pinned Vencord cc016948815d3eec824860949d1a53d7d428a807,
src/webpack/common/stores.ts. This is an inventory and native mapping,
not a promise to reproduce Discord's private internal implementation.
Baseline 9a13166. StoreView is borrowed, read-only, scoped to the
current account and host-visible authorized data. Never fetch on query.
None means missing or unauthorized; do not infer absence from None.
Paginated collections have 100-item maximum, exclusive snowflake
cursor, no snapshot guarantee. No full-store cloning or hidden IDs.

Legend: present = initial native getter; extend = additional fields or
events/collection still needed; host = existing application data must
be exposed through a reviewed typed adapter; excluded = no direct
plugin access, but a safe narrow substitute may be needed.

## Upstream store families

| Upstream exports | Native data and scope | Status and required work |
|---|---|---|
| MessageStore, ReferencedMessageStore, EditMessageStore | Visible loaded messages, current draft/edit, visible reply reference | Extend MessageView with authorized metadata, reactions, attachments, edits; no deleted or stale cache |
| ChannelStore, GuildChannelStore, SelectedChannelStore, SelectedGuildStore, ChannelSectionStore | Known visible channels, current guild/channel and sidebar sections | Present; add safe metadata, navigation and typed revisions |
| GuildStore, SortedGuildStore, GuildRoleStore, GuildMemberCountStore, GuildMemberStore, ChannelMemberStore, ThreadMemberListStore | Known guilds, roles, loaded members and counts in visible contexts | Present in part; owner/count/order and bounded visible membership queries |
| PermissionStore | Effective permissions for an authorized target | Present; typed permission checks and unknown-data fail-closed |
| UserStore, UserProfileStore, UserProfileSettingsStore | Known users, host-loaded visible profile, own display preferences | Extend UserView, add scoped profile metadata; no arbitrary lookup or private profile fields |
| AuthenticationStore, SessionsStore | Account identity and connection state only | Excluded raw credentials/sessions; lifecycle state and current-user substitute |
| ApplicationStore, ApplicationCommandIndexStore, AuthorizedAppsStore | Host-visible app/command metadata and own approved settings | Host; no bot secrets, OAuth tokens, arbitrary command impersonation |
| ReadStateStore, GuildReadStateStore | Visible read/mention state | Present; add aggregate unread and change notifications |
| PresenceStore, SelfPresenceStore, RunningGameStore | Authorized presence and own current activity | Present in part; no hidden presence, background tracking or process enumeration |
| RelationshipStore, FriendsStore, PrivateChannelSortStore, MessageRequestStore, UserAffinitiesStore | Own known relationships, visible friend/DM order and request state | Extend; no private affinity scores or speculative data |
| VoiceStateStore, CallStore, ChannelRTCStore, RTCConnectionStore, MediaEngineStore, ApplicationStreamingStore, ApplicationStreamPreviewStore, CollapsedVoiceChannelStore | Visible voice state and own connection/media status | Extend; never expose voice tokens, raw media, private streams or unauthorized recordings |
| TypingStore | Known typing users in visible channel | Host; typed transient expiry data, avoid unbounded timers |
| EmojiStore, StickersStore, SoundboardStore, GIFPickerViewStore | Host-visible expression metadata and legitimate availability | Present in part; no entitlement override or inaccessible asset fetching |
| DraftStore, PendingReplyStore, UploadAttachmentStore | Current visible draft, selection, reply and attachment metadata | Extend; never expose local file paths or bytes without approved consent |
| GuildScheduledEventStore, ActiveJoinedThreadsStore, JoinedThreadsStore, UserGuildJoinRequestStore | Visible event/thread/request metadata | Host; private threads require membership and visible parent |
| NotificationSettingsStore, UserGuildSettingsStore, UserSettingsProtoStore | Typed own preferences and visible guild/channel settings | Extend; do not expose raw protobuf or broad mutable settings |
| AccessibilityStore, ThemeStore, ClientThemesBackgroundStore, LocaleStore, WindowStore, PopoutWindowStore, StreamerModeStore, SpellCheckStore | Effective UI theme, locale, motion, privacy, focus and supported spellcheck state | Host; only safe metadata, no arbitrary window control |
| SpotifyStore, ConnectedAccountsStore | Already-visible public activity and self-authorized connection metadata | Host or unsupported if unavailable; no access tokens or private listening data |
| InstantInviteStore, InviteStore | Host-visible authorized invite metadata | Host; do not automatically generate or redeem invites |
| SafetyHubStore, ExperimentStore, OverridePremiumTypeStore | Authoritative host state only | Exclude direct access to experiments, premium overrides or private safety records; no circumvention |

The inventory groups exported store names by function. A native equivalent
may be a typed view, a host policy, an unsupported state, or an exclusion.
Do not add an API solely because an upstream module name exists. Add fields
only with an existing trustworthy source, authorization rule, tests and
legitimate SDK use case.

## Proposed native domain views

| Domain | Fields to expose when actually available | Access conditions |
|---|---|---|
| Account | current ID, display name, locale, actual preference flags, connection enum | Current account; no tokens, emails or session IDs |
| Guild | ID, name, icon reference, owner, visible counts, feature flags | Known non-unavailable guild |
| Channel | ID, guild, parent, type, display name, topic, unread, permission mask | View access, joined private thread, visible parent |
| Message | ID, channel, author, content, timestamp, edit/reply metadata, visible reactions and attachments | Loaded non-stale message, history access, no deleted/pending/failed records |
| User/member | ID, display name, avatar ref, visible nick/roles and profile subset | Known visible user in host context; no arbitrary user enumeration |
| Role | ID, name, color, position, permitted metadata | Known guild and normal role visibility |
| Relationship | known ID/type, ignored, visible request state | Own account |
| Voice | channel, visible participants, mute/deafen/stream indicators, own connection state | Authorized channel, current account |
| Expression | visible ID/name/availability | Existing authorized metadata; availability is not a usage grant |
| Preferences | appearance, accessibility, locale, notification and privacy flags | Typed safe subset, read-only by default |
| Draft | current channel, draft revision, selected text, reply ID, upload display metadata | Current host composer; never all drafts or local paths by default |

For any new view: use borrowed strings/slices where possible, bounded ID
pages, immutable snapshots for jobs, no private gateway JSON. Derive
permissions from host data, not an optimistic UI fallback. Test known
allowed, known denied, missing role/guild, account change, stale cache,
private thread, revoked access and target disappearance.

## Event coverage

Existing Event types: AccountChanged, SelectionChanged, MessageCreated,
MessageUpdated, MessageDeleted, ChannelChanged, ChannelListChanged,
GuildChanged, GuildListChanged, RolesChanged, MembersChanged,
RelationshipChanged, RelationshipListChanged, PresenceChanged, VoiceChanged,
ReadStateChanged, TypingChanged, ReactionChanged, ExpressionsChanged,
AccountSettingsChanged. Verify actual callsites before broadening semantics.

| Family | Proposed additional or refined events | Delivery rule |
|---|---|---|
| Connection | ConnectionChanged, Ready, Disconnected, Reconnecting | Sanitized state/reason; no session secrets |
| Lifecycle | SettingsChanged, CapabilitiesChanged, PluginStateChanged | Targeted owner notification; after successful commit; no cross-plugin data leaks |
| Navigation | SelectionChanged, ProfileOpened/Closed, DraftChanged | Visible current target; debounce draft revisions |
| Message | BeforeSend/BeforeEdit, MessageClicked, authoritative create/update/delete, PresentationInvalidated | Pre-hooks transactional; post-hooks after store update; no synthetic gateway forgery |
| Channel/guild | known list invalidations, permissions changed, thread joined/left | Removal invalidations omit inaccessible IDs; reevaluate permission-dependent handles |
| Membership | RolesChanged, MembersChanged, ProfileChanged | Authorized context; no hidden membership |
| Social | PresenceChanged, RelationshipChanged, ReadStateChanged, TypingChanged | Visible authorized updates only; no unbounded high-frequency queue |
| Voice | VoiceChanged, OwnVoiceConnectionChanged, OwnMediaStateChanged | Actual host state; no raw media or credentials |
| Expression | ExpressionsChanged, reaction changes | Visible metadata |
| Settings/theme | AccountSettingsChanged, ThemeChanged, AccessibilityChanged, LocaleChanged | Typed safe revision; no raw config payload |
| Service | TaskCompleted, TimerFired, HostActionCompleted | Only owning active generation; bounded results |

Every event has explicit interest, payload schema, source callsite, order,
coalescing and privacy rules. Store post-events are delivered after the
host mutation so read views agree with event revision. Expensive callbacks
are not invoked during UI rendering. Tests assert ordering, no delivery
after disable, same-account reconnect behavior, scope switch and fault
quarantine. A missed event is not an excuse to access raw gateway state.
