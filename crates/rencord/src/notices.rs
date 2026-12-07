//! Bounded, account-scoped local notices. No Discord messages or OS notifications.
use crate::services::Tone;
use crate::tasks::Scope;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoticeSpec {
    pub key: String,
    pub text: String,
    pub tone: Tone,
    pub lifetime: Duration,
}
impl NoticeSpec {
    pub(crate) fn valid(&self) -> bool {
        !self.key.is_empty()
            && self.key.len() <= 64
            && self
                .key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
            && !self.text.trim().is_empty()
            && self.text.len() <= 512
            && !self.text.chars().any(char::is_control)
            && (Duration::from_secs(1)..=Duration::from_secs(120)).contains(&self.lifetime)
    }
}

pub(crate) enum Request {
    Show(NoticeSpec),
    Dismiss(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoticeToken {
    pub(crate) scope: Scope,
    pub(crate) serial: u64,
}
#[derive(Clone, Debug)]
pub struct RenderedNotice {
    pub token: NoticeToken,
    pub plugin: &'static str,
    pub text: String,
    pub tone: Tone,
}
struct Notice {
    token: NoticeToken,
    spec: NoticeSpec,
    expires: Instant,
}
#[derive(Default)]
pub(crate) struct Notices {
    items: Vec<Notice>,
    // A per-scope cooldown survives dismissal so a plugin cannot repeatedly
    // open a notice by immediately dismissing its predecessor.
    cooldown: Vec<(Scope, Instant)>,
    serial: u64,
}
impl Notices {
    pub fn apply(
        &mut self,
        scope: Scope,
        request: Request,
        now: Instant,
    ) -> Result<(), &'static str> {
        self.expire(now);
        match request {
            Request::Dismiss(key) => {
                self.items
                    .retain(|n| n.token.scope != scope || n.spec.key != key);
                Ok(())
            }
            Request::Show(spec) => {
                if !spec.valid() {
                    return Err("Invalid notice");
                }
                if let Some(n) = self
                    .items
                    .iter()
                    .find(|n| n.token.scope == scope && n.spec.key == spec.key)
                {
                    // Identical notice does not extend its lifetime.
                    if n.spec == spec {
                        return Ok(());
                    }
                    return Err("Notice key already active");
                }
                if self.cooldown.iter().any(|(s, _)| *s == scope) {
                    return Err("Notice rate limited");
                }
                if self.items.len() >= 32
                    || self.items.iter().filter(|n| n.token.scope == scope).count() >= 4
                {
                    return Err("Notice quota exceeded");
                }
                self.serial = self.serial.wrapping_add(1);
                let expires = now + spec.lifetime;
                self.items.push(Notice {
                    token: NoticeToken {
                        scope,
                        serial: self.serial,
                    },
                    spec,
                    expires,
                });
                self.cooldown.push((scope, now + Duration::from_secs(2)));
                Ok(())
            }
        }
    }
    pub fn expire(&mut self, now: Instant) {
        self.items.retain(|n| n.expires > now);
        self.cooldown.retain(|(_, expires)| *expires > now);
    }
    pub fn retain(&mut self, valid: impl Fn(Scope) -> bool) {
        self.items.retain(|n| valid(n.token.scope));
        self.cooldown.retain(|(s, _)| valid(*s));
    }
    pub fn dismiss(&mut self, token: NoticeToken) {
        self.items.retain(|n| n.token != token);
    }
    pub fn visible(&self, now: Instant) -> impl Iterator<Item = (NoticeToken, &NoticeSpec)> {
        self.items
            .iter()
            .filter(move |n| n.expires > now)
            .map(|n| (n.token, &n.spec))
    }
    pub fn next_delay(&self, now: Instant) -> Option<Duration> {
        self.items
            .iter()
            .map(|n| n.expires.saturating_duration_since(now))
            .min()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expiry_dedup_rate_limit_and_scope() {
        let now = Instant::now();
        let scope = Scope {
            plugin: 0,
            account: 1,
            activation: 1,
        };
        let mut q = Notices::default();
        let spec = NoticeSpec {
            key: "example".into(),
            text: "Notice".into(),
            tone: Tone::Normal,
            lifetime: Duration::from_secs(5),
        };
        q.apply(scope, Request::Show(spec.clone()), now).unwrap();
        q.apply(scope, Request::Show(spec.clone()), now).unwrap();
        assert_eq!(q.visible(now).count(), 1);
        let t = q.visible(now).next().unwrap().0;
        q.dismiss(t);
        assert!(q.apply(scope, Request::Show(spec.clone()), now).is_err());
        q.apply(scope, Request::Show(spec), now + Duration::from_secs(2))
            .unwrap();
        q.dismiss(t);
        assert_eq!(q.visible(now).count(), 1);
        q.retain(|s| s.account == 2);
        assert_eq!(q.visible(now).count(), 0);
    }
}
