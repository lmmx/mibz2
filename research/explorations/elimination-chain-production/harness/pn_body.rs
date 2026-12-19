
pub use super::a::FlatSlice;
pub const NARROW_NODES: usize = 1 << 16;
pub trait Links { const STRIDE: usize; const BOTTOM: usize; }
pub struct Narrow;
impl Links for Narrow { const STRIDE: usize = 4; const BOTTOM: usize = 1; }
pub struct FlatSliceElim<'a, 'b, L: Links> {
    pub a: &'a mut [u32],
    pub tape: FlatSlice<'b>,
    pub nodes: u32,
    pub _links: std::marker::PhantomData<L>,
}
impl<'a, 'b, L: Links> FlatSliceElim<'a, 'b, L> {
    pub fn run_nocheck(&mut self, remaining: &mut u32, steps: &mut usize) {
        self.eliminate_narrow(remaining, steps)
    }
    #[inline(never)]
    pub fn sound_only(&self) -> bool {
        self.narrow_sound()
    }
    pub fn run(&mut self, remaining: &mut u32, steps: &mut usize) {
        assert!(self.narrow_sound());
        self.eliminate_narrow(remaining, steps)
    }
    /// Invariant I of [`Self::eliminate_narrow`]'s safety argument, checked in one pass over
    /// the nodes: every link half names a node, and every word starts at or below the tape's
    /// `limit`; with the arena and tape bounds. One block's elimination takes about as many
    /// steps as it has nodes, each a chain of dependent loads; this pass streams the same
    /// nodes once.
    #[cfg(target_endian = "little")]
    fn narrow_sound(&self) -> bool {
        let nodes = self.nodes as usize;
        let limit = self.tape.limit;
        if nodes == 0
            || nodes > NARROW_NODES
            || 4 * nodes > self.a.len()
            || limit + 32 > self.tape.v.len()
            || self.tape.stop > limit
        {
            return false;
        }
        // One node is one 4-lane vector: lanes 0 and 1 (the two sides' links) check both
        // halves against the last node, lane 3 (the word) its start against `limit`, lane 2
        // (the width) nothing. Every value compared is below 2^19, so as an `i32` it is
        // nonnegative, and a bound of `i32::MAX` passes everything.
        let (last, limit) = (nodes as i32 - 1, limit as i32);
        const MAX: i32 = i32::MAX;
        let low_mask = [0xFFFF, 0xFFFF, 0, FLAT_MASK as i32];
        let low_bound = [last, last, MAX, limit];
        let high_bound = [last, last, MAX, MAX];
        let mut over = [0i32; 4];
        for node in self.a[..4 * nodes].chunks_exact(4) {
            for lane in 0..4 {
                let w = node[lane] as i32;
                let (low, high) = (w & low_mask[lane], ((w as u32) >> 16) as i32);
                over[lane] |= i32::from(low > low_bound[lane]) | i32::from(high > high_bound[lane]);
            }
        }
        over == [0; 4]
    }


