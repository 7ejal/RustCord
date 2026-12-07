//! Typed, read-only events and narrowly scoped, host-authorized store views.
//! The application owns the store and decides which fields may be exposed.
use crate::tasks::{TaskError, TaskRequest};
use crate::timers::TimerRequest;
use discord::model::Id;
use std::time::Duration;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
};

pub(crate) type StorageWrites = Vec<(String, Option<serde_json::Value>)>;
pub type StorageValues = BTreeMap<String, serde_json::Value>;

pub(crate) fn valid_storage_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// Gateway lifecycle only; no error bodies, credentials or session IDs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConnectionState {
    #[default]
    Offline,
    Connecting,
    Ready,
    Reconnecting,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    ScheduledEventsChanged {
        guild: Id,
    },
    MessageClicked {
        channel: Id,
        message: Id,
        primary: bool,
    },
    ConnectionChanged {
        state: ConnectionState,
    },
    Ready {
        resumed: bool,
    },
    StoreRefreshed,
    MessageHistoryChanged {
        channel: Id,
    },
    ProfileChanged {
        user: Id,
        guild: Option<Id>,
    },
    PermissionsChanged {
        guild: Id,
    },
    ThemeChanged,
    ClientPreferencesChanged,
    OwnMediaStateChanged,
    DraftChanged {
        channel: Id,
    },
    VoiceConnectionChanged {
        channel: Option<Id>,
    },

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
    ChannelChanged {
        channel: Id,
    },
    ChannelListChanged,
    GuildChanged {
        guild: Id,
    },
    GuildListChanged,
    RolesChanged {
        guild: Id,
    },
    MembersChanged {
        guild: Id,
    },
    RelationshipChanged {
        user: Id,
    },
    RelationshipListChanged,
    PresenceChanged {
        user: Id,
    },
    VoiceChanged {
        channel: Id,
    },
    ReadStateChanged {
        channel: Id,
    },
    TypingChanged {
        channel: Id,
    },
    ReactionChanged {
        channel: Id,
        message: Id,
    },
    ExpressionsChanged {
        guild: Id,
    },
    AccountSettingsChanged,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventMask(u32);
