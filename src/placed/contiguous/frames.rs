//! 2 KiB frames that the workers of one call share, for a block's rank queues and then its codes.
//!
//! A frame is written by one stage, read by a later stage of the same block, and dead after that.
//! The next stage to start, of any block, is lent the frames that died last, whose lines are the
//! likeliest to be in the shared cache still.
//!
//! **Ownership.** `Slab` owns the bytes. `Stock::start` cuts them once, by `chunks_exact_mut`, so a
//! frame is a unique `&mut [u8; BYTES]` and can only be moved: in the stock, or with the one worker
//! or the one planned block that holds it. No frame is known by number and none is copied.
//!
//! **Lifetime.** `'f` is the borrow of the slab, which an attempt makes before its decoders and its
//! plans and so drops after them. Plans outlive an epoch (the threads join, the destination grows,
//! new threads start) and take their frames with them.
//!
//! **Failure.** A worker that refuses, fails or panics may drop frames it holds. They are then lost
//! to the call, never lent twice, and the slab still frees them. A stage that cannot have all it
//! may need takes none and uses the buffers it used before there were frames. So a slab that could
//! not be allocated, or one too small, costs time and not the output.
//!
//! **Contents.** Lent as another block left them. Each stage writes what it later reads.

use std::slice::ChunksExactMut;
use std::sync::Mutex;

pub(crate) const BYTES: usize = 2048;
pub(crate) type Frame = [u8; BYTES];

/// Call-owned storage. Only a worker asking for frames can allocate it.
pub(crate) struct Slab {
    count: usize,
    bytes: Vec<u8>,
}

impl Slab {
    pub(crate) fn new(count: usize) -> Self {
        Self {
            count,
            bytes: Vec::new(),
        }
    }

    pub(crate) fn frames(&mut self) -> Frames<'_> {
        Frames {
            stock: Mutex::new(Stock {
                owner: Some(self),
                used: Vec::new(),
                rest: [].chunks_exact_mut(BYTES),
            }),
        }
    }
}

struct Stock<'f> {
    owner: Option<&'f mut Slab>,
    /// read for the last time, the latest at the end
    used: Vec<&'f mut Frame>,
    /// never lent
    rest: ChunksExactMut<'f, u8>,
}

impl Stock<'_> {
    /// Consume the exclusive borrow once, even on failure. The iterator
    /// then owns that borrow across all epochs, independently of the lock.
    fn start(&mut self) {
        if let Some(slab) = self.owner.take() {
            slab.bytes = slab
                .count
                .checked_add(1)
                .and_then(|n| n.checked_mul(BYTES))
                .and_then(crate::demand_zero::try_zeroed)
                .unwrap_or_default();
            let from = slab
                .bytes
                .as_ptr()
                .align_offset(BYTES)
                .min(slab.bytes.len());
            self.rest = slab.bytes[from..].chunks_exact_mut(BYTES);
        }
    }
}

/// The frames no stage holds
pub(crate) struct Frames<'f> {
    stock: Mutex<Stock<'f>>,
}

