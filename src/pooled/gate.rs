//! Research only (`stream-pool`): how many threads of a whole-block pool may run a block's back
//! half (MTF, inversion, RLE1, CRC) at once while the open kernel is refusing the blocks.
//!
//! A refused block is inverted by a walk over a table of 4 bytes a row. On the i9-10900K the
//! same walks, with the same instructions and cache misses, cost far more CPU once eight or ten
//! blocks are decoded at a time, and no more at six (docs/journal/2026-11-30-text-walk-l3/,
//! 2026-11-30-text-walk-snoop/). `StreamDecoder` runs six workers there (`parallel::shared_workers_at`);
//! a pool of one whole block a thread runs ten. Reading a block's symbols has no such table, so
//! the back half is held first, and the other threads may read ahead, or be held to a few too (`Hold`).
//!
//! Every permit is given back by `Drop`, when its block is done, failed or unwinding, and no
//! thread holds one while it waits for anything. So a waiting thread always gets one.
use std::collections::BTreeSet;
use std::sync::{Condvar, Mutex, MutexGuard};

use crate::block::SymBuf;
use crate::bwt::OpenCells;
use crate::Scratch;

/// The least output that says anything of the route: a shorter block's table fits a core's cache
const COUNTED_FROM: usize = 256 << 10;
/// The blocks remembered, a bit each, and how many of them walked for the next to be held
const RECENT: u32 = 0b1111;
const WALKED: u32 = 3;

/// How blocks are held while they walk
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hold {
    /// The most back halves at once (at least one)
    pub cap: usize,
    /// The most threads reading symbols at once, if they are held too: with it, no more than
    /// `fronts + cap` threads work, as in the stream decoder, which has one scanner
    pub fronts: Option<usize>,
    /// The blocks share the buffers of those that may run at once, the last used first.
    /// Otherwise each thread keeps its own, so that the permits, passing from thread to thread,
    /// bring every thread's tables through the cache though only `cap` are in use.
    pub share: bool,
    /// Hold from the first block on, until blocks are seen not to walk
    pub from_start: bool,
}

impl Hold {
    pub fn at(cap: usize) -> Self {
        Hold {
            cap,
            fronts: None,
            share: false,
            from_start: false,
        }
    }
}

/// One half's threads: those at work, and the blocks waiting, by their order in the input
#[derive(Default)]
struct Half {
    active: usize,
    waiting: BTreeSet<u64>,
}

#[derive(Default)]
struct State {
    front: Half,
    back: Half,
    recent: u32,
    held: u64,
    /// the buffers no block is using, the last used at the end
    spare: Vec<Scratch<OpenCells>>,
    spare_syms: Vec<SymBuf>,
}

pub(crate) struct Gate {
    hold: Hold,
    state: Mutex<State>,
    cv: Condvar,
}

/// A thread reading a block's symbols
pub(crate) struct Front<'a> {
    gate: &'a Gate,
    /// a shared buffer for them
    pub(crate) syms: Option<SymBuf>,
}

/// A thread in a block's back half
pub(crate) struct Back<'a> {
    gate: &'a Gate,
    walked: Option<bool>,
    /// the shared buffers it decodes in, if not its thread's own
    pub(crate) scratch: Option<Scratch<OpenCells>>,
}

impl State {
    fn walking(&self) -> bool {
        (self.recent & RECENT).count_ones() >= WALKED
    }
}

impl Gate {
    pub(crate) fn new(hold: Hold) -> Self {
        Gate {
            hold: Hold {
                cap: hold.cap.max(1),
                fronts: hold.fronts.map(|n| n.max(1)),
                ..hold
            },
            state: Mutex::new(State {
                recent: if hold.from_start { RECENT } else { 0 },
                ..State::default()
            }),
            cv: Condvar::new(),
        }
    }

    /// Whether `threads` are as many as may work now: both halves are held, and blocks walk
    pub(crate) fn enough(&self, threads: usize) -> bool {
        self.hold
            .fronts
            .is_some_and(|n| threads >= n.saturating_add(self.hold.cap))
            && self.lock().walking()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Wait until block `n` may run a half that at most `cap` threads run while blocks walk: the first
    /// in the input first, so that what is delivered next is never behind what comes after
    fn wait(
        &self,
        n: u64,
        cap: usize,
        half: impl Fn(&mut State) -> &mut Half,
    ) -> MutexGuard<'_, State> {
        let mut st = self.lock();
        half(&mut st).waiting.insert(n);
        let mut held = false;
        while st.walking() && {
            let h = half(&mut st);
            h.active >= cap || h.waiting.first() != Some(&n)
        } {
            held = true;
            st = self.cv.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        st.held += u64::from(held);
        let h = half(&mut st);
        h.waiting.remove(&n);
        h.active += 1;
        if !h.waiting.is_empty() && h.active < cap {
            self.cv.notify_all();
        }
        st
    }

    pub(crate) fn front(&self, n: u64) -> Option<Front<'_>> {
        let mut st = self.wait(n, self.hold.fronts?, |st| &mut st.front);
        let syms =
            (self.hold.share && st.walking()).then(|| st.spare_syms.pop().unwrap_or_default());
        Some(Front { gate: self, syms })
    }

