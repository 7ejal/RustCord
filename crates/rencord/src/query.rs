//! Bounded deterministic queries over existing host-authorized data.
//! Cursors are exclusive snowflake IDs, not durable snapshots. Each query
//! rechecks current access. No network fetching or entire-store cloning.
use discord::model::Id;
use std::collections::BTreeSet;

pub const MAX_PAGE_SIZE: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageRequest {
    pub after: Option<Id>,
    pub limit: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IdPage {
    pub ids: Vec<Id>,
    pub next: Option<Id>,
}

impl PageRequest {
    /// Keep at most limit + 1 distinct IDs in memory. Callers supply only
    /// authorized IDs from the current native store.
    pub fn collect(self, ids: impl IntoIterator<Item = Id>) -> IdPage {
        let limit = self.limit.min(MAX_PAGE_SIZE);
        if limit == 0 {
            return IdPage::default();
        }
        let mut selected = BTreeSet::new();
        for id in ids {
            if self.after.is_some_and(|after| id.0 <= after.0) {
                continue;
            }
            selected.insert(id.0);
            if selected.len() > limit + 1 {
                selected.pop_last();
            }
        }
        let more = selected.len() > limit;
        let ids: Vec<Id> = selected.into_iter().take(limit).map(Id).collect();
        let next = if more { ids.last().copied() } else { None };
        IdPage { ids, next }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collection {
    Guilds,
    ScheduledEvents { guild: Id },
    Channels { guild: Option<Id> },
    Messages { channel: Id },
    Members { guild: Id },
    Roles { guild: Id },
    Relationships,
    Emojis { guild: Id },
    Stickers { guild: Id },
    VoiceParticipants { channel: Id },
    Attachments { channel: Id, message: Id },
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_exclusive_pages_and_bounds() {
        let ids = [Id(9), Id(2), Id(1), Id(9), Id(3)];
        let first = PageRequest {
            after: None,
            limit: 2,
        }
        .collect(ids);
        assert_eq!(
            first,
            IdPage {
                ids: vec![Id(1), Id(2)],
                next: Some(Id(2))
            }
        );
        let last = PageRequest {
            after: first.next,
            limit: 2,
        }
        .collect(ids);
        assert_eq!(
            last,
            IdPage {
                ids: vec![Id(3), Id(9)],
                next: None
            }
        );
        assert_eq!(
            PageRequest {
                after: None,
                limit: 0
            }
            .collect(ids),
            IdPage::default()
        );
        let big = PageRequest {
            after: None,
            limit: usize::MAX,
        }
        .collect((1..=300).rev().map(Id));
        assert_eq!(big.ids.len(), MAX_PAGE_SIZE);
        assert_eq!(big.next, Some(Id(100)));
    }
}
