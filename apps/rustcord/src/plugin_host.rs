//! Adapter from the real application store to Rencord's read-only SDK views.
//! Unlike some optimistic native UI permission helpers, this adapter denies
//! access when the data needed for a permission decision is missing.
use crate::store::Store;
use discord::model::{channel_kind, permissions, Channel, Id, Message, User, UserProfile};
use rencord::events::{
    AccountPreferencesView, ChannelView, ExpressionView, GuildView, MemberView, MessageView,
    PresenceView, ReadStateView, RelationshipView, RoleView, StoreView, UserView, VoiceView,
};
use rencord::views::*;
use std::collections::HashMap;

pub struct View<'a> {
    store: &'a Store,
    channel: Option<Id>,
    guild: Option<Id>,
    profiles: Option<&'a HashMap<(Id, Option<Id>), Result<UserProfile, String>>>,
    client_preferences: Option<ClientPreferencesView>,
    theme: Option<ThemeView>,
    draft: Option<DraftView<'a>>,
    selection: Option<DraftSelectionView>,
    own_voice: Option<OwnVoiceView>,
}
impl<'a> View<'a> {
    pub fn new(store: &'a Store, channel: Option<Id>, guild: Option<Id>) -> Self {
        Self {
            store,
            channel,
            guild,
            profiles: None,
            client_preferences: None,
            theme: None,
            draft: None,
            selection: None,
            own_voice: None,
        }
    }
    pub fn with_profiles(
        mut self,
        profiles: &'a HashMap<(Id, Option<Id>), Result<UserProfile, String>>,
    ) -> Self {
        self.profiles = Some(profiles);
        self
    }
    pub fn with_client_preferences(mut self, prefs: ClientPreferencesView) -> Self {
        self.client_preferences = Some(prefs);
        self
    }
    pub fn with_theme(mut self, theme: ThemeView) -> Self {
        self.theme = Some(theme);
        self
    }
    pub fn with_draft_selection(mut self, selection: Option<DraftSelectionView>) -> Self {
        self.selection = selection;
        self
    }
    pub fn with_draft(mut self, draft: Option<DraftView<'a>>) -> Self {
        self.draft = draft;
        self
    }
    pub fn with_own_voice(mut self, voice: Option<OwnVoiceView>) -> Self {
        self.own_voice = voice;
        self
    }
    fn visible_channel(&self, id: Id) -> Option<&Channel> {
        self.store.me.as_ref()?;
        let ch = self.store.channels.get(&id)?;
        if ch.flags & Channel::FLAG_OBFUSCATED != 0 || !self.store.can_open(id) {
            return None;
        }
        if ch.guild_id.is_none() {
            return matches!(ch.kind, channel_kind::DM | channel_kind::GROUP_DM).then_some(ch);
        }
        if channel_kind::is_thread(ch.kind) {
            let parent = self.store.channels.get(&ch.parent_id?)?;
            if parent.guild_id != ch.guild_id
                || channel_kind::is_thread(parent.kind)
                || parent.flags & Channel::FLAG_OBFUSCATED != 0
                || self.store.channel_perms(parent)? & permissions::VIEW_CHANNEL == 0
            {
                return None;
            }
            if ch.kind == channel_kind::PRIVATE_THREAD && !self.store.joined_threads.contains(&id) {
                return None;
            }
        }
        let guild = self.store.guilds.get(&ch.guild_id?)?;
        if guild.guild.unavailable {
            return None;
        }
        let perms = self.store.channel_perms(ch)?;
        (perms & permissions::VIEW_CHANNEL != 0).then_some(ch)
    }
    fn visible_message(&self, channel: Id, id: Id) -> Option<&Message> {
        let ch = self.visible_channel(channel)?;
        if ch.guild_id.is_some() && self.store.channel_perms(ch)? & (1 << 16) == 0 {
            return None;
        }
        let cache = self.store.messages.get(&channel)?;
        if !cache.loaded || cache.stale || cache.from_cache {
            return None;
        }
        let msg = self.store.message(channel, id)?;
        (msg.channel_id == channel && !msg.meta.deleted && !msg.meta.pending && !msg.meta.failed)
            .then_some(msg)
    }
    fn visible_user(&self, id: Id) -> Option<&User> {
        let me = self.store.me.as_ref()?;
        if me.id == id {
            return Some(me);
        }
        let relationship = self.store.relationships.get(&id);
        let selected = self
            .selected_channel()
            .and_then(|ch| self.visible_channel(ch));
        let recipient = selected.and_then(|ch| ch.recipients.iter().find(|user| user.id == id));
        let member = selected
            .and_then(|ch| ch.guild_id)
            .is_some_and(|g| self.store.members.contains_key(&(g, id)));
        if relationship.is_none() && recipient.is_none() && !member {
            return None;
        }
        recipient
            .or_else(|| relationship.and_then(|r| r.user.as_ref()))
            .or_else(|| self.store.users.get(&id))
            .filter(|u| u.id == id)
    }
    fn visible_profile(&self, user: Id, guild: Option<Id>) -> Option<&UserProfile> {
        self.visible_user(user)?;
        if let Some(guild) = guild {
            if self.store.me_id() != Some(user) {
                self.member(guild, user)?;
            } else {
                self.guild(guild)?;
            }
        }
        let p = self.profiles?.get(&(user, guild))?.as_ref().ok()?;
        (p.user.id == user).then_some(p)
    }
}

/// Resolve a target from a native friend/member context menu without arbitrary
/// user lookup. Rechecked at execution after any account or membership change.
pub fn user_target(
    store: &Store,
    user: Id,
    guild: Option<Id>,
) -> Option<rencord::services::UserTarget> {
    let me = store.me_id()?;
    if user.0 == 0 {
        return None;
    }
    let allowed = match guild {
        Some(g) => {
            store
                .guilds
                .get(&g)
                .is_some_and(|state| !state.guild.unavailable)
                && (user == me || store.members.contains_key(&(g, user)))
        }
        None => user == me || store.relationships.get(&user).is_some_and(|r| r.kind == 1),
    };
    allowed.then_some(rencord::services::UserTarget { user, guild })
}

