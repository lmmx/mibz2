//! `eliminate_narrow`'s induction in safe Rust with every bound in a type: an arena of `N` nodes
//! and a tape of 2^18 or 2^19 bytes and 32 more. The last piece of each order is a value held
//! outside the arena (`blood-induction/rust/src/owned.rs`, which this generalises).
#![forbid(unsafe_code)]

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Link {
    pub prev: u16,
    pub next: u16,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Node {
    pub side: [Link; 2],
    pub width: u32,
    pub word: u32,
}

/// `N` is a power of two up to 2^16. An id is masked with `N - 1`: nothing at 2^16, and below it
/// what puts the index in bounds. No id reaches `N`, which the caller checks.
pub type Arena<const N: usize> = [Node; N];

struct Tail {
    id: u16,
    prev: u16,
    width: u32,
    word: u32,
}

const OFFSET: u32 = 0x7FFFF;
const ESCAPE: u32 = 8191;

/// The tape's bytes: a slice, or an array whose length puts every 19-bit offset in bounds.
pub trait Bytes {
    /// What an offset is masked with: nothing to do, or what makes its bound visible.
    const MASK: u32;
    fn all(&mut self) -> &mut [u8];
}
impl Bytes for [u8] {
    const MASK: u32 = u32::MAX;
    #[inline(always)]
    fn all(&mut self) -> &mut [u8] {
        self
    }
}
impl Bytes for [u8; 524320] {
    const MASK: u32 = OFFSET;
    #[inline(always)]
    fn all(&mut self) -> &mut [u8] {
        self
    }
}
impl Bytes for [u8; 262176] {
    const MASK: u32 = (1 << 18) - 1;
    #[inline(always)]
    fn all(&mut self) -> &mut [u8] {
        self
    }
}

pub struct Tape<'a, V: Bytes + ?Sized> {
    pub v: &'a mut V,
    pub stop: u32,
    pub limit: u32,
    pub failed: bool,
}

fn len_of(v: &[u8], word: u32) -> u32 {
    match word >> 19 {
        ESCAPE => {
            let at = (word & OFFSET) as usize;
            u32::from_le_bytes(v[at - 4..at].try_into().unwrap())
        }
        n => n,
    }
}

/// `len` bytes from `from` to `at`, 32 at a time, as `blood/tape.blood`'s
fn copy32(v: &mut [u8], at: usize, from: usize, len: usize) {
    let last = len.saturating_sub(32);
    let mut i = 0;
    while i < last {
        let u: [u8; 32] = v[from + i..from + i + 32].try_into().unwrap();
        v[at + i..at + i + 32].copy_from_slice(&u);
        i += 32;
    }
    let u: [u8; 32] = v[from + last..from + last + 32].try_into().unwrap();
    v[at + last..at + last + 32].copy_from_slice(&u);
}

impl<V: Bytes + ?Sized> Tape<'_, V> {
    #[inline(always)]
    fn join<const COPY: usize>(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let (m, n, p) = (x >> 19, y >> 19, self.stop);
        let end = p + m + n;
        if m as usize <= COPY && n as usize <= COPY && end <= self.limit {
            let (a, b) = ((x & OFFSET & V::MASK) as usize, (y & OFFSET & V::MASK) as usize);
            let (at, q) = ((p & V::MASK) as usize, (p + m & V::MASK) as usize);
            let v = self.v.all();
            let u: [u8; COPY] = v[a..a + COPY].try_into().unwrap();
            let t: [u8; COPY] = v[b..b + COPY].try_into().unwrap();
            v[at..at + COPY].copy_from_slice(&u);
            v[q..q + COPY].copy_from_slice(&t);
            self.stop = end;
            return (m + n) << 19 | p;
        }
        let (word, stop, failed) = join_long(self.v.all(), self.stop, self.limit, x, y);
        (self.stop, self.failed) = (stop, failed);
        word
    }
}

#[cold]
#[inline(never)]
fn join_long(v: &mut [u8], stop: u32, limit: u32, x: u32, y: u32) -> (u32, u32, bool) {
    let (m, n) = (len_of(v, x), len_of(v, y));
    let len = m + n;
    let prefix = if len >= ESCAPE { 4 } else { 0 };
    let p = stop + prefix;
    if p + len > limit {
        return (0, stop, true);
    }
    if prefix != 0 {
        v[stop as usize..p as usize].copy_from_slice(&len.to_le_bytes());
    }
    let (a, b) = ((x & OFFSET) as usize, (y & OFFSET) as usize);
    copy32(v, p as usize, a, m as usize);
    copy32(v, (p + m) as usize, b, n as usize);
    (len.min(ESCAPE) << 19 | p, p + len, false)
}

#[inline(always)]
fn take<const N: usize>(a: &Arena<N>, side: usize, id: u16) -> Tail {
    let n = &a[id as usize & (N - 1)];
    Tail { id, prev: n.side[side].prev, width: n.width, word: n.word }
}

#[inline(always)]
fn place<const N: usize>(a: &mut Arena<N>, side: usize, t: Tail, prev: u16, next: u16) {
    let n = &mut a[t.id as usize & (N - 1)];
    n.side[side] = Link { prev, next };
    (n.width, n.word) = (t.width, t.word);
    a[prev as usize & (N - 1)].side[side].next = t.id;
    a[next as usize & (N - 1)].side[side].prev = t.id;
}

fn restore<const N: usize>(a: &mut Arena<N>, side: usize, t: Tail) {
    if t.id == 0 {
        a[0].side[side] = Link { prev: 0, next: 0 };
    } else {
        let prev = t.prev;
        place(a, side, t, prev, 0);
    }
}

/// `[left, steps, stop, failed]`
#[inline(never)]
pub fn induce<const COPY: usize, const N: usize, V: Bytes + ?Sized>(a: &mut Arena<N>, tape: &mut Tape<'_, V>, rows: u32) -> [u32; 4] {
    let (mut left, mut steps) = (rows, 0);
    let mut x = take(a, 0, a[0].side[0].prev);
    let mut y = take(a, 1, a[0].side[1].prev);
    while left != 0 && !tape.failed {
        let w = x.width.min(y.width);
        if w.wrapping_sub(1) >= left {
            break;
        }
        left -= w;
        steps += 1;
        if x.id == y.id {
            (x, y) = (take(a, 0, x.prev), take(a, 1, y.prev));
            continue;
        }
        let word = tape.join::<COPY>(x.word, y.word);
        if x.width < y.width {
            y.width -= x.width;
            x.word = word;
            if x.prev != y.id {
                let (px, next) = (x.prev, a[y.id as usize & (N - 1)].side[0].next);
                place(a, 0, x, y.id, next);
                x = take(a, 0, px);
            }
        } else if x.width > y.width {
            x.width -= y.width;
            y.word = word;
            if y.prev != x.id {
                let (py, next) = (y.prev, a[x.id as usize & (N - 1)].side[1].next);
                place(a, 1, y, x.id, next);
                y = take(a, 1, py);
            }
        } else {
            x.word = word;
            let over = a[y.id as usize & (N - 1)].side[0];
            if x.prev == y.id {
                x.prev = over.prev;
                let n = &mut a[x.id as usize & (N - 1)];
                (n.width, n.word) = (x.width, word);
            } else {
                let px = x.prev;
                place(a, 0, x, over.prev, over.next);
                x = take(a, 0, px);
            }
            y = take(a, 1, y.prev);
        }
    }
    restore(a, 0, x);
    restore(a, 1, y);
    [left, steps, tape.stop, u32::from(tape.failed)]
}
