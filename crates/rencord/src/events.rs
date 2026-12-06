//! Typed, read-only events and narrowly scoped, host-authorized store views.
//! The application owns the store and decides which fields may be exposed.
use discord::model::Id;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    AccountChanged {
        signed_in: bool,
    },
    SelectionChanged {
        guild: Option<Id>,
        channel: Option<Id>,
    },
    MessageCreated {
        channel: Id,
        message: Id,
    },
    MessageUpdated {
        channel: Id,
        message: Id,
    },
    MessageDeleted {
        channel: Id,
        message: Id,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventMask(u8);
impl EventMask {
    pub const NONE: Self = Self(0);
    pub const ACCOUNT: Self = Self(1 << 0);
    pub const SELECTION: Self = Self(1 << 1);
    pub const MESSAGE_CREATED: Self = Self(1 << 2);
    pub const MESSAGE_UPDATED: Self = Self(1 << 3);
    pub const MESSAGE_DELETED: Self = Self(1 << 4);
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
    pub const fn contains(self, event: Event) -> bool {
        self.0 & event.mask().0 != 0
    }
}
impl Event {
    const fn mask(self) -> EventMask {
        match self {
            Self::AccountChanged { .. } => EventMask::ACCOUNT,
            Self::SelectionChanged { .. } => EventMask::SELECTION,
            Self::MessageCreated { .. } => EventMask::MESSAGE_CREATED,
            Self::MessageUpdated { .. } => EventMask::MESSAGE_UPDATED,
            Self::MessageDeleted { .. } => EventMask::MESSAGE_DELETED,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct UserView<'a> {
    pub id: Id,
    pub username: &'a str,
}
#[derive(Clone, Copy, Debug)]
pub struct ChannelView<'a> {
    pub id: Id,
    pub guild: Option<Id>,
    pub name: Option<&'a str>,
    pub kind: u8,
}
#[derive(Clone, Copy, Debug)]
pub struct GuildView<'a> {
    pub id: Id,
    pub name: &'a str,
}
#[derive(Clone, Copy, Debug)]
pub struct MessageView<'a> {
    pub id: Id,
    pub channel: Id,
    pub author: Id,
    pub content: &'a str,
}

/// No fetches, mutable Discord objects, authentication or raw gateway JSON.
/// None means absent, unavailable or not authorized; callers cannot distinguish.
pub trait StoreView {
    fn current_user(&self) -> Option<UserView<'_>>;
    fn selected_channel(&self) -> Option<Id>;
    fn selected_guild(&self) -> Option<Id>;
    fn channel(&self, id: Id) -> Option<ChannelView<'_>>;
    fn guild(&self, id: Id) -> Option<GuildView<'_>>;
    fn message(&self, channel: Id, id: Id) -> Option<MessageView<'_>>;
}
pub struct EventContext<'a> {
    pub plugin: &'a crate::PluginSettings,
    pub account_generation: u64,
    pub sequence: u64,
    /// None during lifecycle account transitions, before a host view is supplied.
    pub store: Option<&'a dyn StoreView>,
}