    /// `eliminate::<false>` on `Narrow` links, with its loop-carried state kept out of memory
    /// (`elimination-chain` V6, `docs/journal/2026-12-19-elimination-chain.md`): the result is
    /// the general loop's, link for link on the live lists, width and word for every live node,
    /// byte for byte on the tape.
    ///
    /// What changes is the critical path between steps:
    /// - the two live tails `x` and `y`, their widths and their words are held in registers;
    ///   the sentinel's two tail links (`prev(0, side)`) and the surviving tail's shrinking
    ///   width are written once, when the loop ends, not stored and reloaded every step;
    /// - a link is read and written as the 16-bit half it is, so a `next` store never feeds a
    ///   wider load of the same word through store forwarding;
    /// - an equal-width step puts `x` straight into `y`'s place on side 0 (`insert` then `cut`
    ///   in the general loop);
    /// - `FlatSlice::put`'s long-word and tape-full path is outlined, cold, by value
    ///   ([`put_cold`]), so the tape's state stays in registers too.
    ///
    /// # Safety argument (B5)
    ///
    /// The caller has established, by [`Self::narrow_sound`], the invariant **I** on the arena
    /// and tape the loop reads, and the loop keeps it; every access is in bounds under I:
    /// - **I, arena:** `1 <= nodes <= 2^16`, `4 * nodes <= a.len()`, and every link half
    ///   (`prev` and `next`, both sides) of every node below `nodes` names a node below
    ///   `nodes`. The loop dereferences only node 0 and ids it read from link halves, so
    ///   every access is to node `id < nodes`, whose four `u32`s `a[4 * id..4 * id + 4]` are
    ///   in bounds; a link half is one of the two `u16`s of such an (aligned) `u32`. The loop
    ///   writes into link halves only 0 and ids it read from link halves, so I holds after
    ///   every write.
    /// - **I, tape:** `stop <= limit`, `limit + 32 <= v.len()`, and every node's word starts
    ///   at or below `limit` (`word & FLAT_MASK <= limit`). The inline join runs only when both
    ///   words are at most `INLINE` (16) bytes and the joined word ends at or below `limit`:
    ///   it reads 16 bytes at `pa, pb <= limit` (ending at most `limit + 16`), writes 16 bytes
    ///   at `p = stop` and at `p + m` (ending at most `limit + 16`), and leaves
    ///   `stop = p + m + n <= limit`. Its word starts at `p <= limit`. Every other join is the
    ///   safe `FlatSlice::put` ([`put_cold`]), whose word is one of its two inputs, 0, or
    ///   starts at its `stop` before the join, at most `limit`, and whose `stop` stays at most
    ///   `limit`. So the words the loop writes, and `stop`, keep I.
    /// - **Aliasing.** `a` and `v` are raw pointers taken from the two uniquely borrowed
    ///   slices `self.a` and `self.tape.v`, which are disjoint and are not touched again until
    ///   the loop is done; `put_cold` makes its slice from `v` for the length of one call.
    ///   The 16-byte tape copies are unaligned reads and writes.
    ///
    /// Malformed inputs keep their behaviour: an arena failing I never reaches this loop, and
    /// the loop panics where the general loop's `assert!(w > 0 && w <= left)` does
    /// ([`step_out_of_range`]).
    #[cfg(target_endian = "little")]
    #[inline(never)]
    fn eliminate_narrow(&mut self, remaining: &mut u32, steps: &mut usize) {
        // I, rechecked where it costs nothing (the rest is `narrow_sound`'s)
        assert!(L::STRIDE == 4 && L::BOTTOM == 1);
        let nodes = self.nodes as usize;
        assert!(nodes >= 1 && nodes <= NARROW_NODES && 4 * nodes <= self.a.len());
        let len = self.tape.v.len();
        let limit = self.tape.limit;
        let mut stop = self.tape.stop;
        let mut failed = self.tape.failed;
        assert!(limit + 32 <= len && stop <= limit);
        let (mut left, mut taken) = (*remaining, *steps);
        let a = NarrowArena(self.a.as_mut_ptr());
        let v = self.tape.v.as_mut_ptr();
        // SAFETY (every `unsafe` below): every id is node 0 or read from a link half, so
        // below `nodes` by I, as the safety argument says
        let mut x = unsafe { a.prev(0, 0) };
        let mut y = unsafe { a.prev(0, 1) };
        let (mut aw, mut bw) = unsafe { (a.width(x), a.width(y)) };
        let (mut wx, mut wy) = unsafe { (a.word(x), a.word(y)) };
        while left != 0 && !failed {
            let w = aw.min(bw);
            if w > left {
                // `w == 0 || w > left`: the general loop's assertion fails here; leave with
                // rows left and the tape whole, for the panic after the loop
                break;
            }
            left -= w;
            taken += 1;
            if x == y {
                unsafe {
                    let (px, py) = (a.prev(x, 0), a.prev(x, 1));
                    a.set_next(px, 0, 0);
                    a.set_next(py, 1, 0);
                    (x, y) = (px, py);
                    (aw, bw) = (a.width(x), a.width(y));
                    (wx, wy) = (a.word(x), a.word(y));
                }
                continue;
            }
            // `self.tape.put(wx, wy)`, its inline case here and the rest in `put_cold`
            let word = if wx == 0 {
                wy
            } else if wy == 0 {
                wx
            } else {
                let (m, n) = ((wx >> 19) as usize, (wy >> 19) as usize);
                let p = stop;
                let end = p + m + n;
                if m <= INLINE && n <= INLINE && end <= limit {
                    let (pa, pb) = ((wx & FLAT_MASK) as usize, (wy & FLAT_MASK) as usize);
                    // SAFETY: the tape bounds of the safety argument (`pa, pb <= limit` by I)
                    unsafe {
                        let u = std::ptr::read_unaligned(v.add(pa) as *const [u8; INLINE]);
                        let t = std::ptr::read_unaligned(v.add(pb) as *const [u8; INLINE]);
                        std::ptr::write_unaligned(v.add(p) as *mut [u8; INLINE], u);
                        std::ptr::write_unaligned(v.add(p + m) as *mut [u8; INLINE], t);
                    }
                    stop = end;
                    (((m + n) as u32) << 19) | (p as u32)
                } else {
                    // SAFETY: `v` and `len` are the uniquely borrowed tape's, unused meanwhile
                    let (word, s, f) = unsafe { put_cold(v, len, limit, stop, wx, wy) };
                    (stop, failed) = (s, f);
                    word
                }
            };
            if aw < bw {
                // `pop_tail(x, 0); insert(y, x, 0); set_width(y, bw - w)`
                unsafe {
                    let px = a.prev(x, 0);
                    a.set_next(px, 0, 0);
                    let ny = a.next(y, 0);
                    a.set_prev(x, 0, y);
                    a.set_next(x, 0, ny);
                    a.set_next(y, 0, x);
                    if ny != 0 {
                        a.set_prev(ny, 0, x);
                    }
                    a.set_width(x, aw);
                    a.set_word(x, word);
                    bw -= aw;
                    if ny == 0 {
                        // `x` went back to the tail of side 0
                        wx = word;
                    } else {
                        x = px;
                        (aw, wx) = (a.width(x), a.word(x));
                    }
                }
            } else if aw > bw {
                // `pop_tail(y, 1); insert(x, y, 1); set_width(x, aw - w)`
                unsafe {
                    let py = a.prev(y, 1);
                    a.set_next(py, 1, 0);
                    let nx = a.next(x, 1);
                    a.set_prev(y, 1, x);
                    a.set_next(y, 1, nx);
                    a.set_next(x, 1, y);
                    if nx != 0 {
                        a.set_prev(nx, 1, y);
                    }
                    a.set_width(y, bw);
                    a.set_word(y, word);
                    aw -= bw;
                    if nx == 0 {
                        wy = word;
                    } else {
                        y = py;
                        (bw, wy) = (a.width(y), a.word(y));
                    }
                }
            } else {
                // `pop_tail(x, 0); insert(y, x, 0); cut(y, 0); pop_tail(y, 1)`: `x` takes
                // `y`'s place on side 0, and `y` leaves both lists
                unsafe {
                    let px = a.prev(x, 0);
                    a.set_next(px, 0, 0);
                    let (py0, ny0) = (a.prev(y, 0), a.next(y, 0));
                    a.set_prev(x, 0, py0);
                    a.set_next(x, 0, ny0);
                    a.set_next(py0, 0, x);
                    if ny0 != 0 {
                        a.set_prev(ny0, 0, x);
                    }
                    let py1 = a.prev(y, 1);
                    a.set_next(py1, 1, 0);
                    a.set_width(x, aw);
                    a.set_word(x, word);
                    if ny0 == 0 {
                        wx = word;
                    } else {
                        x = px;
                        (aw, wx) = (a.width(x), a.word(x));
                    }
                    y = py1;
                    (bw, wy) = (a.width(y), a.word(y));
                }
            }
        }
        // the sentinel's tails and the tails' widths, held in registers until now
        unsafe {
            a.set_prev(0, 0, x);
            a.set_prev(0, 1, y);
            if x != 0 {
                a.set_width(x, aw);
            }
            if y != 0 {
                a.set_width(y, bw);
            }
        }
        // the loop ends with no rows left or a failed tape, unless a step was empty or too wide
        if left != 0 && !failed {
            step_out_of_range();
        }
        (self.tape.stop, self.tape.failed) = (stop, failed);
        (*remaining, *steps) = (left, taken);
    }
}
/// The `Narrow` arena behind a raw pointer: node `id` is the four `u32`s at `4 * id`, side
/// `side`'s links the `u16` halves of word `4 * id + side` (`prev` the low half, at the lower
/// address on a little-endian target), then the width and the word. Every method requires
/// `4 * id + 4 <= ` the arena's length, in `u32`s, and that nothing else accesses the arena
/// meanwhile.
#[cfg(target_endian = "little")]
#[derive(Clone, Copy)]
struct NarrowArena(*mut u32);

