//! A lazy, shared worker for bounded native SDK jobs. Jobs are trusted Rust
//! and must cooperate with cancellation; arbitrary synchronous Rust cannot
//! be forcibly interrupted safely. Only scoped results reach plugin hooks.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    Arc,
};
use std::time::{Duration, Instant};

const MAX_JOBS: usize = 16;
const MAX_PER_PLUGIN: usize = 2;
const MAX_OUTPUT: usize = 16 * 1024;
const MAX_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone)]
pub struct Cancellation(Arc<AtomicBool>);
impl Cancellation {
    pub fn cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
    fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskError {
    Busy,
    TimedOut,
    Cancelled,
    Panicked,
    OutputTooLarge,
    Failed,
}

pub struct TaskRequest {
    pub tag: &'static str,
    timeout: Duration,
    work: Box<dyn FnOnce(Cancellation) -> Result<String, TaskError> + Send + 'static>,
}
impl TaskRequest {
    pub fn new(
        tag: &'static str,
        timeout: Duration,
        work: impl FnOnce(Cancellation) -> Result<String, TaskError> + Send + 'static,
    ) -> Self {
        Self {
            tag,
            timeout: timeout.clamp(Duration::from_millis(1), MAX_TIMEOUT),
            work: Box::new(work),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub plugin: usize,
    pub account: u64,
    pub activation: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TaskResult {
    pub tag: &'static str,
    pub result: Result<String, TaskError>,
}

struct Work {
    request: TaskRequest,
    cancel: Cancellation,
    deadline: Instant,
    result: SyncSender<Result<String, TaskError>>,
}

struct Pending {
    scope: Scope,
    tag: &'static str,
    cancel: Cancellation,
    deadline: Instant,
    result: Receiver<Result<String, TaskError>>,
}

#[derive(Default)]
pub(crate) struct TaskPool {
    queue: Option<SyncSender<Work>>,
    pending: Vec<Pending>,
}

impl TaskPool {
    fn start_worker(&mut self) -> Result<(), TaskError> {
        let (tx, rx) = mpsc::sync_channel::<Work>(MAX_JOBS);
        std::thread::Builder::new()
            .name("rencord-tasks".into())
            .spawn(move || {
                // Retire an unused worker. Submission handles the disconnected
                // sender race by constructing a new worker on demand.
                while let Ok(work) = rx.recv_timeout(Duration::from_secs(2)) {
                    let result = if work.cancel.cancelled() {
                        Err(TaskError::Cancelled)
                    } else if Instant::now() >= work.deadline {
                        Err(TaskError::TimedOut)
                    } else {
                        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            (work.request.work)(work.cancel.clone())
                        })) {
                            Ok(Ok(value)) if value.len() > MAX_OUTPUT => {
                                Err(TaskError::OutputTooLarge)
                            }
                            Ok(result) => result,
                            Err(_) => Err(TaskError::Panicked),
                        }
                    };
                    // Each job owns one bounded result mailbox. The worker
                    // never waits for the UI to consume a result.
                    let _ = work.result.try_send(result);
                }
            })
            .map_err(|_| TaskError::Failed)?;
        self.queue = Some(tx);
        Ok(())
    }

    pub fn submit(&mut self, scope: Scope, request: TaskRequest) -> Result<(), TaskError> {
        if self.pending.len() >= MAX_JOBS
            || self
                .pending
                .iter()
                .filter(|p| p.scope.plugin == scope.plugin)
                .count()
                >= MAX_PER_PLUGIN
        {
            return Err(TaskError::Busy);
        }
        let cancel = Cancellation(Arc::new(AtomicBool::new(false)));
        let deadline = Instant::now() + request.timeout;
        let tag = request.tag;
        let (tx, rx) = mpsc::sync_channel(1);
        let work = Work {
            request,
            cancel: cancel.clone(),
            deadline,
            result: tx,
        };
        if self.queue.is_none() {
            self.start_worker()?;
        }
        match self.queue.as_ref().unwrap().try_send(work) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => return Err(TaskError::Busy),
            Err(TrySendError::Disconnected(work)) => {
                self.start_worker()?;
                self.queue
                    .as_ref()
                    .unwrap()
                    .try_send(work)
                    .map_err(|_| TaskError::Busy)?;
            }
        }
        self.pending.push(Pending {
            scope,
            tag,
            cancel,
            deadline,
            result: rx,
        });
        Ok(())
    }

