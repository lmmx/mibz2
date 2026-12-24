//! Two shrinking active orders. Only the earlier of two future
//! occurrences gets a record. This file also runs without the decoder.
#![forbid(unsafe_code)]

pub type Record = [u32; 4];
const U: usize = u16::MAX as usize;
pub const CERT: u32 = 32_768;
#[derive(Copy, Clone, Default, Debug, PartialEq, Eq)]
struct Item {
    a: u16, // previous A slot when active, next output when terminal
    b: u16, // previous B slot, don't care for a B terminal
    other: u16,
    width: u16,
    end: u32, // end of the other occurrence
    word: u32,
}
impl Item {
    #[inline(always)]
    fn pack(self) -> Record {
        [
            u32::from(self.a) | (u32::from(self.b) << 16),
            u32::from(self.other) | (u32::from(self.width) << 16),
            self.end,
            self.word,
        ]
    }
    #[inline(always)]
    fn read(r: Record) -> Self {
        let [ab, ow, end, word] = r;
        Self {
            a: ab as u16,
            b: (ab >> 16) as u16,
            other: ow as u16,
            width: (ow >> 16) as u16,
            end,
            word,
        }
    }
}
pub fn slots(s: usize) -> Option<usize> {
    (s <= (U - 3) / 5).then(|| 5 * s + 4)
}
#[derive(Default, Copy, Clone, Debug)]
pub struct Bill {
    pub initial: usize,
    pub steps: usize,
    pub top: usize,
    pub bottom: usize,
    pub same: usize,
    pub ties: usize,
    pub use_top: usize,
    pub final_count: usize,
    pub reverse_split: usize,
    pub adjacency: usize,
    pub domain_gaps: usize,
    pub image_gaps: usize,
    pub puts: usize,
    pub output_owner: usize,
}

pub struct State {
    x: u16,
    y: u16,
    pub first: u16,
    m: u32,
    n: u32,
    pub bill: Bill,
}

/// Header: s triples (from,to,width << 8 | byte) in domain order followed
/// by the s strip IDs in image order. Same contract as ordinary induction.
/// Indexing of slot names, not row endpoints, is 16 bit.
#[allow(clippy::too_many_arguments)]
pub fn acquire<const FORWARD: bool>(
    n: u32,
    m: u32,
    ns: usize,
    hdr: &[u32],
    slots_mem: &mut [Record],
    first: &[u32; 256],
    ret: &mut [u32; 257],
    atom: impl Fn(u8) -> u32,
) -> Option<State> {
    let cap = slots(ns)?;
    if m == 0 || m > n || n > 900_000 {
        return None;
    }
    let a = &mut slots_mem[..cap];
    a[0] = [0; 4];
    let (raw, ids) = hdr.split_at(3 * ns);
    let strips = raw.as_chunks::<3>().0;
    let (mut x, mut y) = (0u16, 0u16);
    let (mut at, mut rank, mut fb) = (0, 0, 0);
    let mut widest = 0;
    let mut gd = 0;
    let mut gi = 0;
    // The only temporary datum per strip is its A predecessor. Store
    // it at the strip's reserved A address until B order is available.
    for i in 0..=ns {
        let start = if i < ns { strips[i][0] } else { n };
        if at < start {
            while fb < 256 && first[fb] <= at {
                ret[fb] = rank;
                fb += 1;
            }
            while fb < 256 && first[fb] < start {
                ret[fb] = rank + (first[fb] - at);
                fb += 1;
            }
            let width = start - at;
            widest = widest.max(width);
            rank += width;
            let id = 2 * ns + 1 + gd;
            gd += 1;
            a[id] = Item {
                a: x,
                width: width as u16,
                end: rank,
                ..Item::default()
            }
            .pack();
            x = id as u16;
        }
        if i < ns {
            let w = strips[i][2] >> 8;
            widest = widest.max(w);
            a[i + 1][0] = u32::from(x);
            x = (i + 1) as u16;
            at = start + w;
        }
    }
    while fb <= 256 {
        ret[fb] = rank;
        fb += 1;
    }
    if rank != m {
        return None;
    }
    let roots = 3 * ns + 2;
    let gaps = 4 * ns + 3;
    at = 0;
    let bias = 2 * m;
    let mut output = 0u16;
    for j in 0..=ns {
        let i = if j < ns { ids[j] as usize } else { ns };
        let start = if j < ns { strips[i][1] } else { n };
        if at < start {
            let width = start - at;
            widest = widest.max(width);
            let target = (roots + gi) as u16;
            let id = gaps + gi;
            let adj = if FORWARD { target + 1 } else { output };
            a[id] = Item {
                a: adj,
                b: y,
                other: target,
                width: width as u16,
                end: bias,
                word: 0,
            }
            .pack();
            output = target;
            y = id as u16;
            gi += 1;
        }
        if j < ns {
            let [from, to, data] = strips[i];
            let w = data >> 8;
            let ax = i + 1;
            let by = ns + ax;
            let (owner, other) = if from >= to { (ax, by) } else { (by, ax) };
            a[owner] = Item {
                a: a[ax][0] as u16,
                b: y,
                other: other as u16,
                width: w as u16,
                end: bias + from.min(to) + w,
                word: atom(data as u8),
            }
            .pack();
            y = by as u16;
            at = to + w;
        }
    }
    if widest > CERT || gi == 0 || x == 0 || y == 0 {
        return None;
    }
    if FORWARD {
        a[gaps + gi - 1][0] &= 0xffff_0000;
        output = roots as u16;
    }
    Some(State {
        x,
        y,
        first: output,
        m,
        n,
        bill: Bill {
            initial: ns + gd + gi,
            domain_gaps: gd,
            image_gaps: gi,
            ..Bill::default()
        },
    })
}

