# Implementation plan and acceptance gates

> Historical mixed SDK/catalog plan. The active SDK-only order and acceptance gates are in [SDK completion plan](sdk-completion-plan.md). Catalog implementation is deferred.

Status: planned; milestones are not completion claims. Work on
implementation/native-sdk, not the previous translator branch. Keep each
change reviewable and runnable. No speculative plugin-count target per batch.

## Milestone 0 — baseline and reproducible evidence

- Pin original branch commit, upstream catalog revision, metadata hash and source provenance.
- Confirm 22 actual registry entries and 20 declared Vencord mappings.
- Run baseline locked library/app tests, formatting and lint; record actual
  failures, existing warnings, compiler versions, build profiles and OS.
- Build Windows artifact and verify checksum. Before launch, implement/verify
  isolated demo profile and no interference with running app.
- Record baseline private working set, working set, process-tree RAM, idle/active
  CPU, startup milestones, binary size, frame timing and hook cost.
- Seed ledger; inspect original upstream source per feature; identify gaps
  and true applicability. Do not import old compatibility certification.

Gate: reproducible baseline record, all changes isolated, test commands and
known existing regressions documented. No baseline benchmarks invented.

## Milestone 1 — registry and manager foundations

Introduce descriptor/factory registry, stable IDs, categories, versions,
event interest masks, capability declaration and validated settings. Refactor
manager into explicit lifecycle state, dependency graph, activation/account
generations, rollback, error handling and atomic persistence. Preserve
existing config and theme. Add deterministic lookup and no-op disabled path.

Tests: duplicate IDs, graph cycles, missing/conflicting dependencies, start
failure rollback, disable ordering, restart, panic, invalid settings,
interrupted writes, downgrade/unknown config, old config migration, account
reset, lazy activation. Native manager initially displays real descriptors,
state and errors. Do not add macro crate until simple registry works.

Gate: existing behavior preserved; old settings load; failed activation
cannot leave resources; actual manager integration tested.

## Milestone 2 — typed stores and events

Build application adapter for real authorized stores and event flow.
Implement initial message/channel/guild/user/selection/relationship/voice
read views, revision tracking, event subscriptions and bounded queues.
Migrate existing message hook path; expose additional events as needed.
Fix send/edit/attachment integration ordering and rollback issues if found.
Add account cleanup, no hidden metadata, no raw credentials.
Implement task supervision and host cancellation with deterministic tests.

Gate: enabled/interested-only dispatch; same-account ordering, permission
denial, account changes, stale completion rejection, queue flooding and
real store integration verified. APIs documented only when implemented.

## Milestone 3 — native UI and action extension points

Implement actual native host renderer and typed contribution slots.
Start with composer/message header/body/toolbar/context menus, attachment
preview and image tooltips, then profiles, members, channel/guild lists,
DM/friends/voice, notification/search/settings. Add namespaced action
routing, keyboard and focus, native style and permission revalidation.
Refactor hardcoded plugin checks into shared providers one slice at a time.
Provide typed desktop services and command registry as real vertical slices.

Gate: sample ports use generic extension APIs without plugin-specific app
code; real egui control click/hover/menu and disabled behavior tested.
No placeholder slot registrations or unused fake API.

## Milestone 4 — migrate existing 22 plugins

All existing ports must retain stable IDs, user settings and default behavior;
compare to pinned upstream source before any parity claim. MessageSelect and
BetterNsfwTag are RustCord-only and stay outside the 174 denominator.

| Existing plugin | Primary SDK extension and audit focus |
|---|---|
| AlwaysTrust | External link policy; separate download policy, opt-in security tradeoff |
| AnonymiseFileNames | Upload draft descriptors; all naming modes, defaults, spoiler/extension |
| ClearURLs | URL/content transform; options and exact link semantics |
| MessageSelect | Native selection and menu behavior; custom plugin |
| SilentTyping | BeforeTyping + composer/context options, exceptions |
| NoReplyMention | Reply mention policy; user/role exceptions and shift behavior |
| TextReplace | BeforeSend/Edit; literal/regex rules, validation and bounds |
| SendTimestamps | Composer command/UI and timestamp formatting |
| MemberCount | Authorized guild/member/voice count decorations |
| PlatformIndicators | Presence views, profile/member/message decorations |
| Unindent | Outgoing content transform; whitespace and code cases |
| ReverseImageSearch | Image menu; approved external URL and disclosure |
| Translate | Provider/network service, source/target language and actual UI |
| SilentMessageToggle | Composer control, channel persistence, auto-disable |
| ReadAllNotificationsButton | Navigation/notification actions; rate limits |
| ShowMeYourName | Display-name policies, replies and friends |
| TypingIndicator | Channel/member presence and typing subscription |
| CallTimer | Actual voice state, timers and hover display |
| NoBlockedMessages | Relationship store and local presentation filtering |
| BetterNsfwTag | Authorized channel appearance; custom plugin |
| GameActivityToggle | Activity settings and native toggle |
| MessageLogger | Local retained state, redaction, retention and deletion semantics |

For every migrated plugin: run feature tests; verify native interaction,
persistence, cleanup and conflict; compare original source/settings.
Migrate incrementally; keep app usable. Do not count a native implementation
as fully verified just because registered or because old tests pass.

Gate: 22 existing plugins still function, all relevant settings migrated,
evidence recorded and any unresolved upstream mismatch explicit.

## Milestone 5 — catalog implementation by native surface

Read catalog-ledger.json and audit each entry before implementation.
Group by shared native extension, not by alphabetical order or superficial
ease. The following examples are work queues, not exhaustive or assertions
of exact upstream requirements.

