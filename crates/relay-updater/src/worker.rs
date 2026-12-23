use super::{Check, DownloadProgress, Engine, PreparedInstaller, Release, Result};
use std::{
    future::Future,
    sync::{mpsc, Arc, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// What to offer when a PC follows both feeds. Early versions are an extra:
/// a feed that is empty, out of date or unreachable never stops the ordinary
/// one. A feed that is behind the running version has nothing new.
pub(super) fn newest(everybody: Result<Check>, early: Option<Result<Check>>) -> Result<Check> {
    let everybody = match everybody {
        Err(error) if error == super::OLDER_RELEASE => Ok(Check::Current),
        other => other,
    };
    let age = |release: &Release| (semver::Version::parse(&release.version).ok(), release.sequence.clone());
    match (everybody, early) {
        (Ok(Check::Available(everybody)), Some(Ok(Check::Available(early)))) => {
            Ok(Check::Available(if age(&early) > age(&everybody) { early } else { everybody }))
        }
        (Ok(Check::Current) | Err(_), Some(Ok(Check::Available(early)))) => Ok(Check::Available(early)),
        (everybody, _) => everybody,
    }
}

#[derive(Debug)]
pub enum Outcome {
    Checked(Check),
    Downloaded(Box<PreparedInstaller>),
    Cancelled,
}

pub enum Poll {
    Idle,
    Running,
    /// The result has arrived; one short repaint can collect the exiting thread.
    Completing,
    Finished(Result<Outcome>),
}

struct Job {
    handle: JoinHandle<()>,
    receiver: mpsc::Receiver<Result<Outcome>>,
    received: Option<Result<Outcome>>,
    cancel: Option<tokio::sync::oneshot::Sender<()>>,
}

/// A single cancellable operation. No runtime, timer, socket or thread exists
/// while idle. Download progress uses one replaceable snapshot, with bounded
/// repaint notifications rather than an unbounded queue of network chunks.
pub struct Worker {
    engine: Arc<Engine>,
    /// Versions that are still being tried, for those who asked for them.
    early: Option<Arc<Engine>>,
    follow_early: bool,
    job: Option<Job>,
    progress: Arc<Mutex<Option<(DownloadProgress, Instant)>>>,
}

impl Worker {
    pub fn new(engine: Engine, early: Option<Engine>) -> Self {
        Self {
            engine: Arc::new(engine),
            early: early.map(Arc::new),
            follow_early: false,
            job: None,
            progress: Arc::new(Mutex::new(None)),
        }
    }
    /// Startup housekeeping on its own short-lived thread, so hashing an old
    /// installer before deleting it never stalls the window. Failures are
    /// harmless: the next check prunes again.
    pub fn tidy_in_background(&self) {
        let engines = [Some(self.engine.clone()), self.early.clone()];
        let _ = thread::Builder::new()
            .name("relay-update-tidy".into())
            .spawn(move || {
                for engine in engines.into_iter().flatten() {
                    let _ = engine.tidy();
                }
            });
    }
    /// From the next check on.
    pub fn follow_early(&mut self, on: bool) {
        self.follow_early = on;
    }
    pub fn running(&self) -> bool {
        self.job.is_some()
    }

    pub fn check(&mut self, notify: impl FnOnce() + Send + 'static) -> Result<()> {
        let engine = self.engine.clone();
        let early = self.early.clone().filter(|_| self.follow_early);
        self.start(
            move || async move {
                let early = match early {
                    Some(early) => Some(early.check().await),
                    None => None,
                };
                newest(engine.check().await, early).map(Outcome::Checked)
            },
            notify,
        )
    }

    pub fn download(
        &mut self,
        approved: Release,
        notify: impl Fn() + Send + Sync + 'static,
    ) -> Result<()> {
        let engine = match &self.early {
            Some(early) if early.publisher.channel() == approved.channel => early.clone(),
            _ => self.engine.clone(),
        };
        let snapshot = self.progress.clone();
        let notify = Arc::new(notify);
        let progress_notify = notify.clone();
        self.start(
            move || async move {
                let mut last_notice: Option<(super::DownloadPhase, Instant)> = None;
                engine
                    .download_with_progress(&approved, move |progress| {
                        let now = Instant::now();
                        if let Ok(mut slot) = snapshot.lock() {
                            *slot = Some((progress, now));
                        }
                        if last_notice.is_none_or(|(phase, at)| phase != progress.phase
                            || now.duration_since(at) >= Duration::from_millis(150)) {
                            last_notice = Some((progress.phase, now));
                            progress_notify();
                        }
                    })
                    .await
                    .map(|ready| Outcome::Downloaded(Box::new(ready)))
            },
            move || notify(),
        )
    }

    pub fn download_progress(&self) -> Option<(DownloadProgress, Duration)> {
        self.progress.lock().ok()?.map(|(progress, at)| (progress, at.elapsed()))
    }

    pub fn cancel(&mut self) {
        if let Some(cancel) = self.job.as_mut().and_then(|job| job.cancel.take()) {
            let _ = cancel.send(());
        }
    }

    pub fn poll(&mut self) -> Poll {
        let Some(job) = self.job.as_mut() else {
            return Poll::Idle;
        };
        if job.received.is_none() {
            match job.receiver.try_recv() {
                Ok(result) => job.received = Some(result),
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    job.received = Some(Err(
                        "The update worker stopped unexpectedly. Check again.".into(),
                    ));
                }
            }
        }
        if !job.handle.is_finished() {
            return if job.received.is_some() {
                Poll::Completing
            } else {
                Poll::Running
            };
        }
        let job = self.job.take().expect("Observed update job disappeared");
        let result = job.received.unwrap_or_else(|| {
            job.receiver
                .try_recv()
                .unwrap_or_else(|_| Err("The update worker returned no result.".into()))
        });
        if job.handle.join().is_err() {
            return Poll::Finished(Err(
                "The update worker stopped unexpectedly. Check again.".into()
            ));
        }
        Poll::Finished(result)
    }

    pub(super) fn start<F, Fut>(
        &mut self,
        operation: F,
        notify: impl FnOnce() + Send + 'static,
    ) -> Result<()>
    where
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = Result<Outcome>> + 'static,
    {
        if self.job.is_some() {
            return Err("An update operation is already running.".into());
        }
        if let Ok(mut progress) = self.progress.lock() {
            *progress = None;
        }
        let (sender, receiver) = mpsc::channel();
        let (cancel, cancelled) = tokio::sync::oneshot::channel();
        let handle = thread::Builder::new()
            .name("relay-update".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    match tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                    {
                        Ok(runtime) => {
                            let result = runtime.block_on(async {
                                tokio::select! {
                                    biased;
                                    _ = cancelled => Ok(Outcome::Cancelled),
                                    result = operation() => result,
                                }
                            });
                            // Shutdown HTTP/DNS/runtime resources before waking the UI.
                            drop(runtime);
                            result
                        }
                        Err(error) => Err(format!("Cannot start the update worker: {error}")),
                    }
                }))
                .unwrap_or_else(|_| {
                    Err("The update worker stopped unexpectedly. Check again.".into())
                });
                if sender.send(result).is_ok() {
                    notify();
                }
            })
            .map_err(|error| format!("Cannot start the update worker: {error}"))?;
        self.job = Some(Job {
            handle,
            receiver,
            received: None,
            cancel: Some(cancel),
        });
        Ok(())
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(job) = self.job.take() {
            // Close delivery before waking cancellation so an exiting UI receives no new result.
            drop(job.receiver);
            if let Some(cancel) = job.cancel {
                let _ = cancel.send(());
            }
            // Detach only for shutdown; cancellation closes the operation/runtime off the UI thread.
            drop(job.handle);
        }
    }
}
