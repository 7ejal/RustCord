# Vencord direct patches — native extension hook design

## Scope

Vencord plugins can modify the Discord client's JavaScript module factories,
in addition to registering shared APIs. RustCord owns its Rust implementation,
so the appropriate equivalent is an explicit, reusable, typed extension
point in the native host. No JavaScript translator, runtime eval, dynamic
binary loader, arbitrary monkey patching or Webpack discovery is proposed.

Reference: Vencord cc016948815d3eec824860949d1a53d7d428a807. This describes
the architecture, patch families and functional requirements, not a guide to
editing the proprietary Discord bundle. The separate patch inventory
records the 135 patch-flagged entries from the pinned 174-entry catalog.
A source-located entry is not a full behavioral audit or a verified port.
Restricted behaviors are inventoried as exclusions or safe native substitutes,
not implementation recipes.

## 1. How the upstream mechanisms fit together

| Mechanism | Upstream source | Architectural meaning | Native replacement |
|---|---|---|---|
| Plugin declaration | utils/types.ts, PluginManager.ts | Metadata, lifecycle, declared hooks and patch set, dependencies, settings and restart behavior | Compiled descriptor, typed hook interests, dependency graph and runtime scope |
| Direct factory patch | webpack/patchWebpack.ts | Module selection and source replacement before execution; optional version range and conditional applicability | Deliberate native hook callsite in the owning Rust module |
| Patch replacement group | Patch.group and replacement array | Related replacements succeed together or revert on failure | One bounded transaction for related policy/draft/overlay updates; no partial commit |
| Multiple-module patch | Patch.all | Same behavior applied in more than one host location | One typed interface invoked at every relevant native surface, verified by callsite matrix |
| Patch predicates | Patch/Replacement.predicate | Enable when plugin/settings condition holds | Active descriptor, validated settings and explicit surface context; disabled is no-op |
| Build bounds | fromBuild / toBuild | Restrict patch to known upstream builds | SDK/host compatibility versions and platform support, compile-time interfaces and regression tests |
| No-effect/error reporting | noWarn, patch diagnostics and reporter | Report unmatched/no-op/error and record patch identity; grouped failures restore previous source | Hook coverage ledger, panic/validation diagnostics, fixture-based integration tests; no silent success |
| Module lookup | webpack/webpack.ts, common/* | Resolve modules, stores, components, utility exports, lazy dependencies | Explicit StoreView, typed services, native widget vocabulary and compile-time dependencies |
| API bridge plugins | src/plugins/_api | Upstream patches insert shared APIs into client callsites | Native host calls shared SDK directly; avoid duplicating API bridge plugins |
| Flux subscription | PluginManager.ts, webpack/common/stores.ts | Dispatch lifecycle and store events | Authorized typed invalidations after host updates; no raw gateway exposure |

The upstream patch engine selects factories against original source; applies
changes to its evolving candidate; evaluates candidate code, observes
replacement errors/no-ops and restores a failed grouped patch. It does
not imply that RustCord should reproduce the machinery. A shared Rust hook
is a stable contract, not a regex string or discovered internal symbol.
Several patches need no native hook because the native client already has
the relevant behavior or has no corresponding browser/Electron surface.

## 2. Native hook protocol

Every extension point has a stable ID and versioned typed input/output.
The owning host module calls it at a reviewed stage: before a user action,
after authoritative state update, read-only presentation, or explicit
host-mediated service request. Use deterministic plugin dependency order;
declare interest and skip all work when no provider is active.

Proposed general vocabulary (not currently implemented as these exact types):

    HookId / HookVersion
    HookContext { scope, target, store, settings_revision, host_revision }
    Decision = Default | Contribution | Transform | Cancel | Unsupported
    HookResult<T> = Result<T, HookError>

Prefer specific domain types over one Any/JSON hook. Pre-action
transforms stage copies and commit only after success and host validation;
cancel preserves input. Read-only contributions are bounded and never
mutate global stores, dispatch network effects or start threads. Use
separate local presentation overlays where display differs from server
truth. Fail closed on unknown permission; panic quarantines owner and
invalidates resources. No plugin may change authenticated identity,
authorize a restricted feature or reveal inaccessible server data.

Multiple providers: use stable order for independent contributions,
explicit first-wins policy for exclusive presentation decisions, staged
composition for transformations, and documented conflict detection.
No implicit last writer wins across permission or identity boundaries.
When multiple native views need the same effect, call one shared contract
at each location. A fixture must cover each real callsite; a declared enum
variant without host invocation does not count.

## 3. Required native extension families

PATCH-01 through PATCH-18 below are traceable subrequirements of the
existing SDK-01 through SDK-27, not a separate plugin implementation phase.
The inventory assigns one primary family per flagged entry as a routing
aid. Cross-family dependencies must be checked during later behavioral
audits. The families define the hook coverage target without requiring
a plugin per case.

| Family | Domain and proposed extension points | Relevant native host | Parent SDK IDs |
|---|---|---|---|
| PATCH-01 | Message composition and send/edit: draft text/selection, paste policy, upload filename/display metadata, reply defaults, outgoing options, composer controls, validation | app.rs, ui/chat.rs, compose_tools.rs, interactions.rs | 03, 05, 06, 19, 20 |
| PATCH-02 | Message rendering and local overlays: header/body/footer, reply preview, timestamps, mentions, markdown/codeblock presentation, visual filters, local history annotation | ui/chat.rs, markdown.rs, highlight.rs, store.rs | 05, 08, 09, 19, 20, 23 |
| PATCH-03 | Media and embeds: attachment layout/visibility, safe image metadata, alt text, zoom, tooltip, media viewer controls, link previews and authorized file actions | ui/embeds.rs, ui/chat.rs, net_images.rs, media_copy.rs, video_player.rs | 04, 08, 19, 21, 22, 23 |
| PATCH-04 | Message actions, search and navigation: hover controls, context menu, click, jump/scroll, supported search result actions and filters | ui/chat.rs, ui/search.rs, ui/members.rs, app.rs | 03, 04, 05, 07, 20, 23 |
| PATCH-05 | Reactions and expressions: authorized reaction views, picker sorting/filtering, normal favorites, available emoji/sticker metadata, supported edit actions | ui/reactions.rs, ui/expression.rs, ui/emoji_frecency.rs, app.rs | 03, 04, 08, 18, 20, 23 |
| PATCH-06 | Profile/user identity presentation: host-known profiles, roles, visible public connections, optional local aliases and decorations; separate local vs official identity | ui/profile.rs, badges.rs, ui/moderation.rs, plugin_host.rs | 04, 09, 10, 11, 19, 20 |
| PATCH-07 | Guild/channel/folder/DM navigation: rail and sidebar layout, folder presentation, pinned DMs, authorized target restoration, display counts | ui/sidebar.rs, guild_menu.rs, channel_menu.rs, app.rs | 03, 04, 12, 18, 20, 23 |
| PATCH-08 | Member, role and guild metadata: visible member list counts, owner/role presentation, role context, permission explanations and moderation metadata | ui/members.rs, ui/moderation.rs, ui/ss_members.rs, store.rs | 04, 10, 18, 20, 23 |
| PATCH-09 | Presence/typing/activities: authorized status, incoming typing indicators, own activity display/filter preferences, local idle settings | store.rs, app.rs, rpc.rs, ui/chat.rs, sidebar.rs | 05, 10, 18, 20, 25 |
| PATCH-10 | Voice/call/media controls: visible participant/call state, timer presentation, supported own audio controls, ordinary join behavior and user-initiated media UX | voice_call.rs, audio.rs, golive.rs, ui/call.rs, voice_menu.rs | 03, 04, 18, 20, 21, 23 |
| PATCH-11 | Notifications, read-state and relationships: badge presentation, own notification preferences, relationship invalidations, friend request ordering, bounded alerts | store.rs, app.rs, ui/friends.rs, sidebar.rs | 13, 14, 18, 20, 25 |
| PATCH-12 | Settings, theme, accessibility and UI policy: typed preferences, local visual style, motion/contrast, approved UI controls and toolbox | style.rs, ui/settings.rs, ui/mod.rs, theme.rs | 02, 16, 17, 18, 23, 26 |
| PATCH-13 | Desktop navigation and files: validated link policy, approved browser/app integration, chooser export, native clipboard and OS window preferences | clipboard.rs, media_copy.rs, ui/leaving.rs, window_frame.rs, tray.rs | 04, 21, 22, 23 |
| PATCH-14 | Native application lifecycle and recovery: boot phases, startup presentation, error recovery, privacy-respecting diagnostics and local logs | main.rs, app.rs, diagnostics.rs, backend.rs | 01, 13, 25, 26, 27 |
| PATCH-15 | External integrations: explicit consent for approved provider, typed bounded request/result, local decoration/metadata, privacy and cache | backend.rs, rpc.rs, net_images.rs, plugin_host.rs | 11, 14, 21, 22, 25 |
| PATCH-16 | Authorized server settings and moderation: typed existing host operations, ordinary permissions and user confirmation, no lockout/permission bypass | ui/server_settings.rs, ui/guild_menu.rs, ui/ss_safety.rs, app.rs | 03, 04, 18, 20, 22 |
| PATCH-17 | Runtime/platform-specific behavior: Electron/web/React-only helpers, web PWA/screen sharing, web CSS/console internals; use native existing functionality or justified not applicable | main.rs, linux.rs, window_frame.rs, golive.rs | 01, 21, 23, 26, 27 |
| PATCH-18 | Restricted or mixed behavior: entitlement/permission bypass, private data or credentials, fabricated official identity, service enforcement circumvention; only independently safe native functionality after review | host-owned policy, no generic bypass hook | 01, 18, 20, 21, 22, 27 |

## 4. Coverage and acceptance of direct-hook families

Each applicable family must have a contract with exact input/output, phase,
ordering, limits, scoped ownership, default, unsupported and error handling.
The native SDK test fixture demonstrates at least one supported operation
per distinct hook and exercises all corresponding host callsites. The
family-specific checks below supplement, not replace, the parent SDK tests.

| Family | Required acceptance evidence |
|---|---|
| PATCH-01 | Draft selection/paste fixture, normal upload metadata, reply/edit target, cancel/rollback, disabled defaults, final authorization |
| PATCH-02 | Header/reply/body/markdown fixture, stable measurement and paint, local overlay cleanup, no fake authoritative data |
| PATCH-03 | Attachment/embed/zoom/tooltip fixtures on already visible media, approved file chooser, consent, bounded layout/cache and no hidden asset access |
| PATCH-04 | Search and chat target revalidation, correct hover/context action, scroll/jump only to authorized visible target |
| PATCH-05 | Picker ordering and reaction presentation fixture, permission/availability unchanged, stale selection denied |
| PATCH-06 | Profile and member local-decoration fixture, correct scoped profile, official badges/status unchanged, no private fields |
| PATCH-07 | Rail/folder/channel/DM ordering and navigation fixture, no inaccessible target or fake guild, scope cleanup |
| PATCH-08 | Known owner/member count and role presentation, unknown permissions fail closed, moderation authorization unchanged |
| PATCH-09 | Authorized typing/presence/activity display, no hidden status or automatic tracking, no needless repaint |
| PATCH-10 | Synthetic call/participant state, normal user-mediated audio/media controls, no unauthorized recording or enforcement bypass |
| PATCH-11 | Badge/notification preferences and relationship fixture, queue limits, dismissal/privacy, no background cross-account alerts |
| PATCH-12 | Theme/motion/accessibility revision, local style scope, settings and toolbox fixture, critical host prompts unchanged |
| PATCH-13 | Host link policy, explicit user action, validated URL/file dialogs and cancellation, platform unsupported state |
| PATCH-14 | Startup/stop and recovery fixture, bounded log diagnostics, panic cleanup, no credential exposure |
| PATCH-15 | Mock provider only, explicit consent and approved scope, cancellation, safe response/cache bounds |
| PATCH-16 | Existing typed host operation mock, user intent and current authorization, no bypass or automatic privileged mutation |
| PATCH-17 | Each platform-only requirement receives tested native equivalent or documented not-applicable decision |
| PATCH-18 | Review verifies exclusion or safe subset; negative tests reject unauthorized capabilities and data; no bypass implementation |

## 5. Implementation and audit workflow

Before adding a new hook, determine whether existing shared SDK contract or
native feature already supplies the behavior. For an actual gap, record
source reference, intended legitimate behavior, parent SDK ID, hook family,
host module/callsite, permissions, fallback and acceptance test. Design the
smallest reusable typed interface, wire host and synthetic fixtures, test,
document and commit. Do not implement new catalog plugins during SDK phase.
Do not expose raw internal models/functions to make unknown future plugins
"work automatically."

For later per-plugin review, inspect all upstream source files including
helper imports and dependencies, every patch and nonpatch entry point,
settings/predicates/platform gates, native host baseline, and behavior
tests. Record cross-family mappings and exact evidence in catalog-ledger.json.
Patch family classification alone does not establish full functional parity.
Any remaining plugin-specific feature should first be considered as a new
host product feature or explicitly unsupported, not automatic SDK scope creep.

## Sources

- https://github.com/Vendicated/Vencord/blob/cc016948815d3eec824860949d1a53d7d428a807/src/utils/types.ts
- https://github.com/Vendicated/Vencord/blob/cc016948815d3eec824860949d1a53d7d428a807/src/webpack/patchWebpack.ts
- https://github.com/Vendicated/Vencord/blob/cc016948815d3eec824860949d1a53d7d428a807/src/webpack/webpack.ts
- https://github.com/Vendicated/Vencord/blob/cc016948815d3eec824860949d1a53d7d428a807/src/api/PluginManager.ts
- https://github.com/Vendicated/Vencord/tree/cc016948815d3eec824860949d1a53d7d428a807/src/plugins/_api

## 6. Catalog routing inventory

All 135 patch-flagged catalog entries are assigned one primary family in
[direct-patch-inventory.json](direct-patch-inventory.json). This is a preliminary
routing inventory, not an individual behavioral audit. Source paths are
candidate locations found by descriptor name; unresolved locations remain explicit.

| Family | Entries | Primary routing examples (full list) |
|---|---:|---|
| PATCH-01 | 9 | AnonymiseFileNames, BetterUploadButton, CharacterCounter, GifPaste, GreetStickerPicker, NoMaskedUrlPaste, NoReplyMention, StickerPaste, Unindent |
| PATCH-02 | 12 | FixCodeblockGap, IrcColors, MentionAvatars, MessageLatency, MessageLogger, NoBlockedMessages, ReplyTimestamp, RevealAllSpoilers, RoleColorEverywhere, ShowMeYourName, ShikiCodeblocks, UserMessagesPronouns |
| PATCH-03 | 13 | BetterGifAltText, BlurNSFW, CopyFileContents, FixImagesQuality, HideMedia, ImageFilename, ImageLink, ImageZoom, MessageLinkEmbeds, NoMosaic, PictureInPicture, ReverseImageSearch, ViewIcons |
| PATCH-04 | 6 | BetterSearch, FullSearchContext, JumpToTop, NoUnblockToJump, ShowAllMessageButtons, ValidReply |
| PATCH-05 | 7 | BetterGifPicker, ExpressionManager, FavoriteEmojiFirst, GifProviderSwitcher, MoreQuickReactions, NoServerEmojis, WhoReacted |
| PATCH-06 | 11 | AccountPanelServerProfile, AlwaysExpandRoles, BetterRoleDot, EditUsers, ForceOwnerCrown, MutualGroupDMs, NoProfileThemes, PlatformIndicators, ShowConnections, UnlockedAvatarZoom, UserVoiceShow |
| PATCH-07 | 5 | BetterFolders, KeepCurrentChannel, PinDMs, PlainFolderIcon, OverrideForumDefaults |
| PATCH-08 | 4 | BetterRoleContext, MemberCount, PermissionsViewer, ShowTimeoutDuration |
| PATCH-09 | 8 | CustomIdle, CustomRPC, GameActivityToggle, IgnoreActivities, NoTypingAnimation, SilentTyping, TypingIndicator, TypingTweaks |
| PATCH-10 | 5 | CallTimer, VoiceChatDoubleClick, VoiceDownload, VoiceMessages, VolumeBooster |
| PATCH-11 | 7 | MutedServersActivityBadge, NoPendingCount, OnePingPerDM, RelationshipNotifier, SortFriendRequests, NotificationVolume, SecretRingToneEnabler |
| PATCH-12 | 7 | AlwaysAnimate, BetterSettings, ColorSighted, Settings, ThemeAttributes, VencordToolbox, NoF1 |
| PATCH-13 | 5 | AlwaysTrust, DirectFileDownload, OpenInApp, NoSystemBadge, DisableDeepLinks |
| PATCH-14 | 6 | BetterSessions, ConsoleJanitor, CrashHandler, LoadingQuotes, NoTrack, SupportHelper |
| PATCH-15 | 5 | Dearrow, Decor, ReviewDB, SpotifyControls, USRBG |
| PATCH-16 | 3 | NewGuildSettings, PauseInvitesForever, NoOnboardingDelay |
| PATCH-17 | 9 | ConcatenatedComponentExtractor, ConsoleShortcuts, ReactErrorDecoder, VesktopPatches, WebContextMenus, WebKeybinds, WebPWA, WebScreenShare, WebScreenShareFixes |
| PATCH-18 | 13 | DisableCallIdle, Experiments, FakeNitro, FakeProfileThemes, ImplicitRelationships, iLoveSpam, NoDevtoolsWarning, PermissionFreeWill, ShowHiddenChannels, ShowHiddenThings, SpotifyCrack, SuperReactionTweaks, ValidUser |

Total: 135 flagged entries; 135 source-located by descriptor-name matching; 0 unresolved. The other 39 catalog entries do not carry the patch flag; that does not prove they use only shared APIs. Inspect their imports and runtime behavior during individual audits.