impl EventMask {
    pub const NONE: Self = Self(0);
    pub const ACCOUNT: Self = Self(1 << 0);
    pub const SELECTION: Self = Self(1 << 1);
    pub const MESSAGE_CREATED: Self = Self(1 << 2);
    pub const MESSAGE_UPDATED: Self = Self(1 << 3);
    pub const MESSAGE_DELETED: Self = Self(1 << 4);
    pub const CHANNEL: Self = Self(1 << 5);
    pub const GUILD: Self = Self(1 << 6);
    pub const ROLE: Self = Self(1 << 7);
    pub const MEMBER: Self = Self(1 << 8);
    pub const RELATIONSHIP: Self = Self(1 << 9);
    pub const PRESENCE: Self = Self(1 << 10);
    pub const VOICE: Self = Self(1 << 11);
    pub const READ_STATE: Self = Self(1 << 12);
    pub const TYPING: Self = Self(1 << 13);
    pub const REACTION: Self = Self(1 << 14);
    pub const EXPRESSION: Self = Self(1 << 15);
    pub const SETTINGS: Self = Self(1 << 16);
    pub const CONNECTION: Self = Self(1 << 17);
    pub const REFRESH: Self = Self(1 << 18);
    pub const HISTORY: Self = Self(1 << 19);
    pub const PROFILE: Self = Self(1 << 20);
    pub const PERMISSIONS: Self = Self(1 << 21);
    pub const THEME: Self = Self(1 << 22);
    pub const CLIENT_PREFERENCES: Self = Self(1 << 23);
    pub const DRAFT: Self = Self(1 << 24);
    pub const MESSAGE_CLICK: Self = Self(1 << 25);
    pub const SCHEDULED_EVENTS: Self = Self(1 << 26);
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
            Self::ScheduledEventsChanged { .. } => EventMask::SCHEDULED_EVENTS,
            Self::AccountChanged { .. } => EventMask::ACCOUNT,
            Self::ConnectionChanged { .. } | Self::Ready { .. } => EventMask::CONNECTION,
            Self::StoreRefreshed => EventMask::REFRESH,
            Self::MessageHistoryChanged { .. } => EventMask::HISTORY,
            Self::ProfileChanged { .. } => EventMask::PROFILE,
            Self::PermissionsChanged { .. } => EventMask::PERMISSIONS,
            Self::ThemeChanged => EventMask::THEME,
            Self::ClientPreferencesChanged => EventMask::CLIENT_PREFERENCES,
            Self::DraftChanged { .. } => EventMask::DRAFT,
            Self::MessageClicked { .. } => EventMask::MESSAGE_CLICK,
            Self::OwnMediaStateChanged => EventMask::VOICE,
            Self::VoiceConnectionChanged { .. } => EventMask::VOICE,
            Self::SelectionChanged { .. } => EventMask::SELECTION,
            Self::MessageCreated { .. } => EventMask::MESSAGE_CREATED,
            Self::MessageUpdated { .. } => EventMask::MESSAGE_UPDATED,
            Self::MessageDeleted { .. } => EventMask::MESSAGE_DELETED,
            Self::ChannelChanged { .. } | Self::ChannelListChanged => EventMask::CHANNEL,
            Self::GuildChanged { .. } | Self::GuildListChanged => EventMask::GUILD,
            Self::RolesChanged { .. } => EventMask::ROLE,
            Self::MembersChanged { .. } => EventMask::MEMBER,
            Self::RelationshipChanged { .. } | Self::RelationshipListChanged => {
                EventMask::RELATIONSHIP
            }
            Self::PresenceChanged { .. } => EventMask::PRESENCE,
            Self::VoiceChanged { .. } => EventMask::VOICE,
            Self::ReadStateChanged { .. } => EventMask::READ_STATE,
            Self::TypingChanged { .. } => EventMask::TYPING,
            Self::ReactionChanged { .. } => EventMask::REACTION,
            Self::ExpressionsChanged { .. } => EventMask::EXPRESSION,
            Self::AccountSettingsChanged => EventMask::SETTINGS,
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

#[derive(Clone, Copy, Debug)]
pub struct MemberView<'a> {
    pub user: Id,
    pub guild: Id,
    pub nick: Option<&'a str>,
    pub roles: &'a [Id],
}
#[derive(Clone, Copy, Debug)]
pub struct RoleView<'a> {
    pub id: Id,
    pub name: &'a str,
    pub color: u32,
    pub position: i32,
}
#[derive(Clone, Copy, Debug)]
pub struct RelationshipView {
    pub user: Id,
    pub kind: u8,
    pub ignored: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct PresenceView<'a> {
    pub status: &'a str,
    pub desktop: Option<&'a str>,
    pub mobile: Option<&'a str>,
    pub web: Option<&'a str>,
}
#[derive(Clone, Copy, Debug)]
pub struct VoiceView<'a> {
    pub channel: Id,
    pub participants: &'a [Id],
}
#[derive(Clone, Copy, Debug)]
pub struct ReadStateView {
    pub last_read: Option<Id>,
    pub mentions: u32,
}
#[derive(Clone, Copy, Debug)]
pub struct ExpressionView<'a> {
    pub id: Id,
    pub name: &'a str,
    pub available: Option<bool>,
    // Metadata, never a grant to use a paid/restricted expression.
}
#[derive(Clone, Copy, Debug)]
pub struct AccountPreferencesView<'a> {
    pub status: &'a str,
    pub premium_type: Option<u8>,
}

/// No fetches, mutable Discord objects, authentication or raw gateway JSON.
/// None means absent, unavailable or not authorized; callers cannot distinguish.
pub trait StoreView {
    /// None means the collection is unavailable or unauthorized. An empty
    /// page means it is accessible but currently has no matching loaded IDs.
    fn collection(
        &self,
        _collection: crate::query::Collection,
        _page: crate::query::PageRequest,
    ) -> Option<crate::query::IdPage> {
        None
    }

