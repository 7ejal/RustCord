//! Fixed-size per-hook counters. No user content, unbounded traces or
//! attribution of process-wide memory to individual plugins.
use crate::HookStats;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum HookKind {
    Start,
    Stop,
    Started,
    Event,
    Command,
    Settings,
    TaskResult,
    Timer,
    Menu,
    MenuGroup,
    Surface,
    UiPolicy,
    ImageTooltip,
    ComposerLabel,
    BeforeSend,
    BeforeEdit,
    SendDraft,
    EditDraft,
    MessageCreate,
    MessageUpdate,
    MessageDelete,
    Typing,
    Reply,
    Header,
    MessageActions,
    MessageAction,
}
impl HookKind {
    pub const ALL: [Self; 26] = [
        Self::Start,
        Self::Stop,
        Self::Started,
        Self::Event,
        Self::Command,
        Self::Settings,
        Self::TaskResult,
        Self::Timer,
        Self::Menu,
        Self::MenuGroup,
        Self::Surface,
        Self::UiPolicy,
        Self::ImageTooltip,
        Self::ComposerLabel,
        Self::BeforeSend,
        Self::BeforeEdit,
        Self::SendDraft,
        Self::EditDraft,
        Self::MessageCreate,
        Self::MessageUpdate,
        Self::MessageDelete,
        Self::Typing,
        Self::Reply,
        Self::Header,
        Self::MessageActions,
        Self::MessageAction,
    ];
}
impl From<crate::events::CallbackPhase> for HookKind {
    fn from(p: crate::events::CallbackPhase) -> Self {
        use crate::events::CallbackPhase::*;
        match p {
            Started => Self::Started,
            Event => Self::Event,
            Command => Self::Command,
            Settings => Self::Settings,
            TaskResult => Self::TaskResult,
            Timer => Self::Timer,
        }
    }
}
#[derive(Default)]
struct Counters {
    calls: AtomicU64,
    panics: AtomicU64,
    total: AtomicU64,
    maximum: AtomicU64,
}
impl Counters {
    fn record(&self, nanos: u64, panicked: bool) {
        let saturate = |counter: &AtomicU64, value| {
            let _ = counter.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                Some(v.saturating_add(value))
            });
        };
        saturate(&self.calls, 1);
        saturate(&self.total, nanos);
        self.maximum.fetch_max(nanos, Ordering::Relaxed);
        if panicked {
            saturate(&self.panics, 1);
        }
    }
    fn snapshot(&self) -> HookStats {
        HookStats {
            calls: self.calls.load(Ordering::Relaxed),
            panics: self.panics.load(Ordering::Relaxed),
            total_nanos: self.total.load(Ordering::Relaxed),
            max_nanos: self.maximum.load(Ordering::Relaxed),
        }
    }
}
pub(crate) struct Metrics([Counters; 26]);
impl Default for Metrics {
    fn default() -> Self {
        Self(std::array::from_fn(|_| Counters::default()))
    }
}
impl Metrics {
    pub fn record(&self, kind: HookKind, nanos: u64, panicked: bool) {
        self.0[kind as usize].record(nanos, panicked)
    }
    pub fn snapshot(&self) -> Vec<(HookKind, HookStats)> {
        HookKind::ALL
            .into_iter()
            .filter_map(|kind| {
                let stats = self.0[kind as usize].snapshot();
                (stats.calls > 0).then_some((kind, stats))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_counters_are_independent_and_saturate() {
        let m = Metrics::default();
        m.record(HookKind::Surface, u64::MAX, false);
        m.record(HookKind::Surface, 100, true);
        m.record(HookKind::Start, 20, false);
        let stats = m.snapshot();
        assert_eq!(stats.len(), 2);
        assert_eq!(stats[0].0, HookKind::Start);
        assert_eq!(stats[1].1.calls, 2);
        assert_eq!(stats[1].1.panics, 1);
        assert_eq!(stats[1].1.total_nanos, u64::MAX);
        assert_eq!(stats[1].1.max_nanos, u64::MAX);
    }
}