impl StoreView for View<'_> {
    fn collection(
        &self,
        collection: rencord::query::Collection,
        page: rencord::query::PageRequest,
    ) -> Option<rencord::query::IdPage> {
        use rencord::query::Collection;
        self.store.me.as_ref()?;
        Some(match collection {
            Collection::ScheduledEvents { guild } => {
                self.guild(guild)?;
                page.collect(
                    self.store
                        .scheduled_events
                        .get(&guild)?
                        .keys()
                        .copied()
                        .filter(|id| self.scheduled_event(guild, *id).is_some()),
                )
            }
            Collection::Guilds => page.collect(
                self.store
                    .guilds
                    .keys()
                    .copied()
                    .filter(|id| self.guild(*id).is_some()),
            ),
            Collection::Channels { guild } => {
                if let Some(id) = guild {
                    self.guild(id)?;
                }
                page.collect(
                    self.store
                        .channels
                        .values()
                        .filter(|ch| ch.guild_id == guild)
                        .filter(|ch| self.channel(ch.id).is_some())
                        .map(|ch| ch.id),
                )
            }
            Collection::Messages { channel } => {
                let ch = self.visible_channel(channel)?;
                if ch.guild_id.is_some() && self.store.channel_perms(ch)? & (1 << 16) == 0 {
                    return None;
                }
                let cache = self.store.messages.get(&channel)?;
                if !cache.loaded || cache.stale || cache.from_cache {
                    return None;
                }
                page.collect(
                    cache
                        .list
                        .iter()
                        .filter(|m| {
                            m.channel_id == channel
                                && !m.meta.deleted
                                && !m.meta.pending
                                && !m.meta.failed
                        })
                        .map(|m| m.id),
                )
            }
            Collection::Members { guild } => {
                self.guild(guild)?;
                if self
                    .selected_channel()
                    .and_then(|id| self.visible_channel(id))
                    .and_then(|ch| ch.guild_id)
                    != Some(guild)
                {
                    return None;
                }
                page.collect(
                    self.store
                        .members
                        .keys()
                        .filter(|(g, _)| *g == guild)
                        .map(|(_, user)| *user),
                )
            }
            Collection::Roles { guild } => {
                self.guild(guild)?;
                page.collect(
                    self.store
                        .guilds
                        .get(&guild)?
                        .guild
                        .roles
                        .iter()
                        .map(|role| role.id),
                )
            }
            Collection::Relationships => page.collect(self.store.relationships.keys().copied()),
            Collection::Emojis { guild } => {
                self.guild(guild)?;
                page.collect(
                    self.store
                        .guilds
                        .get(&guild)?
                        .guild
                        .emojis
                        .iter()
                        .filter_map(|e| e.id),
                )
            }
            Collection::Stickers { guild } => {
                self.guild(guild)?;
                page.collect(
                    self.store
                        .guilds
                        .get(&guild)?
                        .guild
                        .stickers
                        .iter()
                        .map(|e| e.id),
                )
            }
            Collection::VoiceParticipants { channel } => {
                page.collect(self.voice(channel)?.participants.iter().copied())
            }
            Collection::Attachments { channel, message } => page.collect(
                self.visible_message(channel, message)?
                    .attachments
                    .iter()
                    .map(|a| a.id),
            ),
        })
    }

    fn current_user(&self) -> Option<UserView<'_>> {
        let me = self.store.me.as_ref()?;
        Some(UserView {
            id: me.id,
            username: &me.username,
        })
    }
    fn selected_channel(&self) -> Option<Id> {
        self.channel
            .filter(|id| self.visible_channel(*id).is_some())
    }
    fn selected_guild(&self) -> Option<Id> {
        self.guild.filter(|id| self.guild(*id).is_some())
    }
    fn channel(&self, id: Id) -> Option<ChannelView<'_>> {
        let ch = self.visible_channel(id)?;
        Some(ChannelView {
            id,
            guild: ch.guild_id,
            name: ch.name.as_deref(),
            kind: ch.kind,
        })
    }
    fn guild(&self, id: Id) -> Option<GuildView<'_>> {
        self.store.me.as_ref()?;
        let guild = &self.store.guilds.get(&id)?.guild;
        if guild.unavailable {
            return None;
        }
        Some(GuildView {
            id,
            name: &guild.name,
        })
    }
    fn message(&self, channel: Id, id: Id) -> Option<MessageView<'_>> {
        let msg = self.visible_message(channel, id)?;
        Some(MessageView {
            id,
            channel,
            author: msg.author.id,
            content: &msg.content,
        })
    }
    fn group_member(&self, channel: Id, user: Id) -> Option<UserView<'_>> {
        if self.selected_channel() != Some(channel) {
            return None;
        }
        let ch = self.visible_channel(channel)?;
        if ch.kind != channel_kind::GROUP_DM {
            return None;
        }
        let me = self.store.me.as_ref()?;
        let member = if me.id == user {
            me
        } else {
            ch.recipients.iter().find(|u| u.id == user)?
        };
        Some(UserView {
            id: member.id,
            username: &member.username,
        })
    }
    fn user(&self, id: Id) -> Option<UserView<'_>> {
        let user = self.visible_user(id)?;
        Some(UserView {
            id: user.id,
            username: &user.username,
        })
    }
    fn member(&self, guild: Id, user: Id) -> Option<MemberView<'_>> {
        self.guild(guild)?;
        if self
            .selected_channel()
            .and_then(|id| self.visible_channel(id))
            .and_then(|ch| ch.guild_id)
            != Some(guild)
        {
            return None;
        }
        let m = self.store.members.get(&(guild, user))?;
        Some(MemberView {
            user,
            guild,
            nick: m.nick.as_deref(),
            roles: &m.roles,
        })
    }
    fn role(&self, guild: Id, role: Id) -> Option<RoleView<'_>> {
        self.guild(guild)?;
        let r = self
            .store
            .guilds
            .get(&guild)?
            .guild
            .roles
            .iter()
            .find(|r| r.id == role)?;
        Some(RoleView {
            id: r.id,
            name: &r.name,
            color: r.color,
            position: r.position,
        })
    }
    fn permissions(&self, channel: Id) -> Option<u64> {
        self.store.channel_perms(self.visible_channel(channel)?)
    }
    fn relationship(&self, user: Id) -> Option<RelationshipView> {
        self.store.me.as_ref()?;
        let rel = self.store.relationships.get(&user)?;
        Some(RelationshipView {
            user: rel.id,
            kind: rel.kind,
            ignored: rel.user_ignored,
        })
    }
    fn presence(&self, user: Id) -> Option<PresenceView<'_>> {
        self.user(user)?;
        let p = self.store.presences.get(&user)?;
        Some(PresenceView {
            status: &p.status,
            desktop: p.client_status.desktop.as_deref(),
            mobile: p.client_status.mobile.as_deref(),
            web: p.client_status.web.as_deref(),
        })
    }
    fn voice(&self, channel: Id) -> Option<VoiceView<'_>> {
        let ch = self.visible_channel(channel)?;
        if !channel_kind::is_voice(ch.kind)
            && !matches!(ch.kind, channel_kind::DM | channel_kind::GROUP_DM)
        {
            return None;
        }
        Some(VoiceView {
            channel,
            participants: self.store.voice.get(&channel)?.as_slice(),
        })
    }
    fn read_state(&self, channel: Id) -> Option<ReadStateView> {
        self.visible_channel(channel)?;
        let r = self.store.read_states.get(&channel)?;
        Some(ReadStateView {
            last_read: r.last_read,
            mentions: r.mentions,
        })
    }
    fn emoji(&self, guild: Id, id: Id) -> Option<ExpressionView<'_>> {
        self.guild(guild)?;
        let e = self
            .store
            .guilds
            .get(&guild)?
            .guild
            .emojis
            .iter()
            .find(|e| e.id == Some(id))?;
        Some(ExpressionView {
            id,
            name: e.name.as_deref()?,
            available: e.available,
        })
    }
    fn sticker(&self, guild: Id, id: Id) -> Option<ExpressionView<'_>> {
        self.guild(guild)?;
        let e = self
            .store
            .guilds
            .get(&guild)?
            .guild
            .stickers
            .iter()
            .find(|e| e.id == id)?;
        Some(ExpressionView {
            id,
            name: &e.name,
            available: e.available,
        })
    }
    fn scheduled_event(&self, guild: Id, id: Id) -> Option<ScheduledEventView<'_>> {
        self.guild(guild)?;
        let e = self.store.scheduled_events.get(&guild)?.get(&id)?;
        if let Some(channel) = e.channel_id {
            if self.visible_channel(channel)?.guild_id != Some(guild) {
                return None;
            }
        }
        Some(ScheduledEventView {
            id,
            guild,
            channel: e.channel_id,
            name: &e.name,
            description: e.description.as_deref(),
            starts_at: &e.scheduled_start_time,
            ends_at: e.scheduled_end_time.as_deref(),
            status: e.status,
            kind: e.entity_type,
            user_count: e.user_count,
        })
    }
    fn user_details(&self, id: Id) -> Option<UserDetails<'_>> {
        let user = self.visible_user(id)?;
        Some(UserDetails {
            id,
            display_name: user.display_name(),
            avatar_hash: user.avatar.as_deref(),
            bot: user.bot,
            public_flags: user.public_flags,
        })
    }
    fn guild_details(&self, id: Id) -> Option<GuildDetails<'_>> {
        self.guild(id)?;
        let g = &self.store.guilds.get(&id)?.guild;
        Some(GuildDetails {
            id,
            icon_hash: g.icon.as_deref(),
            owner: g.owner_id,
            member_count: g.member_count,
        })
    }
    fn channel_details(&self, id: Id) -> Option<ChannelDetails<'_>> {
        let ch = self.visible_channel(id)?;
        Some(ChannelDetails {
            parent: ch.parent_id.filter(|p| self.visible_channel(*p).is_some()),
            topic: ch.topic.as_deref(),
            nsfw: ch.nsfw,
            archived: ch.archived(),
            locked: ch.locked(),
            slowmode_seconds: ch.rate_limit_per_user,
            muted: self.store.channel_muted(id),
        })
    }
    fn message_details(&self, channel: Id, message: Id) -> Option<MessageDetails<'_>> {
        let m = self.visible_message(channel, message)?;
        let reply = m
            .message_reference
            .as_ref()
            .filter(|r| r.kind == 0)
            .and_then(|r| {
                let id = r.message_id?;
                let ch = r.channel_id.unwrap_or(channel);
                self.visible_message(ch, id).map(|_| (ch, id))
            });
        Some(MessageDetails {
            timestamp: &m.timestamp,
            edited_timestamp: m.edited_timestamp.as_deref(),
            kind: m.kind,
            pinned: m.pinned,
            reply,
            attachment_count: m.attachments.len(),
            reaction_count: m.reactions.len(),
            embed_count: m.embeds.len(),
        })
    }
    fn attachment(&self, channel: Id, message: Id, attachment: Id) -> Option<AttachmentView<'_>> {
        let a = self
            .visible_message(channel, message)?
            .attachments
            .iter()
            .find(|a| a.id == attachment)?;
        Some(AttachmentView {
            id: a.id,
            filename: &a.filename,
            content_type: a.content_type.as_deref(),
            size: a.size,
            width: a.width,
            height: a.height,
            description: a.description.as_deref(),
        })
    }
    fn attachments(
        &self,
        channel: Id,
        message: Id,
        page: IndexPage,
    ) -> Option<Vec<AttachmentView<'_>>> {
        let m = self.visible_message(channel, message)?;
        Some(page.collect(m.attachments.iter().map(|a| AttachmentView {
            id: a.id,
            filename: &a.filename,
            content_type: a.content_type.as_deref(),
            size: a.size,
            width: a.width,
            height: a.height,
            description: a.description.as_deref(),
        })))
    }
    fn reactions(
        &self,
        channel: Id,
        message: Id,
        page: IndexPage,
    ) -> Option<Vec<ReactionView<'_>>> {
        let m = self.visible_message(channel, message)?;
        Some(page.collect(m.reactions.iter().map(|r| ReactionView {
            emoji: r.emoji.id,
            name: r.emoji.name.as_deref(),
            animated: r.emoji.animated,
            count: r.count,
            reacted_by_me: r.me,
        })))
    }
    fn voice_participant(&self, channel: Id, user: Id) -> Option<VoiceParticipantView> {
        if !self.voice(channel)?.participants.contains(&user) {
            return None;
        }
        let f = self.store.voice_flags.get(&(channel, user))?;
        Some(VoiceParticipantView {
            user,
            muted: f.muted,
            deafened: f.deafened,
            streaming: f.streaming,
            video: f.video,
        })
    }
    fn typing(&self, channel: Id, page: IndexPage) -> Option<Vec<TypingView<'_>>> {
        self.visible_channel(channel)?;
        Some(
            page.collect(
                self.store
                    .typing
                    .get(&channel)
                    .into_iter()
                    .flatten()
                    .filter(|t| t.since.elapsed() < std::time::Duration::from_secs(10))
                    .map(|t| TypingView {
                        user: t.user,
                        display_name: &t.name,
                    }),
            ),
        )
    }
    fn activities(&self, user: Id, page: IndexPage) -> Option<Vec<ActivityView<'_>>> {
        self.visible_user(user)?;
        let activities = if self.store.me_id() == Some(user) {
            &self.store.my_activities
        } else {
            &self.store.presences.get(&user)?.activities
        };
        Some(page.collect(activities.iter().map(|a| ActivityView {
            kind: a.kind,
            name: &a.name,
            state: a.state.as_deref(),
            details: a.details.as_deref(),
        })))
    }
    fn profile(&self, user: Id, guild: Option<Id>) -> Option<ProfileView<'_>> {
        let p = self.visible_profile(user, guild)?;
        let meta = if guild.is_some() {
            p.guild_member_profile.as_ref()
        } else {
            p.user_profile.as_ref()
        };
        let badges = if guild.is_some() {
            &p.guild_badges
        } else {
            &p.badges
        };
        Some(ProfileView {
            user,
            guild,
            bio: meta.and_then(|m| m.bio.as_deref()),
            pronouns: meta.and_then(|m| m.pronouns.as_deref()),
            banner_hash: meta.and_then(|m| m.banner.as_deref()),
            accent_color: meta.and_then(|m| m.accent_color),
            badge_count: badges.len(),
        })
    }
    fn profile_badges(
        &self,
        user: Id,
        guild: Option<Id>,
        page: IndexPage,
    ) -> Option<Vec<ProfileBadgeView<'_>>> {
        let p = self.visible_profile(user, guild)?;
        let badges = if guild.is_some() {
            &p.guild_badges
        } else {
            &p.badges
        };
        Some(page.collect(badges.iter().map(|b| ProfileBadgeView {
            id: &b.id,
            description: &b.description,
            icon_hash: &b.icon,
        })))
    }
    fn notification_preferences(&self, channel: Id) -> Option<NotificationPreferencesView> {
        let ch = self.visible_channel(channel)?;
        Some(NotificationPreferencesView {
            channel_muted: self.store.channel_muted(channel),
            guild_muted: ch.guild_id.is_some_and(|g| self.store.guild_muted(g)),
            override_level: self.store.channel_notify.get(&channel).copied(),
            pinned_dm: ch.guild_id.is_none() && self.store.pinned_dms.contains(&channel),
        })
    }
    fn thread(&self, channel: Id) -> Option<ThreadView<'_>> {
        let ch = self.visible_channel(channel)?;
        if !channel_kind::is_thread(ch.kind) {
            return None;
        }
        let parent = ch.parent_id?;
        self.visible_channel(parent)?;
        let meta = ch.thread_metadata.as_ref()?;
        Some(ThreadView {
            channel,
            parent,
            archived: meta.archived,
            locked: meta.locked,
            joined: self.store.joined_threads.contains(&channel),
            message_count: ch.message_count,
            created_at: meta.create_timestamp.as_deref(),
        })
    }
    fn embeds(&self, channel: Id, message: Id, page: IndexPage) -> Option<Vec<EmbedView<'_>>> {
        let m = self.visible_message(channel, message)?;
        Some(page.collect(m.embeds.iter().map(|e| EmbedView {
            kind: e.kind.as_deref(),
            title: e.title.as_deref(),
            description: e.description.as_deref(),
            image_size: e.image.as_ref().and_then(|m| Some((m.width?, m.height?))),
            video_size: e.video.as_ref().and_then(|m| Some((m.width?, m.height?))),
            field_count: e.fields.len(),
        })))
    }
    fn own_voice(&self) -> Option<OwnVoiceView> {
        self.store.me.as_ref()?;
        let v = self.own_voice?;
        let ch = self.visible_channel(v.channel)?;
        if !channel_kind::is_voice(ch.kind)
            && !matches!(ch.kind, channel_kind::DM | channel_kind::GROUP_DM)
        {
            return None;
        }
        Some(v)
    }
    fn account_locale(&self) -> Option<&str> {
        self.store.me.as_ref()?;
        self.store.account_locale.as_deref()
    }
    fn theme(&self) -> Option<ThemeView> {
        self.store.me.as_ref()?;
        self.theme
    }
    fn client_preferences(&self) -> Option<ClientPreferencesView> {
        self.store.me.as_ref()?;
        self.client_preferences
    }
    fn draft_selection(&self) -> Option<DraftSelectionView> {
        let selection = self.selection?;
        selection.selected(self.draft()?)?;
        Some(selection)
    }
    fn draft(&self) -> Option<DraftView<'_>> {
        let mut draft = self.draft?;
        if self.selected_channel() != Some(draft.channel) {
            return None;
        }
        draft.reply = draft
            .reply
            .filter(|id| self.visible_message(draft.channel, *id).is_some());
        Some(draft)
    }
    fn profile_connections(
        &self,
        user: Id,
        page: IndexPage,
    ) -> Option<Vec<PublicConnectionView<'_>>> {
        if self.client_preferences.is_some_and(|p| p.streamer_mode) {
            return None;
        }
        let p = self.visible_profile(user, None)?;
        Some(
            page.collect(p.connected_accounts.iter().map(|c| PublicConnectionView {
                kind: &c.kind,
                name: &c.name,
                verified: c.verified,
            })),
        )
    }
    fn channel_unread(&self, channel: Id) -> Option<bool> {
        self.visible_channel(channel)?;
        self.store.read_states.get(&channel)?;
        Some(self.store.is_unread(channel))
    }
    fn account_preferences(&self) -> Option<AccountPreferencesView<'_>> {
        let me = self.store.me.as_ref()?;
        Some(AccountPreferencesView {
            status: &self.store.my_status,
            premium_type: me.premium_type,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::ChannelMessages;
    use discord::model::{Message, User};

    #[test]
    fn only_current_account_visible_and_loaded_messages_are_exposed() {
        let mut store = Store::default();
        let dm = Id(10);
        let unknown_guild_channel = Id(20);
        let hidden = Id(30);
        store.channels.insert(
            dm,
            Channel {
                id: dm,
                kind: channel_kind::DM,
                ..Default::default()
            },
        );
        store.channels.insert(
            unknown_guild_channel,
            Channel {
                id: unknown_guild_channel,
                guild_id: Some(Id(40)),
                kind: channel_kind::GUILD_TEXT,
                name: Some("not authorized".into()),
                ..Default::default()
            },
        );
        store.channels.insert(
            hidden,
            Channel {
                id: hidden,
                kind: channel_kind::DM,
                flags: Channel::FLAG_OBFUSCATED,
                ..Default::default()
            },
        );
        store.messages.insert(
            dm,
            ChannelMessages {
                loaded: true,
                list: vec![
                    Message {
                        id: Id(1),
                        channel_id: dm,
                        content: "visible".into(),
                        ..Default::default()
                    },
                    Message {
                        id: Id(2),
                        channel_id: dm,
                        meta: discord::model::LocalMeta {
                            deleted: true,
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
        );
        assert!(View::new(&store, Some(dm), None).channel(dm).is_none());
        store.me = Some(User {
            id: Id(100),
            username: "demo".into(),
            ..Default::default()
        });
        let v = View::new(&store, Some(dm), Some(Id(40)));
        assert_eq!(v.selected_channel(), Some(dm));
        assert!(v.selected_guild().is_none());
        assert_eq!(v.current_user().unwrap().id, Id(100));
        assert_eq!(v.message(dm, Id(1)).unwrap().content, "visible");
        assert!(v.message(dm, Id(2)).is_none());
        assert!(v.channel(unknown_guild_channel).is_none());
        assert!(v.channel(hidden).is_none());
        assert!(v.message(unknown_guild_channel, Id(1)).is_none());
        use rencord::query::{Collection, PageRequest};
        let page = PageRequest {
            after: None,
            limit: 100,
        };
        assert_eq!(
            v.collection(Collection::Channels { guild: None }, page)
                .unwrap()
                .ids,
            vec![dm]
        );
        assert_eq!(
            v.collection(Collection::Messages { channel: dm }, page)
                .unwrap()
                .ids,
            vec![Id(1)]
        );
        assert!(v
            .collection(Collection::Messages { channel: hidden }, page)
            .is_none());
        assert!(v
            .collection(
                Collection::Channels {
                    guild: Some(Id(40))
                },
                page
            )
            .is_none());
    }
    #[test]
    fn actual_guild_permissions_gate_store_views_and_unknown_data() {
        use serde_json::json;
        let mut store = Store::default();
        store.me = Some(User {
            id: Id(1),
            username: "demo".into(),
            ..Default::default()
        });
        let rights = (permissions::VIEW_CHANNEL | (1 << 16)).to_string();
        let guild = store.upsert_guild(&json!({
            "id":"500","name":"Server",
            "roles":[{"id":"500","name":"everyone","permissions":rights,"position":0}],
            "channels":[
                {"id":"10","type":0,"name":"visible"},
                {"id":"11","type":0,"name":"hidden","permission_overwrites":[{"id":"500","type":0,"allow":"0","deny":"1024"}]}
            ]
        })).unwrap();
        let visible = Id(10);
        let hidden = Id(11);
        assert!(
            View::new(&store, Some(visible), Some(guild))
                .channel(visible)
                .is_none(),
            "unknown roles must deny"
        );
        store.my_roles.insert(guild, vec![]);
        store.upsert_channel(
            &json!({"id":"12","type":12,"guild_id":"500","parent_id":"10","name":"private"}),
        );
        store.upsert_channel(
            &json!({"id":"13","type":11,"guild_id":"500","parent_id":"99","name":"unknown-parent"}),
        );
        store.remember_member(
            guild,
            &json!({"user":{"id":"2","username":"friend"},"nick":"member","roles":["500"]}),
        );
        store.users.insert(
            Id(2),
            User {
                id: Id(2),
                username: "friend".into(),
                ..Default::default()
            },
        );
        store.users.insert(
            Id(3),
            User {
                id: Id(3),
                username: "not in selected context".into(),
                ..Default::default()
            },
        );
        store.messages.insert(
            visible,
            ChannelMessages {
                loaded: true,
                list: vec![Message {
                    id: Id(8),
                    channel_id: visible,
                    content: "ok".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        );
        let view = View::new(&store, Some(visible), Some(guild));
        assert_eq!(view.channel(visible).unwrap().name, Some("visible"));
        assert!(view.channel(hidden).is_none());
        use rencord::query::{Collection, PageRequest};
        let page = PageRequest {
            after: None,
            limit: 100,
        };
        assert_eq!(
            view.collection(Collection::Channels { guild: Some(guild) }, page)
                .unwrap()
                .ids,
            vec![visible]
        );
        assert_eq!(
            view.collection(Collection::Members { guild }, page)
                .unwrap()
                .ids,
            vec![Id(2)]
        );
        assert_eq!(
            view.collection(Collection::Roles { guild }, page)
                .unwrap()
                .ids,
            vec![guild]
        );
        assert_eq!(
            view.collection(Collection::Messages { channel: visible }, page)
                .unwrap()
                .ids,
            vec![Id(8)]
        );
        assert!(view
            .collection(Collection::Messages { channel: hidden }, page)
            .is_none());

        assert!(view.channel(Id(12)).is_none());
        assert!(view.channel(Id(13)).is_none());
        assert_eq!(
            view.permissions(visible).unwrap() & permissions::VIEW_CHANNEL,
            permissions::VIEW_CHANNEL
        );
        assert!(view.permissions(hidden).is_none());
        assert_eq!(view.member(guild, Id(2)).unwrap().nick, Some("member"));
        assert!(view.user(Id(3)).is_none());
        assert_eq!(view.user(Id(2)).unwrap().username, "friend");
        assert_eq!(view.role(guild, guild).unwrap().name, "everyone");
        assert_eq!(view.message(visible, Id(8)).unwrap().content, "ok");
        assert!(View::new(&store, Some(hidden), Some(guild))
            .member(guild, Id(2))
            .is_none());
        store.joined_threads.insert(Id(12));
        assert!(View::new(&store, Some(visible), Some(guild))
            .channel(Id(12))
            .is_some());
        store.messages.get_mut(&visible).unwrap().stale = true;
        assert!(View::new(&store, Some(visible), Some(guild))
            .message(visible, Id(8))
            .is_none());
    }
}

#[cfg(test)]
mod phase_b_tests {
    use super::*;
    use crate::store::ChannelMessages;
    use discord::model::{Message, User};
    use serde_json::json;
    const PAGE: IndexPage = IndexPage {
        offset: 0,
        limit: 100,
    };
    fn fixture() -> (Store, Id, Id) {
        let mut store = Store::default();
        store.me = Some(User {
            id: Id(1),
            username: "owner".into(),
            ..Default::default()
        });
        let guild=store.upsert_guild(&json!({
            "id":"500","name":"Server","owner_id":"1","member_count":5,
            "roles":[{"id":"500","name":"everyone","permissions":"66560","position":0}],
            "channels":[{"id":"10","type":0,"name":"chat","topic":"visible"},
                {"id":"11","type":0,"name":"hidden","permission_overwrites":[{"id":"500","type":0,"allow":"0","deny":"1024"}]},
                {"id":"12","type":2,"name":"voice"}]
        })).unwrap();
        store.my_roles.insert(guild, vec![]);
        // A normal member (not the owner) is required for deny tests.
        store.guilds.get_mut(&guild).unwrap().guild.owner_id = Some(Id(99));
        store.remember_member(
            guild,
            &json!({"user":{"id":"2","username":"peer"},"roles":[]}),
        );
        store.users.insert(
            Id(2),
            User {
                id: Id(2),
                username: "peer".into(),
                global_name: Some("Peer".into()),
                ..Default::default()
            },
        );
        store.users.insert(
            Id(3),
            User {
                id: Id(3),
                username: "unrelated".into(),
                ..Default::default()
            },
        );
        let message:Message=serde_json::from_value(json!({
            "id":"20","channel_id":"10","author":{"id":"2","username":"peer"},"content":"test","timestamp":"2026-12-07T00:00:00Z",
            "attachments":[{"id":"30","filename":"photo.png","size":10,"url":"https://example.invalid/secret","proxy_url":"https://example.invalid/proxy","content_type":"image/png"}],
            "reactions":[{"count":2,"me":true,"emoji":{"name":"x"}}],
            "message_reference":{"message_id":"21","channel_id":"11"}
        })).unwrap();
        store.messages.insert(
            Id(10),
            ChannelMessages {
                loaded: true,
                list: vec![message.clone()],
                ..Default::default()
            },
        );
        let mut hidden = message;
        hidden.channel_id = Id(11);
        hidden.id = Id(21);
        store.messages.insert(
            Id(11),
            ChannelMessages {
                loaded: true,
                list: vec![hidden],
                ..Default::default()
            },
        );
        (store, guild, Id(10))
    }
    #[test]
    fn contextual_command_families_resolve_only_real_store_targets() {
        use rencord::{
            commands::{MenuCommand, MenuTarget},
            services::Capability,
            Cx, Plugin, PluginMeta, Rencord,
        };
        struct Probe;
        impl Plugin for Probe {
            fn meta(&self) -> PluginMeta {
                PluginMeta {
                    id: "ContextFixture",
                    name: "ContextFixture",
                    description: "",
                    authors: &[],
                    vencord_equivalent: None,
                    default_enabled: true,
                }
            }
            fn capabilities(&self) -> &'static [Capability] {
                &[Capability::LocalNotification]
            }
            fn menu_commands(&self, _: &Cx, _: MenuTarget) -> Vec<MenuCommand> {
                vec![MenuCommand {
                    id: "fixture",
                    label: "Fixture",
                    capability: Capability::LocalNotification,
                }]
            }
        }
        let (mut store, guild, channel) = fixture();
        let mut r = Rencord::load_with(None, vec![Box::new(Probe)]);
        r.set_me(Some(Id(1)));
        r.set_grant(0, Capability::LocalNotification, true).unwrap();
        let profiles = HashMap::from([(
            (Id(2), None),
            Ok(
                serde_json::from_value(serde_json::json!({"user":{"id":"2","username":"peer"}}))
                    .unwrap(),
            ),
        )]);
        store.voice_state_update(
            &serde_json::json!({"guild_id":"500","user_id":"2","channel_id":"12"}),
        );
        let view = View::new(&store, Some(channel), Some(guild)).with_profiles(&profiles);
        for target in [
            MenuTarget::Global,
            MenuTarget::Channel(channel),
            MenuTarget::Guild(guild),
            MenuTarget::Composer(channel),
            MenuTarget::User(Id(2)),
            MenuTarget::Member { guild, user: Id(2) },
            MenuTarget::Role { guild, role: guild },
            MenuTarget::Message {
                channel,
                message: Id(20),
            },
            MenuTarget::Attachment {
                channel,
                message: Id(20),
                attachment: Id(30),
            },
            MenuTarget::VoiceParticipant {
                channel: Id(12),
                user: Id(2),
            },
            MenuTarget::Profile {
                user: Id(2),
                guild: None,
            },
        ] {
            assert_eq!(r.menu_commands(target, &view).len(), 1, "{target:?}");
        }
        for target in [
            MenuTarget::Channel(Id(11)),
            MenuTarget::Composer(Id(11)),
            MenuTarget::User(Id(3)),
            MenuTarget::Attachment {
                channel,
                message: Id(20),
                attachment: Id(31),
            },
            MenuTarget::Profile {
                user: Id(3),
                guild: None,
            },
            MenuTarget::VoiceParticipant {
                channel: Id(12),
                user: Id(3),
            },
        ] {
            assert!(r.menu_commands(target, &view).is_empty(), "{target:?}");
        }
    }

    #[test]
    fn message_metadata_reuses_the_same_visibility_boundary() {
        let (mut store, guild, channel) = fixture();
        let view = View::new(&store, Some(channel), Some(guild));
        assert_eq!(view.guild_details(guild).unwrap().member_count, Some(5));
        assert_eq!(
            view.channel_details(channel).unwrap().topic,
            Some("visible")
        );
        assert_eq!(view.user_details(Id(2)).unwrap().display_name, "Peer");
        assert!(view.user_details(Id(3)).is_none());
        let details = view.message_details(channel, Id(20)).unwrap();
        assert_eq!(details.reply, None);
        assert_eq!(details.attachment_count, 1);
        assert_eq!(
            view.attachments(channel, Id(20), PAGE).unwrap()[0].filename,
            "photo.png"
        );
        assert_eq!(view.reactions(channel, Id(20), PAGE).unwrap()[0].count, 2);
        assert!(view.attachments(Id(11), Id(21), PAGE).is_none());
        assert!(view.reactions(Id(11), Id(21), PAGE).is_none());
        store.messages.get_mut(&channel).unwrap().from_cache = true;
        let view = View::new(&store, Some(channel), Some(guild));
        assert!(view.message_details(channel, Id(20)).is_none());
        assert!(view.attachments(channel, Id(20), PAGE).is_none());
        store.messages.get_mut(&channel).unwrap().from_cache = false;
        store.guilds.get_mut(&guild).unwrap().guild.roles[0].permissions =
            permissions::VIEW_CHANNEL.to_string();
        let view = View::new(&store, Some(channel), Some(guild));
        assert!(view.channel(channel).is_some());
        assert!(view.reactions(channel, Id(20), PAGE).is_none());
    }
    #[test]
    fn profiles_and_voice_require_known_visible_context() {
        let (mut store, guild, channel) = fixture();
        let profiles=HashMap::from([
            ((Id(2),None),Ok(serde_json::from_value(json!({"user":{"id":"2","username":"peer"},"user_profile":{"bio":"known"},"badges":[{"id":"badge","description":"Badge","icon":"hash"}]})).unwrap())),
            ((Id(3),None),Ok(serde_json::from_value(json!({"user":{"id":"3","username":"unrelated"},"user_profile":{"bio":"unrelated"}})).unwrap())),
        ]);
        store.voice_state_update(
            &json!({"guild_id":"500","user_id":"2","channel_id":"12","self_mute":true}),
        );
        let view = View::new(&store, Some(channel), Some(guild)).with_profiles(&profiles);
        assert_eq!(view.profile(Id(2), None).unwrap().bio, Some("known"));
        assert_eq!(
            view.profile_badges(Id(2), None, PAGE).unwrap()[0].id,
            "badge"
        );
        assert!(view.profile(Id(3), None).is_none());
        assert!(view.profile(Id(2), Some(guild)).is_none());
        assert!(view.voice_participant(Id(12), Id(2)).unwrap().muted);
        assert!(view.voice_participant(Id(12), Id(3)).is_none());
        assert_eq!(store.voice_channel_in(Some(guild), Id(2)), Some(Id(12)));
        store.voice_state_update(&json!({"guild_id":"500","user_id":"2","channel_id":null}));
        let view = View::new(&store, Some(channel), Some(guild)).with_profiles(&profiles);
        assert!(view.voice_participant(Id(12), Id(2)).is_none());
        assert_eq!(store.voice_channel_in(Some(guild), Id(2)), None);
        store.me = None;
        let view = View::new(&store, Some(channel), Some(guild)).with_profiles(&profiles);
        assert!(view.profile(Id(2), None).is_none());
        assert!(view.notification_preferences(channel).is_none());
    }
    #[test]
    fn typing_snapshot_excludes_expired_and_hidden_entries() {
        let (mut store, guild, channel) = fixture();
        store.typing_start(&json!({"channel_id":"10","user_id":"2"}));
        store.typing_start(&json!({"channel_id":"10","user_id":"3"}));
        store.typing.get_mut(&channel).unwrap()[1].since =
            std::time::Instant::now() - std::time::Duration::from_secs(11);
        let view = View::new(&store, Some(channel), Some(guild));
        assert_eq!(
            view.typing(channel, PAGE)
                .unwrap()
                .iter()
                .map(|t| t.user)
                .collect::<Vec<_>>(),
            vec![Id(2)]
        );
        assert!(view.typing(Id(11), PAGE).is_none());
    }
}

#[cfg(test)]
mod phase_b_client_view_tests {
    use super::*;
    use discord::model::User;
    #[test]
    fn client_preferences_and_draft_do_not_cross_selected_channel_or_account() {
        let mut store = Store::default();
        store.me = Some(User {
            id: Id(1),
            username: "test".into(),
            ..Default::default()
        });
        store.account_locale = Some("en-US".into());
        for id in [Id(10), Id(20)] {
            store.channels.insert(
                id,
                Channel {
                    id,
                    kind: channel_kind::DM,
                    ..Default::default()
                },
            );
        }
        let prefs = ClientPreferencesView {
            reduced_motion: true,
            high_contrast: false,
            hour24: true,
            spellcheck: false,
            desktop_notifications: false,
            streamer_mode: false,
        };
        let draft = DraftView {
            channel: Id(10),
            text: "local",
            reply: Some(Id(99)),
            upload_count: 2,
        };
        let view = View::new(&store, Some(Id(10)), None)
            .with_client_preferences(prefs)
            .with_draft(Some(draft));
        assert_eq!(view.account_locale(), Some("en-US"));
        assert_eq!(view.client_preferences(), Some(prefs));
        assert_eq!(view.draft().unwrap().reply, None);
        assert_eq!(view.draft().unwrap().text, "local");
        assert!(View::new(&store, Some(Id(20)), None)
            .with_draft(Some(draft))
            .draft()
            .is_none());
        store.me = None;
        let view = View::new(&store, Some(Id(10)), None)
            .with_client_preferences(prefs)
            .with_draft(Some(draft));
        assert!(view.account_locale().is_none());
        assert!(view.client_preferences().is_none());
        assert!(view.draft().is_none());
    }
    #[test]
    fn expiration_removes_old_typing_state_and_returns_changed_channels() {
        let mut store = Store::default();
        store.typing_start(&serde_json::json!({"channel_id":"10","user_id":"2"}));
        store.typing_start(&serde_json::json!({"channel_id":"20","user_id":"2"}));
        let now = std::time::Instant::now();
        store.typing.get_mut(&Id(10)).unwrap()[0].since = now - std::time::Duration::from_secs(11);
        assert_eq!(store.expire_typing(now), vec![Id(10)]);
        assert!(!store.typing.contains_key(&Id(10)));
        assert_eq!(store.typing[&Id(20)].len(), 1);
        assert!(store.expire_typing(now).is_empty());
    }
}

#[cfg(test)]
mod phase_b_thread_media_tests {
    use super::*;
    use crate::store::ChannelMessages;
    use serde_json::json;
    #[test]
    fn thread_and_embed_metadata_respect_access_and_loaded_state() {
        let mut store = Store::default();
        store.me = Some(User {
            id: Id(1),
            username: "demo".into(),
            ..Default::default()
        });
        let guild=store.upsert_guild(&json!({
            "id":"500","name":"Guild",
            "roles":[{"id":"500","name":"everyone","permissions":"66560","position":0}],
            "channels":[{"id":"10","type":0,"name":"parent"},{"id":"12","type":2,"name":"voice"}]
        })).unwrap();
        store.my_roles.insert(guild, vec![]);
        store.upsert_channel(&json!({"id":"11","type":12,"guild_id":"500","parent_id":"10","thread_metadata":{"archived":false,"locked":true},"message_count":7}));
        store.messages.insert(Id(11),ChannelMessages{loaded:true,list:vec![serde_json::from_value(json!({"id":"20","channel_id":"11","embeds":[{"type":"image","title":"Visible","image":{"url":"https://example.invalid/signed","width":400,"height":300}}]})).unwrap()],..Default::default()});
        let page = IndexPage {
            offset: 0,
            limit: 100,
        };
        let view = View::new(&store, Some(Id(10)), Some(guild));
        assert!(view.thread(Id(11)).is_none());
        assert!(view.embeds(Id(11), Id(20), page).is_none());
        store.joined_threads.insert(Id(11));
        let view = View::new(&store, Some(Id(10)), Some(guild));
        let thread = view.thread(Id(11)).unwrap();
        assert!(thread.joined && thread.locked);
        assert_eq!(thread.message_count, Some(7));
        assert_eq!(
            view.embeds(Id(11), Id(20), page).unwrap()[0].image_size,
            Some((400, 300))
        );
        let voice = OwnVoiceView {
            channel: Id(12),
            connected: true,
            muted: false,
            deafened: false,
        };
        assert_eq!(
            View::new(&store, Some(Id(10)), Some(guild))
                .with_own_voice(Some(voice))
                .own_voice(),
            Some(voice)
        );
        assert!(View::new(&store, Some(Id(10)), Some(guild))
            .with_own_voice(Some(OwnVoiceView {
                channel: Id(11),
                ..voice
            }))
            .own_voice()
            .is_none());
        store.messages.get_mut(&Id(11)).unwrap().stale = true;
        assert!(View::new(&store, Some(Id(10)), Some(guild))
            .embeds(Id(11), Id(20), page)
            .is_none());
        store.joined_threads.clear();
        assert!(View::new(&store, Some(Id(10)), Some(guild))
            .thread(Id(11))
            .is_none());
    }
}

#[cfg(test)]
mod scheduled_event_tests {
    use super::*;
    use serde_json::json;
    fn event(id: u64, channel: Option<u64>) -> serde_json::Value {
        json!({"id":id.to_string(),"guild_id":"500","channel_id":channel.map(|c|c.to_string()),"name":"Meeting","description":"Planning","scheduled_start_time":"2026-12-08T00:00:00Z","scheduled_end_time":null,"status":1,"entity_type":if channel.is_some(){2}else{3},"privacy_level":2,"user_count":5})
    }
    #[test]
    fn scheduled_events_ready_updates_and_cleanup_are_authorized() {
        let mut store = Store::default();
        store.me = Some(User {
            id: Id(1),
            username: "fixture".into(),
            ..Default::default()
        });
        let guild=store.upsert_guild(&json!({
            "id":"500","name":"Guild","owner_id":"99",
            "roles":[{"id":"500","name":"everyone","permissions":"1024","position":0}],
            "channels":[{"id":"10","name":"voice","type":2},{"id":"11","name":"hidden","type":2,"permission_overwrites":[{"id":"500","type":0,"allow":"0","deny":"1024"}]}],
            "guild_scheduled_events":serde_json::to_string(&vec![event(20,Some(10)),event(21,Some(11)),event(22,None)]).unwrap()
        })).unwrap();
        store.my_roles.insert(guild, vec![]);
        let page = rencord::query::PageRequest {
            after: None,
            limit: 100,
        };
        let list = rencord::query::Collection::ScheduledEvents { guild };
        let view = View::new(&store, Some(Id(10)), Some(guild));
        assert_eq!(
            view.collection(list, page).unwrap().ids,
            vec![Id(20), Id(22)]
        );
        assert!(view.scheduled_event(guild, Id(21)).is_none());
        assert_eq!(view.scheduled_event(guild, Id(20)).unwrap().name, "Meeting");
        let mut updated = event(20, Some(10));
        updated["name"] = json!("Updated");
        assert_eq!(store.scheduled_event_change(&updated, false), Some(guild));
        assert_eq!(
            View::new(&store, Some(Id(10)), Some(guild))
                .scheduled_event(guild, Id(20))
                .unwrap()
                .name,
            "Updated"
        );
        assert_eq!(
            store.scheduled_event_change(&event(22, None), true),
            Some(guild)
        );
        assert_eq!(
            View::new(&store, None, None)
                .collection(list, page)
                .unwrap()
                .ids,
            vec![Id(20)]
        );
        store.mark_guild_unavailable(guild);
        assert!(View::new(&store, None, None)
            .collection(list, page)
            .is_none());
        assert!(store.scheduled_event_change(&updated, false).is_none());
        store.remove_guild(guild);
        assert!(store.scheduled_events.is_empty());
    }
}