    fn current_user(&self) -> Option<UserView<'_>>;
    fn selected_channel(&self) -> Option<Id>;
    fn selected_guild(&self) -> Option<Id>;
    fn channel(&self, id: Id) -> Option<ChannelView<'_>>;
    fn guild(&self, id: Id) -> Option<GuildView<'_>>;
    fn message(&self, channel: Id, id: Id) -> Option<MessageView<'_>>;
    fn user(&self, _id: Id) -> Option<UserView<'_>> {
        None
    }
    fn group_member(&self, _channel: Id, _user: Id) -> Option<UserView<'_>> {
        None
    }
    fn member(&self, _guild: Id, _user: Id) -> Option<MemberView<'_>> {
        None
    }
    fn role(&self, _guild: Id, _role: Id) -> Option<RoleView<'_>> {
        None
    }
    fn permissions(&self, _channel: Id) -> Option<u64> {
        None
    }
    fn relationship(&self, _user: Id) -> Option<RelationshipView> {
        None
    }
    fn presence(&self, _user: Id) -> Option<PresenceView<'_>> {
        None
    }
    fn voice(&self, _channel: Id) -> Option<VoiceView<'_>> {
        None
    }
    fn read_state(&self, _channel: Id) -> Option<ReadStateView> {
        None
    }
    fn emoji(&self, _guild: Id, _id: Id) -> Option<ExpressionView<'_>> {
        None
    }
    fn sticker(&self, _guild: Id, _id: Id) -> Option<ExpressionView<'_>> {
        None
    }
    fn scheduled_event(&self, _guild: Id, _id: Id) -> Option<crate::views::ScheduledEventView<'_>> {
        None
    }
    fn user_details(&self, _id: Id) -> Option<crate::views::UserDetails<'_>> {
        None
    }
    fn guild_details(&self, _id: Id) -> Option<crate::views::GuildDetails<'_>> {
        None
    }
    fn channel_details(&self, _id: Id) -> Option<crate::views::ChannelDetails<'_>> {
        None
    }
    fn message_details(
        &self,
        _channel: Id,
        _message: Id,
    ) -> Option<crate::views::MessageDetails<'_>> {
        None
    }
    fn attachment(
        &self,
        _channel: Id,
        _message: Id,
        _attachment: Id,
    ) -> Option<crate::views::AttachmentView<'_>> {
        None
    }
    fn attachments(
        &self,
        _channel: Id,
        _message: Id,
        _page: crate::views::IndexPage,
    ) -> Option<Vec<crate::views::AttachmentView<'_>>> {
        None
    }
    fn reactions(
        &self,
        _channel: Id,
        _message: Id,
        _page: crate::views::IndexPage,
    ) -> Option<Vec<crate::views::ReactionView<'_>>> {
        None
    }
    fn voice_participant(
        &self,
        _channel: Id,
        _user: Id,
    ) -> Option<crate::views::VoiceParticipantView> {
        None
    }
    fn typing(
        &self,
        _channel: Id,
        _page: crate::views::IndexPage,
    ) -> Option<Vec<crate::views::TypingView<'_>>> {
        None
    }
    fn activities(
        &self,
        _user: Id,
        _page: crate::views::IndexPage,
    ) -> Option<Vec<crate::views::ActivityView<'_>>> {
        None
    }
    fn profile(&self, _user: Id, _guild: Option<Id>) -> Option<crate::views::ProfileView<'_>> {
        None
    }
    fn profile_badges(
        &self,
        _user: Id,
        _guild: Option<Id>,
        _page: crate::views::IndexPage,
    ) -> Option<Vec<crate::views::ProfileBadgeView<'_>>> {
        None
    }
    fn notification_preferences(
        &self,
        _channel: Id,
    ) -> Option<crate::views::NotificationPreferencesView> {
        None
    }
    fn thread(&self, _channel: Id) -> Option<crate::views::ThreadView<'_>> {
        None
    }
    fn embeds(
        &self,
        _channel: Id,
        _message: Id,
        _page: crate::views::IndexPage,
    ) -> Option<Vec<crate::views::EmbedView<'_>>> {
        None
    }
    fn own_voice(&self) -> Option<crate::views::OwnVoiceView> {
        None
    }
    fn account_locale(&self) -> Option<&str> {
        None
    }
    fn theme(&self) -> Option<crate::views::ThemeView> {
        None
    }
    fn client_preferences(&self) -> Option<crate::views::ClientPreferencesView> {
        None
    }
    fn draft_selection(&self) -> Option<crate::views::DraftSelectionView> {
        None
    }
    fn draft(&self) -> Option<crate::views::DraftView<'_>> {
        None
    }
    fn profile_connections(
        &self,
        _user: Id,
        _page: crate::views::IndexPage,
    ) -> Option<Vec<crate::views::PublicConnectionView<'_>>> {
        None
    }
    fn channel_unread(&self, _channel: Id) -> Option<bool> {
        None
    }
    fn account_preferences(&self) -> Option<AccountPreferencesView<'_>> {
        None
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallbackPhase {
    Started,
    Event,
    Command,
    Settings,
    TaskResult,
    Timer,
}

