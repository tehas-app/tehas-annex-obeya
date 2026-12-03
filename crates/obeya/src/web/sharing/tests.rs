//! The writer's order (#272): what the shared memory is left with when
//! two answers for one item race, their batches reaching the writer in
//! the other order than the answers came.

use std::sync::RwLock;

use obeya_port::memory::{Fail as MemoryFail, Hit};

use super::*;

/// Every text the shared memory was given, in order.
#[derive(Default)]
struct Taken(Mutex<Vec<String>>);

impl Memory for Taken {
    fn kind(&self) -> obeya_port::memory::Kind {
        obeya_port::memory::Kind::Shared
    }

    fn add(&self, _: &str, doc: &Doc) -> Result<(), MemoryFail> {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(doc.text.clone());
        Ok(())
    }

    fn search_words(&self, _: &str, _: &str, _: usize) -> Result<Vec<Hit>, MemoryFail> {
        Ok(Vec::new())
    }

    fn search_meaning(&self, _: &str, _: &str, _: usize) -> Result<Vec<Hit>, MemoryFail> {
        Ok(Vec::new())
    }

    fn remove(&self, _: &str, _: &str, _: &str) -> Result<(), MemoryFail> {
        Err(MemoryFail::Refused)
    }

    fn clear(&self, _: &str) -> Result<(), MemoryFail> {
        Err(MemoryFail::Refused)
    }
}

fn head(text: &str) -> Item {
    Item {
        cid: "ticket-431".to_owned(),
        seq: 0,
        text: text.to_owned(),
    }
}

fn batch(items: Vec<Item>) -> Batch {
    Batch {
        factory: "acme".to_owned(),
        items,
        _running: Running(Arc::new(AtomicUsize::new(1))),
    }
}

#[test]
fn two_answers_racing_a_then_b_leave_b_whatever_order_their_batches_come() {
    let handed = Handed::default();
    let log = Log(RwLock::new(Box::new(|_| {})));
    let taken = Taken::default();
    // The answers come A, then B, and each hands its text.
    let a = hand(&handed, "acme", vec![head("#431 A")]);
    let b = hand(&handed, "acme", vec![head("#431 B")]);
    assert_eq!((a.len(), b.len()), (1, 1));
    // Their batches reach the writer the other way round.
    write(&taken, &log, &handed, &batch(b));
    write(&taken, &log, &handed, &batch(a));
    let got = taken.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
    // B, once: the later batch finds nothing newer to write.
    assert_eq!(got, vec!["#431 B".to_owned()]);
    // B answered again is not handed again.
    assert!(hand(&handed, "acme", vec![head("#431 B")]).is_empty());
}
