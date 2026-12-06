# Native Vencord compatibility inventory

Snapshot: official catalog asset 838534036 (174 entries). This is a planning inventory, not a guarantee of parity or successful execution. Native entries have registered Rust implementations; live UI tests remain necessary. Core and desktop-specific entries are included in the inventory even when not user-selectable.

24 native implementations; 114 remaining patch-dependent entries; 28 remaining non-patch entries requiring source/API audit; 8 remaining host-specific entries. The 4 import slots are a capability, not 4 additional upstream plugin ports.

New ports: CopyUserURLs (native profile, friend, member and voice menus); CharacterCounter (chat and forum count/color, selection count not implemented), ReplyTimestamp (loaded chat reply previews, native date formatting), NoTypingAnimation (static typing dots).

| Plugin | Target | Core | Upstream patches | Native status |
|---|---|---|---|---|
| AccountPanelServerProfile | any | no | yes | Native patch port needed |
| AddAttachments | any | no | no | Plugin source and API audit needed |
| AlwaysAnimate | any | no | yes | Native patch port needed |
| AlwaysExpandRoles | any | no | yes | Native patch port needed |
| AlwaysTrust | any | no | yes | Native implementation |
| AnonymiseFileNames | any | no | yes | Native implementation |
| AutoDNDWhilePlaying | discordDesktop | no | no | Host-specific implementation needed |
| BetterFolders | any | no | yes | Native patch port needed |
| BetterGifAltText | any | no | yes | Native patch port needed |
| BetterGifPicker | any | no | yes | Native patch port needed |
| BetterRoleContext | any | no | yes | Native patch port needed |
| BetterRoleDot | any | no | yes | Native patch port needed |
| BetterSearch | any | no | yes | Native patch port needed |
| BetterSessions | any | no | yes | Native patch port needed |
| BetterSettings | any | no | yes | Native patch port needed |
| BetterUploadButton | any | no | yes | Native patch port needed |
| BetterYouTubeEmbeds | desktop | no | no | Host-specific implementation needed |
| BiggerStreamPreview | any | no | no | Plugin source and API audit needed |
| BlurNSFW | any | no | yes | Native patch port needed |
| CallTimer | any | no | yes | Native implementation |
| CharacterCounter | any | no | yes | Native implementation |
| ClearURLs | any | no | no | Native implementation |
| ClientTheme | any | no | no | Plugin source and API audit needed |
| ColorSighted | any | no | yes | Native patch port needed |
| ConcatenatedComponentExtractor | any | yes | yes | Native patch port needed |
| ConsoleJanitor | any | no | yes | Native patch port needed |
| ConsoleShortcuts | any | no | yes | Native patch port needed |
| CopyEmojiMarkdown | any | no | no | Plugin source and API audit needed |
| CopyFileContents | any | no | yes | Native patch port needed |
| CopyUserURLs | any | no | no | Native implementation |
| CrashHandler | any | no | yes | Native patch port needed |
| CustomCommands | any | no | no | Plugin source and API audit needed |
| CustomIdle | any | no | yes | Native patch port needed |
| CustomRPC | any | no | yes | Native patch port needed |
| Dearrow | any | no | yes | Native patch port needed |
| Decor | any | no | yes | Native patch port needed |
| DevCompanion | dev | no | no | Host-specific implementation needed |
| DirectFileDownload | desktop | no | yes | Host-specific implementation needed |
| DisableCallIdle | any | no | yes | Native patch port needed |
| DisableDeepLinks | web | yes | yes | Native patch port needed |
| DontRoundMyTimestamps | any | no | no | Plugin source and API audit needed |
| EditUsers | any | no | yes | Native patch port needed |
| Experiments | any | no | yes | Native patch port needed |
| ExpressionManager | any | no | yes | Native patch port needed |
| F8Break | any | no | no | Plugin source and API audit needed |
| FakeNitro | any | no | yes | Native patch port needed |
| FakeProfileThemes | any | no | yes | Native patch port needed |
| FavoriteEmojiFirst | any | no | yes | Native patch port needed |
| FixCodeblockGap | any | no | yes | Native patch port needed |
| FixDiscordCss | any | yes | no | Plugin source and API audit needed |
| FixImagesQuality | any | no | yes | Native patch port needed |
| FixSpotifyEmbeds | desktop | no | no | Host-specific implementation needed |
| ForceOwnerCrown | any | no | yes | Native patch port needed |
| FriendInvites | any | no | no | Plugin source and API audit needed |
| FullSearchContext | any | no | yes | Native patch port needed |
| GameActivityToggle | any | no | yes | Native implementation |
| GifPaste | any | no | yes | Native patch port needed |
| GifProviderSwitcher | any | no | yes | Native patch port needed |
| GreetStickerPicker | any | no | yes | Native patch port needed |
| HideMedia | any | no | yes | Native patch port needed |
| IgnoreActivities | any | no | yes | Native patch port needed |
| iLoveSpam | any | no | yes | Native patch port needed |
| ImageFilename | any | no | yes | Native patch port needed |
| ImageLink | any | no | yes | Native patch port needed |
| ImageZoom | any | no | yes | Native patch port needed |
| ImplicitRelationships | any | no | yes | Native patch port needed |
| IrcColors | any | no | yes | Native patch port needed |
| JumpToTop | any | no | yes | Native patch port needed |
| KeepCurrentChannel | any | no | yes | Native patch port needed |
| LoadingQuotes | any | no | yes | Native patch port needed |
| MemberCount | any | no | yes | Native implementation |
| MentionAvatars | any | no | yes | Native patch port needed |
| MessageClickActions | any | no | no | Plugin source and API audit needed |
| MessageLatency | any | no | yes | Native patch port needed |
| MessageLinkEmbeds | any | no | yes | Native patch port needed |
| MessageLogger | any | no | yes | Native implementation |
| MoreQuickReactions | any | no | yes | Native patch port needed |
| MusicRichPresence | any | no | no | Plugin source and API audit needed |
| MutedServersActivityBadge | any | no | yes | Native patch port needed |
| MutualGroupDMs | any | no | yes | Native patch port needed |
| NewGuildSettings | any | no | yes | Native patch port needed |
| NoBlockedMessages | any | no | yes | Native implementation |
| NoDevtoolsWarning | any | no | yes | Native patch port needed |
| NoF1 | any | no | yes | Native patch port needed |
| NoMaskedUrlPaste | any | no | yes | Native patch port needed |
| NoMiddleClickPaste | any | no | no | Plugin source and API audit needed |
| NoMosaic | any | no | yes | Native patch port needed |
| NoOnboardingDelay | any | no | yes | Native patch port needed |
| NoPendingCount | any | no | yes | Native patch port needed |
| NoProfileThemes | any | no | yes | Native patch port needed |
| NoReplyMention | any | no | yes | Native implementation |
| NoServerEmojis | any | no | yes | Native patch port needed |
| NoSystemBadge | discordDesktop | no | yes | Host-specific implementation needed |
| NotificationVolume | any | no | yes | Native patch port needed |
| NoTrack | any | yes | yes | Native patch port needed |
| NoTypingAnimation | any | no | yes | Native implementation |
| NoUnblockToJump | any | no | yes | Native patch port needed |
| oneko | any | no | no | Plugin source and API audit needed |
| OnePingPerDM | any | no | yes | Native patch port needed |
| OpenInApp | any | no | yes | Native patch port needed |
| OverrideForumDefaults | any | no | yes | Native patch port needed |
| PauseInvitesForever | any | no | yes | Native patch port needed |
| PermissionFreeWill | any | no | yes | Native patch port needed |
| PermissionsViewer | any | no | yes | Native patch port needed |
| petpet | any | no | no | Plugin source and API audit needed |
| PictureInPicture | any | no | yes | Native patch port needed |
| PinDMs | any | no | yes | Native patch port needed |
| PlainFolderIcon | any | no | yes | Native patch port needed |
| PlatformIndicators | any | no | yes | Native implementation |
| PreviewMessage | any | no | no | Plugin source and API audit needed |
| QuickMention | any | no | no | Plugin source and API audit needed |
| QuickReply | any | no | no | Plugin source and API audit needed |
| ReactErrorDecoder | any | no | yes | Native patch port needed |
| ReadAllNotificationsButton | any | no | no | Native implementation |
| RelationshipNotifier | any | no | yes | Native patch port needed |
| ReplaceGoogleSearch | any | no | no | Plugin source and API audit needed |
| ReplyTimestamp | any | no | yes | Native implementation |
| RevealAllSpoilers | any | no | yes | Native patch port needed |
| ReverseImageSearch | any | no | yes | Native implementation |
| ReviewDB | any | no | yes | Native patch port needed |
| RoleColorEverywhere | any | no | yes | Native patch port needed |
| SecretRingToneEnabler | any | no | yes | Native patch port needed |
| SendTimestamps | any | no | no | Native implementation |
| ServerInfo | any | no | no | Plugin source and API audit needed |
| ServerListIndicators | any | no | no | Plugin source and API audit needed |
| Settings | any | yes | yes | Native patch port needed |
| ShikiCodeblocks | desktop | no | yes | Host-specific implementation needed |
| ShowAllMessageButtons | any | no | yes | Native patch port needed |
| ShowConnections | any | no | yes | Native patch port needed |
| ShowHiddenChannels | any | no | yes | Native patch port needed |
| ShowHiddenThings | any | no | yes | Native patch port needed |
| ShowMeYourName | any | no | yes | Native implementation |
| ShowTimeoutDuration | any | no | yes | Native patch port needed |
| SilentMessageToggle | any | no | no | Native implementation |
| SilentTyping | any | no | yes | Native implementation |
| SortFriendRequests | any | no | yes | Native patch port needed |
| SpotifyControls | any | no | yes | Native patch port needed |
| SpotifyCrack | any | no | yes | Native patch port needed |
| SpotifyShareCommands | any | no | no | Plugin source and API audit needed |
| StartupTimings | any | no | no | Plugin source and API audit needed |
| StickerPaste | any | no | yes | Native patch port needed |
| StreamerModeOnStream | any | no | no | Plugin source and API audit needed |
| SuperReactionTweaks | any | no | yes | Native patch port needed |
| SupportHelper | any | yes | yes | Native patch port needed |
| TextReplace | any | no | no | Native implementation |
| ThemeAttributes | any | no | yes | Native patch port needed |
| Translate | any | no | no | Native implementation |
| TypingIndicator | any | no | yes | Native implementation |
| TypingTweaks | any | no | yes | Native patch port needed |
| Unindent | any | no | yes | Native implementation |
| UnlockedAvatarZoom | any | no | yes | Native patch port needed |
| UnsuppressEmbeds | any | no | no | Plugin source and API audit needed |
| UserMessagesPronouns | any | no | yes | Native patch port needed |
| UserVoiceShow | any | no | yes | Native patch port needed |
| USRBG | any | no | yes | Native patch port needed |
| ValidReply | any | no | yes | Native patch port needed |
| ValidUser | any | no | yes | Native patch port needed |
| VcNarrator | any | no | no | Plugin source and API audit needed |
| VencordToolbox | any | no | yes | Native patch port needed |
| VesktopPatches | vesktop | yes | yes | Host-specific implementation needed |
| ViewIcons | any | no | yes | Native patch port needed |
| ViewRaw | any | no | no | Plugin source and API audit needed |
| VoiceChatDoubleClick | any | no | yes | Native patch port needed |
| VoiceDownload | any | no | yes | Native patch port needed |
| VoiceMessages | any | no | yes | Native patch port needed |
| VolumeBooster | any | no | yes | Native patch port needed |
| WebContextMenus | web | no | yes | Native patch port needed |
| WebKeybinds | web | no | yes | Native patch port needed |
| WebPWA | browser | no | yes | Native patch port needed |
| WebRichPresence (arRPC) | web | no | no | Plugin source and API audit needed |
| WebScreenShare | browser | no | yes | Native patch port needed |
| WebScreenShareFixes | web | no | yes | Native patch port needed |
| WhoReacted | any | no | yes | Native patch port needed |
| XSOverlay | any | no | no | Plugin source and API audit needed |
