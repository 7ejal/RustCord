//! Bounded native UI-thread timers. No per-plugin threads, no catch-up bursts.
use crate::tasks::Scope;
use std::time::{Duration, Instant};

const MAX_TIMERS: usize = 64;
const MAX_PER_PLUGIN: usize = 4;
const MAX_FIRE_PER_POLL: usize = 8;
const MIN_DELAY: Duration = Duration::from_millis(50);
const MAX_DELAY: Duration = Duration::from_secs(86400);

#[derive(Clone, Copy)]
pub(crate) enum TimerRequest {
    Schedule {
        tag: &'static str,
        delay: Duration,
        repeat: bool,
    },
    Cancel {
        tag: &'static str,
    },
}

impl TimerRequest {
    pub(crate) fn schedule(
        tag: &'static str,
        delay: Duration,
        repeat: bool,
    ) -> Result<Self, &'static str> {
        if tag.is_empty()
            || tag.len() > 64
            || !tag
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        {
            return Err("Invalid timer tag");
        }
        if !(MIN_DELAY..=MAX_DELAY).contains(&delay) {
            return Err("Timer delay must be 50ms to 24h");
        }
        Ok(Self::Schedule { tag, delay, repeat })
    }
}

struct Timer {
    scope: Scope,
    tag: &'static str,
    due: Instant,
    interval: Option<Duration>,
}

#[derive(Default)]
pub(crate) struct TimerPool {
    timers: Vec<Timer>,
}

impl TimerPool {
    pub fn apply(
        &mut self,
        scope: Scope,
        request: TimerRequest,
        now: Instant,
    ) -> Result<(), &'static str> {
        match request {
            TimerRequest::Cancel { tag } => {
                self.timers.retain(|t| t.scope != scope || t.tag != tag);
            }
            TimerRequest::Schedule { tag, delay, repeat } => {
                let timer = Timer {
                    scope,
                    tag,
                    due: now + delay,
                    interval: repeat.then_some(delay),
                };
                if let Some(existing) = self
                    .timers
                    .iter_mut()
                    .find(|t| t.scope == scope && t.tag == tag)
                {
                    *existing = timer;
                } else {
                    if self.timers.len() >= MAX_TIMERS
                        || self.pending_for(scope.plugin) >= MAX_PER_PLUGIN
                    {
                        return Err("Timer quota exceeded");
                    }
                    self.timers.push(timer);
                }
            }
        }
        Ok(())
    }

    pub fn cancel_invalid(&mut self, valid: impl FnMut(Scope) -> bool) {
        let mut valid = valid;
        self.timers.retain(|t| valid(t.scope));
    }

    pub fn pending_for(&self, plugin: usize) -> usize {
        self.timers
            .iter()
            .filter(|t| t.scope.plugin == plugin)
            .count()
    }

    pub fn next_delay(&self, now: Instant) -> Option<Duration> {
        self.timers
            .iter()
            .map(|t| t.due.saturating_duration_since(now))
            .min()
    }

    pub fn due(&mut self, now: Instant) -> Vec<(Scope, &'static str)> {
        let mut fired = Vec::new();
        // Sort by deadline so repeating timers cannot starve older one-shots.
        self.timers.sort_by_key(|t| t.due);
        self.timers.retain_mut(|t| {
            if t.due > now || fired.len() >= MAX_FIRE_PER_POLL {
                return true;
            }
            fired.push((t.scope, t.tag));
            if let Some(interval) = t.interval {
                t.due = now + interval;
                true
            } else {
                false
            }
        });
        fired
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCOPE: Scope = Scope {
        plugin: 0,
        account: 1,
        activation: 2,
    };
    #[test]
    fn timer_replacement_and_no_catchup() {
        let now = Instant::now();
        let mut p = TimerPool::default();
        p.apply(
            SCOPE,
            TimerRequest::schedule("tick", Duration::from_millis(100), true).unwrap(),
            now,
        )
        .unwrap();
        p.apply(
            SCOPE,
            TimerRequest::schedule("tick", Duration::from_millis(200), true).unwrap(),
            now,
        )
        .unwrap();
        assert_eq!(p.pending_for(0), 1);
        assert!(p.due(now + Duration::from_millis(100)).is_empty());
        let later = now + Duration::from_secs(10);
        assert_eq!(p.due(later), vec![(SCOPE, "tick")]);
        assert!(p.due(later).is_empty());
        assert_eq!(p.next_delay(later), Some(Duration::from_millis(200)));
        p.apply(SCOPE, TimerRequest::Cancel { tag: "tick" }, later)
            .unwrap();
        assert_eq!(p.next_delay(later), None);
    }
    #[test]
    fn timer_limits_and_one_shots() {
        let now = Instant::now();
        let mut p = TimerPool::default();
        assert!(TimerRequest::schedule("bad/tag", MIN_DELAY, false).is_err());
        assert!(TimerRequest::schedule("ok", Duration::ZERO, false).is_err());
        for tag in ["a", "b", "c", "d"] {
            p.apply(
                SCOPE,
                TimerRequest::schedule(tag, MIN_DELAY, false).unwrap(),
                now,
            )
            .unwrap();
        }
        assert!(p
            .apply(
                SCOPE,
                TimerRequest::schedule("e", MIN_DELAY, false).unwrap(),
                now
            )
            .is_err());
        assert_eq!(p.due(now + MIN_DELAY).len(), 4);
        assert_eq!(p.pending_for(0), 0);
    }
    #[test]
    fn scope_invalidations_drop_old_timers() {
        let mut p = TimerPool::default();
        let now = Instant::now();
        p.apply(
            SCOPE,
            TimerRequest::schedule("tick", MIN_DELAY, true).unwrap(),
            now,
        )
        .unwrap();
        p.cancel_invalid(|s| s.account == 2);
        assert!(p.due(now + MIN_DELAY).is_empty());
    }
}