#[cfg(target_endian = "little")]
impl NarrowArena {
    #[inline(always)]
    unsafe fn half(self, id: u32, side: usize, high: usize) -> *mut u16 {
        (self.0.add(id as usize * 4 + side) as *mut u16).add(high)
    }
    #[inline(always)]
    unsafe fn prev(self, id: u32, side: usize) -> u32 {
        u32::from(*self.half(id, side, 0))
    }
    #[inline(always)]
    unsafe fn next(self, id: u32, side: usize) -> u32 {
        u32::from(*self.half(id, side, 1))
    }
    #[inline(always)]
    unsafe fn set_prev(self, id: u32, side: usize, to: u32) {
        *self.half(id, side, 0) = to as u16;
    }
    #[inline(always)]
    unsafe fn set_next(self, id: u32, side: usize, to: u32) {
        *self.half(id, side, 1) = to as u16;
    }
    #[inline(always)]
    unsafe fn width(self, id: u32) -> u32 {
        *self.0.add(id as usize * 4 + 2)
    }
    #[inline(always)]
    unsafe fn set_width(self, id: u32, w: u32) {
        *self.0.add(id as usize * 4 + 2) = w;
    }
    #[inline(always)]
    unsafe fn word(self, id: u32) -> u32 {
        *self.0.add(id as usize * 4 + 3)
    }
    #[inline(always)]
    unsafe fn set_word(self, id: u32, w: u32) {
        *self.0.add(id as usize * 4 + 3) = w;
    }
}

