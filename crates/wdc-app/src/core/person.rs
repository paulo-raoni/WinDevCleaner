//! The app's only way to Windows Hello, and to what `apply` and `restore` read from the
//! machine. It also tells the time an approval is measured by.
//!
//! In unit tests a fake stands in for all of it. Every item of the fake is compiled for tests
//! only.

use std::time::{Duration, Instant};

use wdc_core::presence::{Method, PresenceError, Proof};
use wdc_core::rules::Context;

use super::AppCore;

impl AppCore {
    /// The proof for an approval, a restore or a deletion, on the thread that runs it. The click
    /// is the proof only when the screen said so and Windows Hello is still not set up.
    /// `asking` is told when Windows Hello starts and stops asking. Where it answers no to the
    /// start, Windows Hello is not asked, and the result is that of a question cancelled.
    #[allow(unused_mut, unused_assignments, unused_variables)]
    pub(super) fn prove(&self, hwnd: isize, message: &str, click_said: bool, asking: impl Fn(bool) -> bool) -> Result<Proof, PresenceError> {
        if click_said {
            let mut still_unavailable = true;
            // GUARD-BEGIN(click-proof)
            still_unavailable = !self.hello_available();
            // GUARD-END(click-proof)
            if still_unavailable {
                return Ok(Proof::new(Method::AppApproval));
            }
        }
        if !asking(true) {
            return Err(PresenceError::Canceled);
        }
        let answer = self.hello(hwnd, message);
        asking(false);
        answer
    }
}

#[cfg(not(test))]
impl AppCore {
    pub(super) fn hello_available(&self) -> bool {
        wdc_core::presence::hello_available()
    }

    pub(super) fn hello(&self, hwnd: isize, message: &str) -> Result<Proof, PresenceError> {
        wdc_core::presence::hello(hwnd, message)
    }

    pub(super) fn foreground_window(&self) -> isize {
        wdc_core::presence::foreground_window()
    }

    /// Starts a thread for a question to the person or a change.
    pub(super) fn spawn(&self, name: &str, work: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
        std::thread::Builder::new().name(name.into()).spawn(work).map(drop)
    }

    /// The machine as the rules see it now.
    pub(super) fn with_context<R>(&self, f: impl FnOnce(&Context) -> R) -> R {
        f(&Context::system())
    }

    pub(super) fn clock(&self) -> Instant {
        Instant::now()
    }

    /// How long a request waits for the person.
    pub(super) fn approval_timeout(&self) -> Duration {
        let secs = std::env::var("WDC_APPROVAL_TIMEOUT_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(300u64);
        Duration::from_secs(secs.clamp(1, 3600))
    }
}

#[cfg(test)]
pub(crate) use fake::Fake;

#[cfg(test)]
mod fake {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{mpsc, Arc, Mutex};

    use wdc_core::presence::Method;

    use super::*;

    /// How long a question to the fake Windows Hello stays open when no test answers it.
    const UNANSWERED: Duration = Duration::from_secs(10);

    /// One question the fake Windows Hello was asked. It waits for [`Fake::answer`].
    struct Ask {
        message: String,
        reply: mpsc::Sender<Result<Proof, PresenceError>>,
    }

    pub(crate) struct Fake {
        /// Windows Hello is set up.
        pub available: AtomicBool,
        /// How many times the app asked whether Windows Hello is set up.
        pub checks: AtomicUsize,
        /// While a test holds this, that question gets no answer.
        pub hold_check: Mutex<()>,
        asked: Mutex<Vec<Ask>>,
        /// The machine the rules see. Empty until a test sets its fixture's.
        pub context: Mutex<Context>,
        pub timeout: Mutex<Duration>,
        /// No thread can be started.
        pub no_threads: AtomicBool,
        /// How many threads started by [`AppCore::spawn`] have ended.
        pub ended: Arc<AtomicUsize>,
        /// The next look at the machine panics, as a change that breaks half-way does.
        pub breaks: AtomicBool,
        /// Where a preparation waits once it has read the quarantine: it says it got there, then
        /// waits to be released.
        pub after_read: Mutex<Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>>,
        /// An approved apply has reached the change lock.
        pub waiting_for_change: AtomicBool,
        start: Instant,
        /// How far the test has moved the clock. Real time does not move it.
        passed: Mutex<Duration>,
    }

    impl Default for Fake {
        fn default() -> Fake {
            Fake {
                available: AtomicBool::new(false),
                checks: AtomicUsize::new(0),
                hold_check: Mutex::default(),
                asked: Mutex::default(),
                context: Mutex::new(Context::new(Default::default(), Some(Default::default()), None)),
                timeout: Mutex::new(Duration::from_secs(300)),
                no_threads: AtomicBool::new(false),
                ended: Arc::default(),
                breaks: AtomicBool::new(false),
                after_read: Mutex::default(),
                waiting_for_change: AtomicBool::new(false),
                start: Instant::now(),
                passed: Mutex::default(),
            }
        }
    }

    impl Fake {
        pub fn advance(&self, by: Duration) {
            *self.passed.lock().unwrap() += by;
        }

        /// The messages Windows Hello was asked with, in order.
        pub fn messages(&self) -> Vec<String> {
            self.asked.lock().unwrap().iter().map(|a| a.message.clone()).collect()
        }

        /// Answers question `n`, the first being 0.
        pub fn answer(&self, n: usize, verified: bool) {
            let answer = if verified { Ok(Proof::new(Method::WindowsHello)) } else { Err(PresenceError::Canceled) };
            let _ = self.asked.lock().unwrap()[n].reply.send(answer);
        }
    }

    impl AppCore {
        pub(in crate::core) fn hello_available(&self) -> bool {
            self.fake.checks.fetch_add(1, Ordering::SeqCst);
            let _held = self.fake.hold_check.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            self.fake.available.load(Ordering::SeqCst)
        }

        pub(in crate::core) fn hello(&self, _hwnd: isize, message: &str) -> Result<Proof, PresenceError> {
            let (reply, answer) = mpsc::channel();
            self.fake.asked.lock().unwrap().push(Ask { message: message.to_string(), reply });
            answer.recv_timeout(UNANSWERED).unwrap_or(Err(PresenceError::TimedOut))
        }

        pub(in crate::core) fn after_read(&self) {
            let waits = self.fake.after_read.lock().unwrap().take();
            if let Some((reached, release)) = waits {
                let _ = reached.send(());
                let _ = release.recv_timeout(UNANSWERED);
            }
        }

        pub(in crate::core) fn foreground_window(&self) -> isize {
            0
        }

        pub(in crate::core) fn spawn(&self, name: &str, work: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
            if self.fake.no_threads.load(Ordering::SeqCst) {
                return Err(std::io::Error::other("no more threads"));
            }
            let ended = self.fake.ended.clone();
            let work = move || {
                work();
                ended.fetch_add(1, Ordering::SeqCst);
            };
            std::thread::Builder::new().name(name.into()).spawn(work).map(drop)
        }

        pub(in crate::core) fn with_context<R>(&self, f: impl FnOnce(&Context) -> R) -> R {
            assert!(!self.fake.breaks.swap(false, Ordering::SeqCst), "the change breaks, as the test asked");
            f(&self.fake.context.lock().unwrap())
        }

        pub(in crate::core) fn clock(&self) -> Instant {
            self.fake.start + *self.fake.passed.lock().unwrap()
        }

        pub(in crate::core) fn approval_timeout(&self) -> Duration {
            *self.fake.timeout.lock().unwrap()
        }
    }
}