| Workstream | Representative entries | Shared API prerequisites |
|---|---|---|
| Composer and message actions | AddAttachments, BetterUploadButton, CharacterCounter, QuickReply, QuickMention, MessageClickActions, CustomCommands, ValidReply | draft, editor, command/menu/action, attachment hooks |
| Chat presentation | ReplyTimestamp, DontRoundMyTimestamps, MessageLatency, MentionAvatars, RevealAllSpoilers, ShowAllMessageButtons, NoTypingAnimation, IrcColors | message display policies and renderer slots |
| Media and embeds | ImageFilename, ImageZoom, ImageLink, BlurNSFW, HideMedia, BetterGifAltText, FixImagesQuality, NoMosaic, GifPaste, PictureInPicture | typed media views, image pipeline and controls |
| Profile and identity | NoProfileThemes, AccountPanelServerProfile, CopyUserURLs, ShowConnections, ViewIcons, UserVoiceShow, RoleColorEverywhere, UserMessagesPronouns | profile/user/presence views and menus |
| Guild and channel | BetterFolders, ForceOwnerCrown, ServerInfo, ServerListIndicators, PlainFolderIcon, JumpToTop, BetterRoleContext, BetterRoleDot, PermissionsViewer | guild/channel/member/role/permission views and navigation |
| DMs, friends, read state | PinDMs, SortFriendRequests, MutualGroupDMs, RelationshipNotifier, NoPendingCount, MutedServersActivityBadge | relationships, read state and list decorators |
| Emoji, sticker and reactions | CopyEmojiMarkdown, FavoriteEmojiFirst, MoreQuickReactions, StickerPaste, SuperReactionTweaks, WhoReacted | actual authorized emoji/reaction/sticker views |
| Voice, stream and desktop | VoiceChatDoubleClick, NotificationVolume, VcNarrator, VoiceMessages, VolumeBooster, NoSystemBadge, DirectFileDownload, StreamerModeOnStream | voice controller, audio, desktop services |
| Settings, theming and utility | BetterSettings, ClientTheme, ThemeAttributes, CustomIdle, StartupTimings, CrashHandler, NoTrack | application lifecycle/settings, diagnostics, native theme |
| External services | ReviewDB, Dearrow, USRBG, CustomRPC, SpotifyControls, MusicRichPresence, XSOverlay | explicit network/IPC capabilities and privacy review |

For all 174 names: record source provenance, feature requirements,
settings/defaults, dependencies, native host API coverage, platform,
permission constraints, evidence and current status. Track per-feature
results, not just names. When a workstream exposes a reusable missing API,
implement and test that API before further plugins. Use real host views
and interactions. Never fabricate data or create dummy UI.

### Restricted or inapplicable behavior

Some upstream plugins target a browser/Electron/Chromium/Webpack
implementation absent in native RustCord. Document exact technical
reason, identify corresponding native behavior, implement a legitimate
equivalent if applicable and test it. A verified exception is not a
completed port. Do not bypass server authorization, paywalled
functionality, private channels, hidden moderator data or service limits.
Examples requiring specific audit: ConcatenatedComponentExtractor,
FixDiscordCss, VesktopPatches, WebPWA, WebScreenShareFixes,
ShowHiddenChannels, ShowHiddenThings, PermissionFreeWill, FakeNitro,
SpotifyCrack. These names alone are not evidence that every feature of each
entry is inapplicable; classify at feature level. Safe subsets may be ported.

Gate: each catalog entry individually resolved with verified implementation,
verified native alternative or justified precise exception. No unsupported
applicable feature hidden by catalog count. Preserve useful custom plugins.

## Milestone 6 — scalable native plugin manager

Search/filter by metadata, status, category and capability; installed
built-in list and separate reference catalog. Enable/disable, dependency
and conflict explanations, per-plugin settings, restore defaults, restart,
health/status/error, capability grants/revocation and clear scoped data.
Accessible native controls, responsive layout, stable scroll/selection.
Show unsupported entries without misleading enable buttons.
Compiled-in plugins cannot be uninstalled as individual code packages;
disable or clear data instead. Adding/removing a built-in is a source/build
operation. No local JS/TS or dynamic native code imports in this plan.

Gate: UI tests for toggles, validated settings, restart/persistence,
dependency/conflict behavior, permission rejection/revocation, error
recovery, search and disabled states.

## Milestone 7 — optimization, security and release

Execute verification-and-release.md. Compare baseline and final with the
same machine/profile and workload. Run individual and compatible fleet
stress tests, memory/resource leak checks, actual Windows interaction tests,
cross-platform CI and authorized live Discord/voice tests. Document
license provenance and dependency audit. Produce changelog, signed release
where applicable, checksums and artifact provenance. No stable release for
failed required tests, incomplete applicable functionality or unknown
critical security/authorization issues.

## Per-batch implementation loop

Pick a shared API and one real plugin vertical slice. Implement core and
plugin with tests; run them; fix failures; validate actual UI/host behavior;
record evidence and known gaps; commit; proceed to next unblocked slice.
Do not spend an entire cycle on scaffolding or count empty interfaces as
functional. A failing platform test blocks certification, not unrelated
safe code work. Use small auditable commits and do not overwrite main or
the translator research branch.

## Definition of done

- All 174 catalog rows individually audited and resolved; all applicable
  behaviors implemented and verified, exceptions separately documented.
- All original 22 native plugins regression-tested, including custom plugins.
- Reusable SDK with real typed stores/events/UI/actions, settings/lifecycle,
  dependency and task management, and reviewed capability boundary.
- No translator, JS engine or browser client in plugin execution.
- No fake data, stub controls or unverified ports labeled complete.
- Native manager functional and actual Windows UI verified.
- Security, performance, voice, account isolation, CI and release gates met.
