//! The shared memory, fed as industry's answers arrive (#272): what a
//! ticket's view and the releases board answered, as `decide::shared`
//! keeps them, and nothing of a person's. A person's chat lines go to
//! their own memory alone (`App::kept`); this sees industry's answers
//! only.
//!
//! The writes are off the answer's way: they run on one thread of their
//! own, in the order the answers came, so a slow or failing `vipune` never
//! holds or fails what the person asked for. A write that fails is said in
//! the server's log, never silent (R6), and the item is written again with
//! the next answer that holds it. An item already written with the same
//! text is not written again.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use obeya_core::answers::{
    self, Access, Answered, Applied, Board, Changed, Closed, Comment, Console, Filed, Flow, Hint,
    Me, Placed, Planned, ReleasePressed, ReleasesAnswer, ReportCan, Reported, SignedOut, Skills,
    Taken, TextAdded, Tickets, View,
};
use obeya_core::asks::{
    ApplyAsk, ChangeAsk, Close, CommentAsk, FileAsk, MoveAsk, Press, ReleaseKind, ReportAsk,
};
use obeya_core::decide::shared::{self, Item};
use obeya_core::outcomes::{Down, Fail};
use obeya_port::Fut;
use obeya_port::industry::{Industry, On};
use obeya_port::memory::{Doc, Memory};
use tokio::sync::mpsc as tokio_mpsc;

use super::{Log, Running};

/// The speaker every shared item names: the factory's record, never a
/// person.
const FROM: &str = "factory";

/// Which item, of which factory: its factory, cid and seq.
type Key = (String, String, u64);

/// The texts handed to the writer, by item: what is written, or on its
/// way. A failed write takes its item out again.
type Handed = Mutex<HashMap<Key, String>>;

/// Industry, as the app asks it once the shared memory is on: every
/// answer as `inner` gave it, and what a ticket's view and the releases
/// board hold handed to the shared memory's writer.
pub(super) struct Sharing {
    inner: Arc<dyn Industry>,
    handed: Arc<Handed>,
    to_writer: Mutex<mpsc::Sender<Batch>>,
    tasks: Arc<AtomicUsize>,
}

/// One answer's new items, for one factory, counted as a background task
/// until written.
struct Batch {
    factory: String,
    items: Vec<Item>,
    _running: Running,
}

impl Sharing {
    /// Shares what `inner` answers into `memory`, which must be the shared
    /// kind (the app holds it so). Its writer is one thread, which ends
    /// when this does. A failed write is said through `log`, and counted
    /// in `tasks` until done, so `App::settled` waits for it.
    pub(super) fn new(
        inner: Arc<dyn Industry>,
        memory: Arc<dyn Memory>,
        log: Arc<Log>,
        tasks: Arc<AtomicUsize>,
    ) -> Sharing {
        let handed: Arc<Handed> = Arc::default();
        let (to_writer, batches) = mpsc::channel::<Batch>();
        let kept = Arc::clone(&handed);
        std::thread::spawn(move || {
            for b in batches {
                write(&*memory, &log, &kept, &b);
            }
        });
        Sharing {
            inner,
            handed,
            to_writer: Mutex::new(to_writer),
            tasks,
        }
    }

    /// Hands the items whose text is new to the writer.
    fn share(&self, factory: &str, items: Vec<Item>) {
        let items: Vec<Item> = {
            let mut handed = self.handed.lock().unwrap_or_else(|e| e.into_inner());
            items
                .into_iter()
                .filter(|i| {
                    let key = (factory.to_owned(), i.cid.clone(), i.seq);
                    if handed.get(&key) == Some(&i.text) {
                        return false;
                    }
                    handed.insert(key, i.text.clone());
                    true
                })
                .collect()
        };
        if items.is_empty() {
            return;
        }
        self.tasks.fetch_add(1, Ordering::SeqCst);
        let batch = Batch {
            factory: factory.to_owned(),
            items,
            _running: Running(Arc::clone(&self.tasks)),
        };
        let sent = self
            .to_writer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .send(batch);
        // The writer ends only with a panic; its items are then said, and
        // the batch's count ends as the batch is dropped.
        if let Err(mpsc::SendError(b)) = sent {
            for i in &b.items {
                forget(&self.handed, &b.factory, i);
            }
            eprintln!("tehas-obeya: shared memory: the writer is gone");
        }
    }

    fn view(&self, factory: &str, view: &View) {
        self.share(factory, shared::ticket(view));
    }
}