impl<'f> Frames<'f> {
    fn stock(&self) -> std::sync::MutexGuard<'_, Stock<'f>> {
        // (no code that can leave the stock half changed runs under the lock)
        self.stock.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Exchange what a stage has read for what the next writes: `done` goes back, then `used` gets
    /// at most `likely` frames, the latest dead first, and `spare` is filled up to `most` in both:
    /// with frames never written while there are any, for they cost nothing until they are.
    /// `false`, with `used` empty, where there are not so many.
    pub(crate) fn swap(
        &self,
        done: &mut Vec<&'f mut Frame>,
        used: &mut Vec<&'f mut Frame>,
        spare: &mut Vec<&'f mut Frame>,
        likely: usize,
        most: usize,
    ) -> bool {
        debug_assert!(used.is_empty());
        let mut s = self.stock();
        if most != 0 {
            s.start();
        }
        s.used.append(done);
        let from = s.used.len().saturating_sub(likely.min(most));
        used.extend(s.used.drain(from..).rev());
        while used.len() + spare.len() < most {
            let Some(f) = s.rest.next().and_then(|f| f.try_into().ok()) else {
                break;
            };
            spare.push(f);
        }
        let short = most.saturating_sub(used.len() + spare.len());
        if short > s.used.len() {
            s.used.extend(used.drain(..).rev());
            return false;
        }
        spare.extend(s.used.drain(..short));
        true
    }

    /// Frames a stage has read for the last time
    pub(crate) fn dead(&self, done: &mut Vec<&'f mut Frame>) {
        if !done.is_empty() {
            self.stock().used.append(done);
        }
    }

    /// Keep the first `n` of the frames lent, `used` then `spare`, in `used`. The rest of `used`
    /// goes back under what dies next, in the order it came. The rest of `spare` stays with the worker.
    pub(crate) fn keep(
        &self,
        used: &mut Vec<&'f mut Frame>,
        spare: &mut Vec<&'f mut Frame>,
        n: usize,
    ) {
        if n < used.len() {
            self.stock().used.extend(used.drain(n..).rev());
        } else {
            let more = n - used.len();
            used.extend(spare.drain(..more));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(f: &Frame) -> usize {
        f.as_ptr() as usize
    }

    #[test]
    fn miri_a_frame_has_one_holder_and_the_latest_dead_goes_first() {
        let mut slab = Slab::new(8);
        let frames = slab.frames();
        let (mut a, mut b, mut new, mut none) = (vec![], vec![], vec![], vec![]);
        assert!(frames.swap(&mut none, &mut a, &mut new, 3, 4));
        assert_eq!((a.len(), new.len()), (0, 4));
        frames.keep(&mut a, &mut new, 3);
        assert_eq!((a.len(), new.len()), (3, 1));
        for (i, f) in a.iter_mut().enumerate() {
            assert_eq!(at(f) % BYTES, 0);
            f.fill(i as u8 + 1);
        }
        // the third written is the latest dead
        frames.dead(&mut a);
        assert!(frames.swap(&mut none, &mut b, &mut new, 2, 3));
        assert_eq!((b.len(), new.len(), b[0][0], b[1][9]), (2, 1, 3, 2));
        // what is not needed is lent again in the same order
        frames.keep(&mut b, &mut new, 0);
        assert!(frames.swap(&mut none, &mut b, &mut new, 9, 3));
        assert_eq!((b[0][0], b[1][0], b[2][0]), (3, 2, 1));
        // eight at most, each once
        let mut c = vec![];
        assert!(frames.swap(&mut none, &mut a, &mut c, 9, 4));
        let mut all: Vec<_> = a
            .iter()
            .chain(&b)
            .chain(&new)
            .chain(&c)
            .map(|f| at(f))
            .collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 8);
        // with none never written left, dead ones are spare
        frames.dead(&mut a);
        assert!(frames.swap(&mut none, &mut a, &mut c, 1, 8 - b.len() - new.len()));
        frames.dead(&mut a);
        // short: nothing used is kept
        frames.dead(&mut b);
        assert!(!frames.swap(&mut none, &mut b, &mut new, 2, 9));
        assert!(b.is_empty());
        assert!(frames.swap(&mut none, &mut b, &mut new, 3, 3));
        assert_eq!(b.len(), 3);
    }

    #[test]
    fn miri_no_request_no_storage() {
        let mut slab = Slab::new(10);
        {
            let frames = slab.frames();
            frames.dead(&mut vec![]);
            assert!(frames.swap(&mut vec![], &mut vec![], &mut vec![], 0, 0));
            assert!(frames.stock().owner.is_some());
        }
        assert_eq!(slab.bytes.capacity(), 0);
    }

    #[test]
    fn miri_no_slab_lends_nothing() {
        let mut slab = Slab::new(usize::MAX);
        let frames = slab.frames();
        assert!(!frames.swap(&mut vec![], &mut vec![], &mut vec![], 1, 1));
    }
}