    pub fn cancel_invalid(&mut self, mut valid: impl FnMut(Scope) -> bool) {
        self.pending.retain(|p| {
            if valid(p.scope) {
                true
            } else {
                p.cancel.cancel();
                false
            }
        });
    }

    pub fn poll(&mut self, now: Instant) -> Vec<(Scope, TaskResult)> {
        let mut results = Vec::new();
        self.pending.retain(|p| {
            let result = if now >= p.deadline {
                p.cancel.cancel();
                Err(TaskError::TimedOut)
            } else {
                match p.result.try_recv() {
                    Ok(result) => result,
                    Err(TryRecvError::Disconnected) => Err(TaskError::Failed),
                    Err(TryRecvError::Empty) => return true,
                }
            };
            results.push((p.scope, TaskResult { tag: p.tag, result }));
            false
        });
        results
    }

    pub fn pending_for(&self, plugin: usize) -> usize {
        self.pending
            .iter()
            .filter(|p| p.scope.plugin == plugin)
            .count()
    }
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }
}
impl Drop for TaskPool {
    fn drop(&mut self) {
        self.cancel_invalid(|_| false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope(plugin: usize) -> Scope {
        Scope {
            plugin,
            account: 1,
            activation: 1,
        }
    }
    fn await_result(pool: &mut TaskPool) -> TaskResult {
        let until = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some((_, result)) = pool.poll(Instant::now()).pop() {
                return result;
            }
            assert!(Instant::now() < until, "worker did not finish");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    #[test]
    fn bounded_worker_returns_result_and_isolates_panics() {
        let mut pool = TaskPool::default();
        assert!(!pool.has_pending());
        pool.submit(
            scope(0),
            TaskRequest::new("ok", Duration::from_secs(2), |_| Ok("result".into())),
        )
        .unwrap();
        assert_eq!(await_result(&mut pool).result, Ok("result".into()));
        pool.submit(
            scope(0),
            TaskRequest::new("panic", Duration::from_secs(2), |_| panic!("test")),
        )
        .unwrap();
        assert_eq!(await_result(&mut pool).result, Err(TaskError::Panicked));
        pool.submit(
            scope(0),
            TaskRequest::new("large", Duration::from_secs(2), |_| {
                Ok("x".repeat(MAX_OUTPUT + 1))
            }),
        )
        .unwrap();
        assert_eq!(
            await_result(&mut pool).result,
            Err(TaskError::OutputTooLarge)
        );
    }
    #[test]
    fn quotas_and_cancelled_scope_do_not_deliver_results() {
        let mut pool = TaskPool::default();
        for _ in 0..MAX_PER_PLUGIN {
            pool.submit(
                scope(0),
                TaskRequest::new("job", Duration::from_secs(1), |cancel| {
                    while !cancel.cancelled() {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    Err(TaskError::Cancelled)
                }),
            )
            .unwrap();
        }
        assert_eq!(
            pool.submit(
                scope(0),
                TaskRequest::new("excess", Duration::from_secs(1), |_| Ok("bad".into()))
            ),
            Err(TaskError::Busy)
        );
        assert_eq!(pool.pending_for(0), 2);
        pool.cancel_invalid(|_| false);
        assert!(!pool.has_pending());
        assert!(pool.poll(Instant::now()).is_empty());
    }
    #[test]
    fn deadline_invalidates_even_nonreturned_work() {
        let mut pool = TaskPool::default();
        pool.submit(
            scope(0),
            TaskRequest::new("late", Duration::from_millis(50), |cancel| {
                while !cancel.cancelled() {
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(TaskError::Cancelled)
            }),
        )
        .unwrap();
        let results = pool.poll(Instant::now() + Duration::from_secs(1));
        assert_eq!(results[0].1.result, Err(TaskError::TimedOut));
        assert!(!pool.has_pending());
    }
}
