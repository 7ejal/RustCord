//! Adapter from the real application store to Rencord's read-only SDK views.
//! Unlike some optimistic native UI permission helpers, this adapter denies
//! access when the data needed for a permission decision is missing.
use crate::store::Store;
use discord::model::{channel_kind, permissions, Channel, Id};
use rencord::events::{ChannelView, GuildView, MessageView, StoreView, UserView};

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
        if ch.kind == channel_kind::PRIVATE_THREAD && !self.store.joined_threads.contains(&id) {
            return None;
        }
        let guild = self.store.guilds.get(&ch.guild_id?)?;
        if guild.guild.unavailable {
            return None;
        }
        let perms = self.store.channel_perms(ch)?;
        (perms & permissions::VIEW_CHANNEL != 0).then_some(ch)
    }
}

impl StoreView for View<'_> {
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
    }
}