    pub(crate) fn back(&self, n: u64) -> Back<'_> {
        let mut st = self.wait(n, self.hold.cap, |st| &mut st.back);
        let scratch = (self.hold.share && st.walking()).then(|| st.spare.pop().unwrap_or_default());
        Back {
            gate: self,
            walked: None,
            scratch,
        }
    }

    /// A block's symbols are read: their buffer for the next, or back where nobody shares
    pub(crate) fn keep(&self, syms: SymBuf) -> Option<SymBuf> {
        let mut st = self.lock();
        let most = self.hold.cap + self.hold.fronts.unwrap_or(0);
        if self.hold.share && st.walking() && st.spare_syms.len() < most {
            st.spare_syms.push(syms);
            return None;
        }
        Some(syms)
    }

    /// The halves that waited
    pub(crate) fn held(&self) -> u64 {
        self.lock().held
    }

    fn leave(&self, st: MutexGuard<'_, State>) {
        let wake = !(st.front.waiting.is_empty() && st.back.waiting.is_empty());
        drop(st);
        if wake {
            // (all: the one whose turn it is, or everyone once blocks stop walking)
            self.cv.notify_all();
        }
    }
}

impl Back<'_> {
    /// The block came to `len` bytes, and walked or not
    pub(crate) fn decoded(&mut self, len: usize, walked: bool) {
        self.walked = (len >= COUNTED_FROM).then_some(walked);
    }
}

impl Drop for Front<'_> {
    fn drop(&mut self) {
        let mut st = self.gate.lock();
        st.front.active -= 1;
        self.gate.leave(st);
    }
}

impl Drop for Back<'_> {
    fn drop(&mut self) {
        let mut st = self.gate.lock();
        st.back.active -= 1;
        if let Some(w) = self.walked {
            st.recent = st.recent << 1 | u32::from(w);
        }
        // (a panic leaves the buffers in no known state)
        let mut spent = self.scratch.take();
        if !std::thread::panicking() && st.spare.len() < self.gate.hold.cap {
            st.spare.extend(spent.take());
        }
        self.gate.leave(st);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    fn run(gate: &Gate, blocks: usize, walked: bool, len: usize) -> usize {
        let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|s| {
            for t in 0..8 {
                let (now, most) = (&now, &most);
                s.spawn(move || {
                    for i in 0..blocks {
                        let block = || {
                            let mut p = gate.back((i * 8 + t) as u64);
                            most.fetch_max(now.fetch_add(1, SeqCst) + 1, SeqCst);
                            std::thread::sleep(std::time::Duration::from_micros(200));
                            now.fetch_sub(1, SeqCst);
                            assert!((i + t) % 5 != 0, "a decode that panics, as this test asks");
                            p.decoded(len, walked);
                        };
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(block));
                    }
                });
            }
        });
        let st = gate.lock();
        assert_eq!((st.back.active, st.back.waiting.len()), (0, 0));
        most.into_inner()
    }

    /// Walking blocks are held at the cap, the others never, and both end, panics and all
    #[test]
    fn holds_only_what_walks() {
        let gate = Gate::new(Hold::at(3));
        run(&gate, 20, false, 900_000);
        run(&gate, 20, true, 1000);
        assert_eq!(gate.held(), 0);
        for _ in 0..4 {
            gate.back(0).decoded(900_000, true);
        }
        assert!(run(&gate, 40, true, 900_000) <= 3);
        assert!(gate.held() > 0);
        // (and lets go again)
        run(&gate, 40, false, 900_000);
        let held = gate.held();
        run(&gate, 20, false, 900_000);
        assert_eq!(gate.held(), held);
    }

    /// While blocks walk one thread reads symbols, both halves take the blocks in order, and the
    /// buffers of those that ran are the ones used again
    #[test]
    fn in_order_and_shared() {
        let gate = Gate::new(Hold {
            fronts: Some(1),
            share: true,
            from_start: true,
            ..Hold::at(2)
        });
        let (order, go) = (Mutex::new(Vec::new()), std::sync::Barrier::new(9));
        let first = gate.front(0).expect("held");
        std::thread::scope(|s| {
            for n in 1..9 {
                let (gate, order, go) = (&gate, &order, &go);
                s.spawn(move || {
                    go.wait();
                    let front = gate.front(n).expect("held");
                    assert!(front.syms.is_some());
                    order.lock().unwrap().push(n);
                    drop(front);
                    let mut back = gate.back(n);
                    assert!(back.scratch.is_some());
                    back.decoded(900_000, true);
                });
            }
            go.wait();
            while gate.lock().front.waiting.len() < 8 {
                std::thread::yield_now();
            }
            drop(first);
        });
        assert_eq!(order.into_inner().unwrap(), (1..9).collect::<Vec<_>>());
        assert!(gate.enough(3) && !gate.enough(2));
        assert!((1..=2).contains(&gate.lock().spare.len()));
        // (a block that does not walk is not held, nor lent anything)
        (0..4).for_each(|n| gate.back(n).decoded(900_000, false));
        assert!(!gate.enough(3) && gate.back(9).scratch.is_none());
    }
}