/// Read a completed source slot. At the end of elimination its stored
/// opposite end is a genuine retained rank, even when the word is empty.
#[inline(always)]
pub fn final_slot(r: Record) -> (u16, u32, u32, u32) {
    let x = Item::read(r);
    (x.a, u32::from(x.width), x.end - u32::from(x.width), x.word)
}

/// The controls compare the matrix of contacts with an independent
/// permutation. The hot instance writes no such trace.
#[inline(never)]
pub fn run<const FORWARD: bool, const COUNT: bool>(
    state: &mut State,
    arena: &mut [Record],
    mut join: impl FnMut(u32, u32) -> Option<u32>,
) -> Option<()> {
    let State {
        x: mut i,
        y: mut j,
        m,
        n,
        ..
    } = *state;
    let bill = &mut state.bill;
    let bias = 2 * m;
    let mut boundary = bias + n;
    let mut steps = 0;
    let mut x = Item::read(arena[i as usize]);
    // A wins the address comparison on diagonals. The B address is
    // initialized memory but may hold unrelated bits until next used.
    let mut y = Item::read(arena[j as usize]);
    while boundary > bias {
        steps += 1;
        if x.end == boundary {
            if COUNT {
                bill.same += 1;
            }
            let w = u32::from(x.width);
            if w.wrapping_sub(1) >= boundary - bias {
                return None;
            }
            boundary -= w;
            i = x.a;
            j = x.b;
            x = Item::read(arena[i as usize]);
            y = Item::read(arena[j as usize]);
            continue;
        }
        let aw = x.width;
        let bw = y.width;
        let w = aw.min(bw);
        let delta = u32::from(w);
        if delta.wrapping_sub(1) >= boundary - bias {
            return None;
        }
        let word = join(x.word, y.word)?;
        let (u, v) = (y.end, x.end);
        let (mut top, bot) = (y.other, x.other);
        let mut pa = y.a;
        let mut pb = x.b;
        if COUNT {
            bill.puts += usize::from(x.word != 0 && y.word != 0);
            bill.use_top += usize::from(u >= v);
            bill.final_count += usize::from(u <= bias && v <= m);
            bill.reverse_split += usize::from(aw < bw && u <= bias);
            bill.output_owner += usize::from(u <= bias);
            bill.bottom += usize::from(aw < bw);
            bill.top += usize::from(aw > bw);
            bill.ties += usize::from(aw == bw);
            assert!(u < boundary && v < boundary);
            assert!(u >= m + delta && (u <= bias || u >= bias + delta));
            assert!(v >= delta && (v <= m || v >= bias + delta));
        }
        // Eliminate the overlap. A strict winner keeps both predecessor
        // addresses in registers, except for a forward output split.
        if aw < bw {
            if FORWARD && u <= bias {
                // Keep the old slot on the left, reachable from the next
                // prefix predecessor. The dead A front becomes its next.
                top = i;
                y.a = i;
            } else {
                pa = i;
                y.other = i;
            }
            y.width = bw - aw;
            y.end = u - delta;
        } else if aw > bw {
            pb = j;
            x.other = j;
            x.width = aw - bw;
            x.end = v - delta;
        }
        let (write, other) = if u >= v { (top, bot) } else { (bot, top) };
        let z = Item {
            a: pa,
            b: pb,
            width: w,
            other,
            end: u.min(v),
            word,
        };
        if COUNT {
            assert_ne!(write, 0);
            bill.adjacency += usize::from((aw <= bw && x.a == write) || (bw <= aw && y.b == write));
        }
        arena[write as usize] = z.pack();
        boundary -= delta;
        // A new event can be the next load. Do not hoist either above
        // the store, including on a proper equal-width meeting.
        if aw <= bw {
            i = x.a;
            x = Item::read(arena[i as usize]);
        }
        if bw <= aw {
            j = y.b;
            y = Item::read(arena[j as usize]);
        }
    }
    bill.steps = steps;
    if (i, j) != (0, 0) {
        return None;
    }
    if !FORWARD {
        let (mut p, mut next) = (state.first, 0u16);
        while p != 0 {
            let a = &mut arena[p as usize];
            let prev = a[0] as u16;
            a[0] = (a[0] & 0xffff_0000) | u32::from(next);
            next = p;
            p = prev;
        }
        state.first = next;
    }
    if COUNT {
        assert_eq!(steps, bill.same + bill.ties + bill.bottom + bill.top);
        assert_eq!(bill.initial, bill.final_count + bill.same + bill.ties);
        assert_eq!(bill.final_count, bill.image_gaps + bill.reverse_split);
    }
    Some(())
}