/// The general loop's step assertion, failed: a step wider than the rows left, or empty.
///
/// `eliminate_narrow` panics on exactly the eliminations the general loop's
/// `assert!(w > 0 && w <= left)` panics on, at the same step and with its message, but keeps
/// the panic out of its loop: the step whose assertion fails is not taken, and the loop
/// breaks with rows left and the tape whole, which the general loop's own exits (no rows
/// left, or a failed tape) never leave. The panic follows the loop.
#[cold]
#[inline(never)]
fn step_out_of_range() -> ! {
    panic!("assertion failed: w > 0 && w <= left")
}


/// `FlatSlice::put` on the tape `v[..len]` at `stop`, for the cases the inline join leaves
/// (a word longer than `INLINE`, or a tape too full for the inline copy's bounds): the
/// joined word, the new `stop`, and whether the tape failed. By value, so the caller's tape
/// state never has its address taken.
///
/// # Safety
///
/// `v[..len]` is a live, initialized byte slice that nothing else accesses during the call.
#[cold]
#[inline(never)]
unsafe fn put_cold(
    v: *mut u8,
    len: usize,
    limit: usize,
    stop: usize,
    x: u32,
    y: u32,
) -> (u32, usize, bool) {
    let mut tape = FlatSlice {
        v: std::slice::from_raw_parts_mut(v, len),
        limit,
        stop,
        failed: false,
    };
    let word = tape.put(x, y);
    (word, tape.stop, tape.failed)
}