/// Writes one batch, in order. A write that fails is said with the item
/// it missed, and the item is taken out of what was handed, so its next
/// answer writes it again.
fn write(memory: &dyn Memory, log: &Log, handed: &Handed, b: &Batch) {
    for i in &b.items {
        let doc = Doc {
            factory: b.factory.clone(),
            cid: i.cid.clone(),
            seq: i.seq,
            at: 0,
            who: FROM.to_owned(),
            text: i.text.clone(),
        };
        // The shared memory names no login: its store is no person's.
        if let Err(e) = memory.add("", &doc) {
            forget(handed, &b.factory, i);
            log.say(format_args!(
                "tehas-obeya: shared memory: {} {} {} was not kept: {e}",
                b.factory, i.cid, i.seq
            ));
        }
    }
}

/// `item` taken out of what was handed, unless a newer text took its place.
fn forget(handed: &Handed, factory: &str, item: &Item) {
    let mut handed = handed.lock().unwrap_or_else(|e| e.into_inner());
    let key = (factory.to_owned(), item.cid.clone(), item.seq);
    if handed.get(&key) == Some(&item.text) {
        handed.remove(&key);
    }
}

// Every method forwards to the inner industry; a ticket's view and the
// releases board are shared on their way back.
impl Industry for Sharing {
    fn take<'a>(&'a self, code: &'a str, verifier: &'a str) -> Fut<'a, Result<Taken, Fail>> {
        self.inner.take(code, verifier)
    }

    fn me<'a>(&'a self, session: &'a str) -> Fut<'a, Result<Me, Fail>> {
        self.inner.me(session)
    }

    fn sign_out<'a>(&'a self, session: &'a str) -> Fut<'a, Result<SignedOut, Fail>> {
        self.inner.sign_out(session)
    }

    fn access<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Access, Fail>> {
        self.inner.access(on)
    }

    fn tickets<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Tickets, Fail>> {
        self.inner.tickets(on)
    }

    fn releases<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Board, Fail>> {
        Box::pin(async move {
            let r = self.inner.releases(on).await;
            if let Ok(Board::Read(Answered {
                read: ReleasesAnswer::Board(b),
                ..
            })) = &r
            {
                self.share(on.factory, shared::board(b));
            }
            r
        })
    }

    fn ticket<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<answers::Ticket, Fail>> {
        Box::pin(async move {
            let r = self.inner.ticket(on, n).await;
            if let Ok(answers::Ticket { view: Some(v), .. }) = &r {
                self.view(on.factory, v);
            }
            r
        })
    }

    fn console<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        offset: Option<u64>,
    ) -> Fut<'a, Result<Console, Fail>> {
        self.inner.console(on, n, offset)
    }

    fn flow<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Flow, Fail>> {
        self.inner.flow(on, n)
    }

    fn may_report<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<ReportCan, Fail>> {
        self.inner.may_report(on)
    }

    fn skills<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Skills, Fail>> {
        self.inner.skills(on)
    }

    fn hints<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<tokio_mpsc::Receiver<Hint>, Down>> {
        self.inner.hints(on)
    }

    fn plan<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Answered<Planned>, Fail>> {
        self.inner.plan(on)
    }

    fn apply<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a ApplyAsk,
    ) -> Fut<'a, Result<Answered<Applied>, Fail>> {
        self.inner.apply(on, ask)
    }

    fn move_unit<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a MoveAsk,
    ) -> Fut<'a, Result<Answered<Placed>, Fail>> {
        self.inner.move_unit(on, ask)
    }

    fn prepare<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        self.inner.prepare(on, kind)
    }

    fn release<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        self.inner.release(on, kind)
    }

    fn press<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        press: &'a Press,
    ) -> Fut<'a, Result<Answered<View>, Fail>> {
        Box::pin(async move {
            let r = self.inner.press(on, n, press).await;
            if let Ok(a) = &r {
                self.view(on.factory, &a.read);
            }
            r
        })
    }

    fn close<'a>(&'a self, on: On<'a>, n: u64, close: &'a Close) -> Fut<'a, Result<Closed, Fail>> {
        Box::pin(async move {
            let r = self.inner.close(on, n, close).await;
            if let Ok(c) = &r {
                self.view(on.factory, &c.view.read);
            }
            r
        })
    }

    fn add_point<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        point: &'a str,
    ) -> Fut<'a, Result<TextAdded, Fail>> {
        self.inner.add_point(on, n, point)
    }

    fn change<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a ChangeAsk,
    ) -> Fut<'a, Result<Changed, Fail>> {
        self.inner.change(on, n, ask)
    }

    fn comment<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a CommentAsk,
    ) -> Fut<'a, Result<Comment, Fail>> {
        self.inner.comment(on, n, ask)
    }

    fn file<'a>(&'a self, on: On<'a>, ask: &'a FileAsk) -> Fut<'a, Result<Filed, Fail>> {
        self.inner.file(on, ask)
    }

    fn report<'a>(&'a self, on: On<'a>, ask: &'a ReportAsk) -> Fut<'a, Result<Reported, Fail>> {
        self.inner.report(on, ask)
    }
}