/// A single bounded service context for all mutable SDK callbacks.
pub type ServiceContext<'a> = EventContext<'a>;

pub struct EventContext<'a> {
    pub plugin: &'a crate::PluginSettings,
    pub me: Option<Id>,
    pub activation: u64,
    pub phase: CallbackPhase,
    pub connection: ConnectionState,
    pub account_generation: u64,
    pub sequence: u64,
    /// None during lifecycle account transitions, before a host view is supplied.
    pub store: Option<&'a dyn StoreView>,
    pub(crate) data: Option<&'a BTreeMap<String, serde_json::Value>>,
    pub(crate) storage_allowed: bool,
    pub(crate) writes: &'a RefCell<StorageWrites>,
    pub(crate) clear_storage: &'a Cell<bool>,
    pub(crate) tasks: &'a RefCell<Vec<TaskRequest>>,
    pub(crate) timers: &'a RefCell<Vec<TimerRequest>>,
    pub(crate) annotations: &'a RefCell<Vec<crate::presentation::Request>>,
    pub(crate) notice_requests: &'a RefCell<Vec<crate::notices::Request>>,
    pub(crate) notice_allowed: bool,
}
impl EventContext<'_> {
    pub fn show_notice(&self, spec: crate::notices::NoticeSpec) -> Result<(), &'static str> {
        if !self.notice_allowed {
            return Err("Local notifications not granted");
        }
        if !spec.valid() {
            return Err("Invalid notice");
        }
        let mut q = self.notice_requests.borrow_mut();
        if q.len() >= 2 {
            return Err("Too many notice requests");
        }
        q.push(crate::notices::Request::Show(spec, None));
        Ok(())
    }
    pub fn show_notice_with_action(
        &self,
        spec: crate::notices::NoticeSpec,
        action: crate::notices::NoticeAction,
    ) -> Result<(), &'static str> {
        if !self.notice_allowed {
            return Err("Local notifications not granted");
        }
        if !spec.valid() || !action.valid() {
            return Err("Invalid notice action");
        }
        if !self.store.is_some_and(|store| action.target.visible(store)) {
            return Err("Notice action target unavailable");
        }
        let mut q = self.notice_requests.borrow_mut();
        if q.len() >= 2 {
            return Err("Too many notice requests");
        }
        q.push(crate::notices::Request::Show(spec, Some(action)));
        Ok(())
    }
    pub fn dismiss_notice(&self, key: &str) -> Result<(), &'static str> {
        if !self.notice_allowed || key.len() > 64 {
            return Err("Invalid notice request");
        }
        let mut q = self.notice_requests.borrow_mut();
        if q.len() >= 2 {
            return Err("Too many notice requests");
        }
        q.push(crate::notices::Request::Dismiss(key.to_owned()));
        Ok(())
    }

    /// Only this plugin's current-account namespace is visible.
    pub fn storage_get(&self, key: &str) -> Option<&serde_json::Value> {
        if !self.storage_allowed || self.clear_storage.get() {
            return None;
        }
        self.data?.get(key)
    }
    /// Read through the current transaction, including staged changes.
    pub fn storage_read(&self, key: &str) -> Option<serde_json::Value> {
        if !self.storage_allowed {
            return None;
        }
        if let Some((_, value)) = self.writes.borrow().iter().rev().find(|(k, _)| k == key) {
            return value.clone();
        }
        self.storage_get(key).cloned()
    }

    pub fn storage_keys(&self) -> Vec<String> {
        if !self.storage_allowed {
            return Vec::new();
        }
        let mut keys: std::collections::BTreeSet<String> = if self.clear_storage.get() {
            Default::default()
        } else {
            self.data
                .into_iter()
                .flat_map(|d| d.keys().cloned())
                .collect()
        };
        for (key, value) in self.writes.borrow().iter() {
            if value.is_some() {
                keys.insert(key.clone());
            } else {
                keys.remove(key);
            }
        }
        keys.into_iter().collect()
    }

    pub fn storage_get_many(
        &self,
        keys: &[&str],
    ) -> Result<Vec<Option<serde_json::Value>>, &'static str> {
        if !self.storage_allowed {
            return Err("Account storage not granted");
        }
        if keys.len() > 128 {
            return Err("Too many storage keys");
        }
        Ok(keys.iter().map(|key| self.storage_read(key)).collect())
    }

    pub fn storage_entries(&self) -> StorageValues {
        self.storage_keys()
            .into_iter()
            .filter_map(|key| self.storage_read(&key).map(|value| (key, value)))
            .collect()
    }

    /// Stage clearing only the active account's plugin namespace.
    pub fn storage_clear(&self) -> Result<(), &'static str> {
        if !self.storage_allowed {
            return Err("Account storage not granted");
        }
        self.clear_storage.set(true);
        self.writes.borrow_mut().clear();
        Ok(())
    }

    /// Stage a multi-key transaction without leaving partial writes on validation failure.
    pub fn storage_set_many(
        &self,
        batch: impl IntoIterator<Item = (String, Option<serde_json::Value>)>,
    ) -> Result<(), &'static str> {
        let previous = self.writes.borrow().len();
        for (key, value) in batch {
            if let Err(error) = self.storage_set(&key, value) {
                self.writes.borrow_mut().truncate(previous);
                return Err(error);
            }
        }
        Ok(())
    }

    pub fn storage_update(
        &self,
        key: &str,
        update: impl FnOnce(Option<serde_json::Value>) -> Option<serde_json::Value>,
    ) -> Result<(), &'static str> {
        if !self.storage_allowed {
            return Err("Account storage not granted");
        }
        if !valid_storage_key(key) {
            return Err("Invalid storage key");
        }
        let value = update(self.storage_read(key));
        self.storage_set(key, value)
    }

    /// Queue a validated write; it is committed only if the event hook returns
    /// without panicking. Manager rechecks capability and quota at application.
    pub fn storage_set(
        &self,
        key: &str,
        value: Option<serde_json::Value>,
    ) -> Result<(), &'static str> {
        if !self.storage_allowed {
            return Err("Account storage not granted");
        }
        if !valid_storage_key(key) {
            return Err("Invalid storage key");
        }
        if value
            .as_ref()
            .is_some_and(|v| serde_json::to_vec(v).map_or(true, |bytes| bytes.len() > 64 * 1024))
        {
            return Err("Storage value exceeds quota");
        }
        let mut writes = self.writes.borrow_mut();
        if writes.len() >= 4 {
            return Err("Too many storage writes in one hook");
        }
        writes.push((key.to_owned(), value));
        Ok(())
    }
    /// Stage a local-only annotation for a currently visible, loaded message.
    /// No server writes or authoritative content replacement.
    pub fn annotate_message(
        &self,
        channel: Id,
        message: Id,
        annotation: Option<crate::presentation::Annotation>,
    ) -> Result<(), &'static str> {
        let store = self.store.ok_or("Message context unavailable")?;
        if self.me.is_none()
            || store.current_user().map(|u| u.id) != self.me
            || store.message(channel, message).is_none()
        {
            return Err("Message unavailable");
        }
        if annotation.as_ref().is_some_and(|a| !a.valid()) {
            return Err("Invalid message annotation");
        }
        let mut requests = self.annotations.borrow_mut();
        if requests.len() >= 4 {
            return Err("Too many annotation requests");
        }
        requests.push((channel, message, annotation));
        Ok(())
    }

    /// Queue a one-shot or repeating timer, scoped to the current activation.
    /// An identical tag replaces the previous timer. No catch-up bursts.
    pub fn schedule_timer(
        &self,
        tag: &'static str,
        delay: Duration,
        repeat: bool,
    ) -> Result<(), &'static str> {
        let mut timers = self.timers.borrow_mut();
        if timers.len() >= 4 {
            return Err("Too many timer requests");
        }
        timers.push(TimerRequest::schedule(tag, delay, repeat)?);
        Ok(())
    }
    pub fn cancel_timer(&self, tag: &'static str) -> Result<(), &'static str> {
        let mut timers = self.timers.borrow_mut();
        if timers.len() >= 4 {
            return Err("Too many timer requests");
        }
        timers.push(TimerRequest::Cancel { tag });
        Ok(())
    }
    /// Schedule trusted pure work on the shared managed worker. Submission
    /// is bounded; final admission failures arrive via on_task_result.
    pub fn spawn(&self, request: TaskRequest) -> Result<(), TaskError> {
        let mut tasks = self.tasks.borrow_mut();
        if tasks.len() >= 2 {
            return Err(TaskError::Busy);
        }
        tasks.push(request);
        Ok(())
    }
}
