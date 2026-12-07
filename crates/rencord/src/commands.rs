//! Host-authorized contextual commands. The host owns targets and rendering.
use crate::events::StoreView;
use crate::services::Capability;
use discord::model::Id;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuTarget {
    Global,
    Composer(Id),
    User(Id),
    Member {
        guild: Id,
        user: Id,
    },
    Role {
        guild: Id,
        role: Id,
    },
    Attachment {
        channel: Id,
        message: Id,
        attachment: Id,
    },
    VoiceParticipant {
        channel: Id,
        user: Id,
    },
    Profile {
        user: Id,
        guild: Option<Id>,
    },
    Channel(Id),
    Guild(Id),
    Message {
        channel: Id,
        message: Id,
    },
}
impl MenuTarget {
    pub(crate) fn visible(self, store: &dyn StoreView) -> bool {
        match self {
            Self::Global => store.current_user().is_some(),
            Self::Composer(id) => {
                store.selected_channel() == Some(id) && store.channel(id).is_some()
            }
            Self::User(id) => store.user(id).is_some(),
            Self::Member { guild, user } => store.member(guild, user).is_some(),
            Self::Role { guild, role } => store.role(guild, role).is_some(),
            Self::Attachment {
                channel,
                message,
                attachment,
            } => store.attachment(channel, message, attachment).is_some(),
            Self::VoiceParticipant { channel, user } => {
                store.voice_participant(channel, user).is_some()
            }
            Self::Profile { user, guild } => store.profile(user, guild).is_some(),
            Self::Channel(id) => store.channel(id).is_some(),
            Self::Guild(id) => store.guild(id).is_some(),
            Self::Message { channel, message } => store.message(channel, message).is_some(),
        }
    }
}

/// Host-defined groups; plugin actions never insert into protected host groups.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum MenuGroup {
    Copy,
    Display,
    #[default]
    General,
    Tools,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuCommand {
    pub id: &'static str,
    pub label: &'static str,
    pub capability: Capability,
}
impl MenuCommand {
    pub(crate) fn valid(self) -> bool {
        !self.id.is_empty()
            && self.id.len() <= 64
            && self
                .id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
            && !self.label.is_empty()
            && self.label.len() <= 128
            && !self.label.chars().any(char::is_control)
    }
}

/// Opaque action token tied to one account, activation, command, and target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandToken {
    pub(crate) index: usize,
    pub(crate) account: u64,
    pub(crate) generation: u64,
    pub(crate) target: MenuTarget,
    pub(crate) command: MenuCommand,
    pub(crate) group: MenuGroup,
}
impl CommandToken {
    pub fn group(self) -> MenuGroup {
        self.group
    }
    pub fn capability(self) -> Capability {
        self.command.capability
    }
    pub fn label(self) -> &'static str {
        self.command.label
    }
}
