//! A gate where the fakes hold a call, so a test can act while it is held,
//! and the waits the tests share. Each wait has a limit, and no test sleeps
//! to force an order.

use std::sync::{Arc, Condvar, Mutex};
use std::thread::ThreadId;
use std::time::Duration;

use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use crate::common::World;

#[path = "../../../store/tests/support/repeat.rs"]
pub(crate) mod repeat;

/// The longest a test waits for a call.
pub(crate) const LIMIT: Duration = Duration::from_secs(30);

/// Where the fake store holds each call, until it is opened. A call on a
/// thread of the runtime is not held, since that could stop the runtime
/// and the test with it. It is only said.
pub(crate) struct Gate {
    open: Arc<(Mutex<bool>, Condvar)>,
    /// Each call that has come: whether it came on a thread of the runtime.
    came: UnboundedReceiver<bool>,
}

/// Where a fake lets a test step in.
type Step = Mutex<Option<Arc<dyn Fn() + Send + Sync>>>;

impl Gate {
    pub(crate) fn new(w: &World, runtime: Vec<ThreadId>) -> Gate {
        Gate::at(&w.store.at_files, runtime)
    }

    pub(crate) fn at(step: &Step, runtime: Vec<ThreadId>) -> Gate {
        let open = Arc::new((Mutex::new(false), Condvar::new()));
        let (say, came) = unbounded_channel();
        let gate = Arc::clone(&open);
        *step.lock().unwrap() = Some(Arc::new(move || {
            let on_runtime = runtime.contains(&std::thread::current().id());
            let _ = say.send(on_runtime);
            if !on_runtime {
                let (open, opened) = &*gate;
                let shut = open.lock().unwrap();
                let _ = opened.wait_timeout_while(shut, LIMIT, |o| !*o).unwrap();
            }
        }));
        Gate { open, came }
    }

    /// The next call has come, and not on a thread of the runtime.
    pub(crate) async fn comes_off_the_runtime(&mut self, what: &str) {
        let came = tokio::time::timeout(LIMIT, self.came.recv()).await;
        let on_runtime = came.expect("a call comes").expect("the gate stands");
        assert!(
            !on_runtime,
            "{what}: the store is called on a thread of the runtime"
        );
    }

    pub(crate) fn nothing_came(&mut self) -> bool {
        self.came.try_recv().is_err()
    }

    pub(crate) fn open(&self) {
        *self.open.0.lock().unwrap() = true;
        self.open.1.notify_all();
    }
}

// A failed test still lets its held calls end.
impl Drop for Gate {
    fn drop(&mut self) {
        self.open();
    }
}

/// Waits until `met`, for at most [`LIMIT`].
pub(crate) async fn until(what: &str, met: impl Fn() -> bool) {
    let wait = async {
        while !met() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let met = tokio::time::timeout(LIMIT, wait).await;
    assert!(met.is_ok(), "{what}");
}
