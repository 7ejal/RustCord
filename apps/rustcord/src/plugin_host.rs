//! Adapter from the real application store to Rencord's read-only SDK views.
//! Unlike some optimistic native UI permission helpers, this adapter denies
//! access when the data needed for a permission decision is missing.
use crate::store::Store;
use discord::model::{channel_kind, permissions, Channel, Id};
use rencord::events::{
    AccountPreferencesView, ChannelView, ExpressionView, GuildView, MemberView, MessageView,
    PresenceView, ReadStateView, RelationshipView, RoleView, StoreView, UserView, VoiceView,
};

pub struct View<'a> {
    store: &'a Store,
    channel: Option<Id>,
    guild: Option<Id>,
}
impl<'a> View<'a> {
    pub fn new(store: &'a Store, channel: Option<Id>, guild: Option<Id>) -> Self {
        Self {
            store,
            channel,
            guild,
        }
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
        const READ_MESSAGE_HISTORY: u64 = 1 << 16;
        let ch = self.visible_channel(channel)?;
        if ch.guild_id.is_some() && self.store.channel_perms(ch)? & READ_MESSAGE_HISTORY == 0 {
            return None;
        }
        let cache = self.store.messages.get(&channel)?;
        if !cache.loaded || cache.stale || cache.from_cache {
            return None;
        }
        let msg = self.store.message(channel, id)?;
        if msg.channel_id != channel || msg.meta.deleted || msg.meta.pending || msg.meta.failed {
            return None;
        }
        Some(MessageView {
            id,
            channel,
            author: msg.author.id,
            content: &msg.content,
        })
    }
    fn user(&self, id: Id) -> Option<UserView<'_>> {
        let me = self.store.me.as_ref()?;
        if me.id == id {
            return self.current_user();
        }
        let from_relationship = self.store.relationships.get(&id);
        let from_channel = self
            .selected_channel()
            .and_then(|ch| self.visible_channel(ch))
            .and_then(|ch| ch.recipients.iter().find(|user| user.id == id));
        let member_visible = self
            .selected_channel()
            .and_then(|ch| self.visible_channel(ch))
            .and_then(|ch| ch.guild_id)
            .is_some_and(|g| self.store.members.contains_key(&(g, id)));
        if from_relationship.is_none() && from_channel.is_none() && !member_visible {
            return None;
        }
        let user = from_channel
            .or_else(|| from_relationship.and_then(|rel| rel.user.as_ref()))
            .or_else(|| self.store.users.get(&id))?;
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
