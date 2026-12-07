//! Narrow native draft contexts. Only content and safe presentation options
//! are mutable; channel, nonce, reply identity, upload bytes and auth remain host owned.
use discord::model::{Id, OutgoingMessage};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditContext {
    pub channel: Id,
    pub message: Id,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SendDraft {
    pub content: String,
    pub upload_names: Vec<String>,
    pub silent: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendContext {
    pub channel: Id,
    pub reply: Option<Id>,
}
impl SendDraft {
    pub(crate) fn from_message(msg: &OutgoingMessage) -> Self {
        Self {
            content: msg.content.clone(),
            upload_names: msg.uploads.iter().map(|u| u.filename.clone()).collect(),
            silent: msg.flags & (1 << 12) != 0,
        }
    }
    pub(crate) fn valid(&self, uploads: usize) -> bool {
        self.content.len() <= 64 * 1024
            && self.upload_names.len() == uploads
            && self.upload_names.iter().all(|n| {
                !n.is_empty()
                    && n.len() <= 255
                    && !n.chars().any(|c| c.is_control() || c == '/' || c == '\\')
                    && n != "."
                    && n != ".."
            })
    }
    pub(crate) fn apply(self, msg: &mut OutgoingMessage) {
        msg.content = self.content;
        for (u, name) in msg.uploads.iter_mut().zip(self.upload_names) {
            u.filename = name;
        }
        if self.silent {
            msg.flags |= 1 << 12;
        } else {
            msg.flags &= !(1 << 12);
        }
    }
}
