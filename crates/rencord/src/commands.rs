//! Host-authorized contextual commands. The host owns targets and rendering.
use crate::events::StoreView;
use crate::services::Capability;
use discord::model::Id;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuTarget {
    Channel(Id),
    Guild(Id),
    Message { channel: Id, message: Id },
}
impl MenuTarget {
    pub(crate) fn visible(self, store: &dyn StoreView) -> bool {
        match self {
            Self::Channel(id) => store.channel(id).is_some(),
            Self::Guild(id) => store.guild(id).is_some(),
            Self::Message { channel, message } => store.message(channel, message).is_some(),
        }
    }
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
}
impl CommandToken {
    pub fn capability(self) -> Capability {
        self.command.capability
    }
    pub fn label(self) -> &'static str {
        self.command.label
    }
}
