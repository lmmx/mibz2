//! The decoder for #4020's minimum prefix groups, from run records and origPtr to the pre-RLE1 bytes.
//!
//! Notation follows run-text-fold's METHODS.md §O and §P. A *cell* is an interval of rows. A *contact* is
//! the intersection of one maximal L run with one cell: L rows `[s, s + w)`, their LF images `[t, t + w)`,
//! letter `c`. A cell's *label* is its predicted letter; its contacts of that letter map in order onto one
//! F interval inside one other cell, its *link*. After a least-mass link is cut on every cycle the links
//! form a forest. Every row that is not a live prediction (and origPtr itself) is a *terminal*. Terminal
//! F rows get dense ids in F order (a rank over a bitmap); the tour makes one visit per dense id.
//!
//! The ordered queue: cells are processed from sources to sinks. A cell's F interval is covered, in F
//! order, by its parents' outgoing spans and by gaps, which are its own *origins*. Zipping the queue
//! against the cell's contacts in L order either passes units on (a live contact: a new outgoing span)
//! or ends them (a terminal contact: the unit at L row `s + e` is the next visit of the terminal whose
//! F row is `t + e`, and it must first spell `d = height(origin) - height(cell)` letters of its origin's
//! book, reversed).
#![forbid(unsafe_code)]

use crate::lift::Lift;
use std::time::Instant;

const NIL: u32 = u32::MAX;
/// The tag on a ruler's `next`
const TAG: u32 = 1 << 31;
const NEXT_MASK: u32 = (1 << 20) - 1;
/// Lanes walking at once, and rulers per lane
pub const LANES: usize = 8;
const RULERS_PER_LANE: usize = 4;
/// Slack after the book and every lane buffer for fixed 16-byte copies
const SLACK: usize = 32;

#[derive(Clone, Copy, Default)]
struct Contact {
    s: u32,
    t: u32,
    w: u32,
    c: u8,
}

#[derive(Clone, Copy)]
struct Span {
    u: u32,
    v: u32,
    lo: u32,
    hi: u32,
}

#[derive(Clone, Copy)]
struct Item {
    /// dense id of the first origin
    x: u32,
    len: u32,
    /// origin cell
    o: u32,
}

#[derive(Clone, Copy, Default)]
struct Segment {
    lane: u32,
    at: u32,
    len: u32,
    end: u32,
}

/// Counts of one block
#[derive(Clone, Copy, Default, Debug)]
pub struct Counts {
    pub runs: u64,
    pub cells: u64,
    pub contacts: u64,
    pub live_cells: u64,
    pub cycles_cut: u64,
    pub terminals: u64,
    pub terminal_pieces: u64,
    pub queue_units: u64,
    pub items_moved: u64,
    pub parts: u64,
    pub book: u64,
    pub long: u64,
    pub max_d: u64,
    pub scratch_bytes: u64,
}

/// Nanoseconds of each phase, summed over calls
#[derive(Clone, Copy, Default, Debug)]
pub struct Phases {
    pub lift: u64,
    pub contacts: u64,
    pub forest: u64,
    pub bitmap: u64,
    pub queue: u64,
    pub book: u64,
    pub words: u64,
    pub emit: u64,
    pub copy: u64,
}

#[derive(Default)]
pub struct Pg {
    pub lift: Lift,
    con: Vec<Contact>,
    coff: Vec<u32>,
    link: Vec<u32>,
    mass: Vec<u32>,
    lo_img: Vec<u32>,
    hi_img: Vec<u32>,
    state: Vec<u8>,
    path: Vec<u32>,
    degree: Vec<u32>,
    order: Vec<u32>,
    height: Vec<u32>,
    by_u: Vec<u32>,
    pstart: Vec<u32>,
    srange: Vec<(u32, u32)>,
    spans: Vec<Span>,
    items: Vec<Item>,
    bits: Vec<u64>,
    pre: Vec<u32>,
    next: Vec<u32>,
    wo: Vec<u32>,
    wd: Vec<u32>,
    word: Vec<u64>,
    maxd: Vec<u32>,
    bookend: Vec<u32>,
    book: Vec<u8>,
    lanes: Vec<Vec<u8>>,
    segs: Vec<Segment>,
    seg_of: Vec<u32>,
    rulers: Vec<u32>,
    pub counts: Counts,
    pub phases: Phases,
    pub instrument: bool,
}

#[inline]
fn rank(bits: &[u64], pre: &[u32], x: u32) -> u32 {
    let w = (x >> 6) as usize;
    let b = x & 63;
    pre[w] + (bits[w] & ((1u64 << b) - 1)).count_ones()
}

impl Pg {
    fn lap(&self, t: &mut Instant) -> u64 {
        if !self.instrument {
            return 0;
        }
        let now = Instant::now();
        let d = now.duration_since(*t).as_nanos() as u64;
        *t = now;
        d
    }

    /// Invert one block: `r` its run records, `n` rows, `p` origPtr. Writes n pre-RLE1 bytes to `out`.
    /// `lanes`: 0 for the single walk straight into `out`, otherwise the laned walk with its copy.
    pub fn invert(&mut self, r: &[u16], n: u32, p: u32, penalty: u32, lanes: bool, out: &mut Vec<u8>) {
        assert!(p < n && n < (1 << 20));
        let mut clock = Instant::now();
        let mut c = Counts::default();
        // cells and their labels
        self.lift.build_min(r, n, penalty);
        let (cuts, labels) = self.lift.boundaries();
        let g = labels.len();
        c.cells = g as u64;
        let dt = self.lap(&mut clock);
        self.phases.lift += dt;

        // contacts, in L order and so grouped by cell
        let mut start = [0u32; 257];
        {
            let mut i = 0;
            while i < r.len() {
                start[(r[i] >> 8) as usize + 1] += (r[i] & 255) as u32;
                i += 1;
            }
            for a in 0..256 {
                start[a + 1] += start[a];
            }
        }
        self.con.clear();
        self.coff.clear();
        self.coff.push(0);
        let mut cell = 0usize;
        let mut x = 0u32;
        let mut i = 0;
        let mut pimg = NIL;
        while i < r.len() {
            let byte = (r[i] >> 8) as usize;
            let s0 = x;
            while i < r.len() && (r[i] >> 8) as usize == byte {
                x += (r[i] & 255) as u32;
                i += 1;
            }
            c.runs += 1;
            let mut s = s0;
            let mut t = start[byte];
            start[byte] += x - s0;
            if (s0..x).contains(&p) {
                pimg = t + (p - s0);
            }
            while s < x {
                while cuts[cell + 1] <= s {
                    cell += 1;
                    self.coff.push(self.con.len() as u32);
                }
                let w = (x - s).min(cuts[cell + 1] - s);
                self.con.push(Contact { s, t, w, c: byte as u8 });
                s += w;
                t += w;
            }
        }
        while self.coff.len() < g + 1 {
            self.coff.push(self.con.len() as u32);
        }
        c.contacts = self.con.len() as u64;
        let dt = self.lap(&mut clock);
        self.phases.contacts += dt;

        // links, mass and the live image of each cell
        self.link.clear();
        self.link.resize(g, NIL);
        self.mass.clear();
        self.mass.resize(g, 0);
        self.lo_img.clear();
        self.lo_img.resize(g, 0);
        self.hi_img.clear();
        self.hi_img.resize(g, 0);
        for j in 0..g {
            let a = labels[j];
            let (mut u, mut v, mut m) = (NIL, 0u32, 0u32);
            for k in self.coff[j] as usize..self.coff[j + 1] as usize {
                let q = self.con[k];
                if q.c != a {
                    continue;
                }
                if u == NIL {
                    u = q.t;
                    v = q.t;
                }
                assert_eq!(q.t, v, "one destination interval");
                v += q.w;
                m += q.w - u32::from((q.s..q.s + q.w).contains(&p));
            }
            if m > 0 {
                let dest = cuts.partition_point(|&z| z <= u) - 1;
                assert!(v <= cuts[dest + 1]);
                self.link[j] = dest as u32;
                self.mass[j] = m;
                self.lo_img[j] = u;
                self.hi_img[j] = v;
            }
        }
        // cut a least-mass link on every cycle
        self.state.clear();
        self.state.resize(g, 0);
        for j0 in 0..g {
            if self.state[j0] != 0 {
                continue;
            }
            self.path.clear();
            let mut j = j0 as u32;
            while j != NIL && self.state[j as usize] == 0 {
                self.state[j as usize] = 1;
                self.path.push(j);
                j = self.link[j as usize];
            }
            if j != NIL && self.state[j as usize] == 1 {
                let at = self.path.iter().position(|&z| z == j).unwrap();
                let cut = *self.path[at..]
                    .iter()
                    .min_by_key(|&&z| (self.mass[z as usize], z))
                    .unwrap();
                self.link[cut as usize] = NIL;
                c.cycles_cut += 1;
            }
            for &z in &self.path {
                self.state[z as usize] = 2;
            }
        }
        // sources to sinks, and heights
        self.degree.clear();
        self.degree.resize(g, 0);
        for j in 0..g {
            let l = self.link[j];
            if l != NIL {
                self.degree[l as usize] += 1;
                c.live_cells += 1;
            }
        }
        self.order.clear();
        for j in 0..g {
            if self.degree[j] == 0 {
                self.order.push(j as u32);
            }
        }
        let mut h = 0;
        while h < self.order.len() {
            let l = self.link[self.order[h] as usize];
            if l != NIL {
                self.degree[l as usize] -= 1;
                if self.degree[l as usize] == 0 {
                    self.order.push(l);
                }
            }
            h += 1;
        }
        assert_eq!(self.order.len(), g, "a forest");
        self.height.clear();
        self.height.resize(g, 0);
        for &j in self.order.iter().rev() {
            let l = self.link[j as usize];
            if l != NIL {
                self.height[j as usize] = self.height[l as usize] + 1;
            }
        }
        // parents of each cell, in F order of their images
        self.by_u.clear();
        for j in 0..g {
            if self.link[j] != NIL {
                self.by_u.push(j as u32);
            }
        }
        {
            let lo = &self.lo_img;
            self.by_u.sort_unstable_by_key(|&j| lo[j as usize]);
        }
        self.pstart.clear();
        self.pstart.resize(g + 1, 0);
        for &j in &self.by_u {
            self.pstart[self.link[j as usize] as usize + 1] += 1;
        }
        for j in 0..g {
            self.pstart[j + 1] += self.pstart[j];
        }
        let dt = self.lap(&mut clock);
        self.phases.forest += dt;

        // terminal F rows (not covered by a live image, and origPtr's image): their dense ids
        let words = (n as usize >> 6) + 1;
        self.bits.clear();
        self.bits.resize(words, !0u64);
        for &j in &self.by_u {
            let (u, v) = (self.lo_img[j as usize], self.hi_img[j as usize]);
            clear_bits(&mut self.bits, u, v);
        }
        if pimg != NIL {
            self.bits[(pimg >> 6) as usize] |= 1 << (pimg & 63);
        }
        // rows past n are not rows
        let tail = n & 63;
        let last = (n >> 6) as usize;
        self.bits[last] &= (1u64 << tail) - 1;
        self.pre.clear();
        self.pre.resize(words + 1, 0);
        for w in 0..words {
            self.pre[w + 1] = self.pre[w] + self.bits[w].count_ones();
        }
        let total = self.pre[words];
        c.terminals = total as u64;
        let dt = self.lap(&mut clock);
        self.phases.bitmap += dt;

        // the ordered queue
        self.next.clear();
        self.next.resize(total as usize, NIL);
        self.wo.clear();
        self.wo.resize(total as usize, NIL);
        self.wd.clear();
        self.wd.resize(total as usize, 0);
        self.maxd.clear();
        self.maxd.resize(g, 0);
        self.srange.clear();
        self.srange.resize(g, (0, 0));
        self.spans.clear();
        self.items.clear();
        let mut first = NIL;
        for oi in 0..g {
            let j = self.order[oi] as usize;
            let (a, b) = (cuts[j], cuts[j + 1]);
            let hj = self.height[j];
            let label = labels[j];
            let live_cell = self.link[j] != NIL;
            // the queue: parents' spans in F order with own origins in the gaps
            let mut qpar = self.pstart[j] as usize;
            let qpar_end = self.pstart[j + 1] as usize;
            let mut qspan = 0usize;
            let mut qspan_end = 0usize;
            let mut qitem = 0usize;
            let mut qitem_end = 0usize;
            let mut cursor = a; // F row the queue has reached outside spans
            // the current partial item
            let (mut ix, mut ilen, mut io) = (0u32, 0u32, 0u32);
            let s_lo = self.spans.len() as u32;
            for k in self.coff[j] as usize..self.coff[j + 1] as usize {
                let q = self.con[k];
                let (mut s, mut t, mut w) = (q.s, q.t, q.w);
                while w > 0 {
                    let size = if s < p && p < s + w {
                        p - s
                    } else if s == p {
                        1
                    } else {
                        w
                    };
                    let live = live_cell && q.c == label && s != p;
                    let dt0 = if live { 0 } else { rank(&self.bits, &self.pre, t) };
                    if s == p {
                        // the walk starts at the unit consumed here
                        first = NIL - 1;
                    }
                    let ilo = self.items.len() as u32;
                    let mut e = 0u32;
                    c.terminal_pieces += u64::from(!live);
                    while e < size {
                        if ilen == 0 {
                            // pull the next item from the queue
                            if qitem < qitem_end {
                                let it = self.items[qitem];
                                qitem += 1;
                                ix = it.x;
                                ilen = it.len;
                                io = it.o;
                            } else if qspan < qspan_end {
                                let sp = self.spans[qspan];
                                if cursor < sp.u {
                                    ix = rank(&self.bits, &self.pre, cursor);
                                    ilen = sp.u - cursor;
                                    io = j as u32;
                                    cursor = sp.u;
                                } else {
                                    qspan += 1;
                                    qitem = sp.lo as usize;
                                    qitem_end = sp.hi as usize;
                                    cursor = sp.v;
                                    continue;
                                }
                            } else if qpar < qpar_end {
                                let par = self.by_u[qpar] as usize;
                                qpar += 1;
                                let (lo, hi) = self.srange[par];
                                qspan = lo as usize;
                                qspan_end = hi as usize;
                                continue;
                            } else {
                                assert!(cursor < b, "queue covers the cell");
                                ix = rank(&self.bits, &self.pre, cursor);
                                ilen = b - cursor;
                                io = j as u32;
                                cursor = b;
                            }
                            c.items_moved += 1;
                        }
                        let m = ilen.min(size - e);
                        if live {
                            self.items.push(Item { x: ix, len: m, o: io });
                        } else {
                            let d = self.height[io as usize] - hj;
                            if first == NIL - 1 {
                                first = ix;
                            }
                            let base = (dt0 + e) as usize;
                            for z in 0..m as usize {
                                self.next[base + z] = ix + z as u32 | u32::from(q.c) << 20;
                                self.wo[(ix as usize) + z] = io;
                                self.wd[(ix as usize) + z] = d;
                            }
                            let md = &mut self.maxd[io as usize];
                            *md = (*md).max(d);
                            c.parts += 1;
                        }
                        ix += m;
                        ilen -= m;
                        e += m;
                    }
                    c.queue_units += u64::from(size);
                    if live {
                        let ihi = self.items.len() as u32;
                        self.spans.push(Span { u: t, v: t + size, lo: ilo, hi: ihi });
                    }
                    s += size;
                    t += size;
                    w -= size;
                }
            }
            assert_eq!(ilen, 0, "queue consumed");
            assert!(qitem == qitem_end && qspan == qspan_end && qpar == qpar_end);
            self.srange[j] = (s_lo, self.spans.len() as u32);
        }
        assert!(first < NIL - 1);
        let dt = self.lap(&mut clock);
        self.phases.queue += dt;

        // the book: each origin's path letters, reversed, as long as its longest request
        self.book.clear();
        self.bookend.clear();
        self.bookend.resize(g, 0);
        for o in 0..g {
            let d = self.maxd[o];
            if d > 0 {
                let at = self.book.len();
                let mut z = o as u32;
                for _ in 0..d {
                    self.book.push(labels[z as usize]);
                    z = self.link[z as usize];
                }
                self.book[at..].reverse();
                c.max_d = c.max_d.max(u64::from(d));
            }
            self.bookend[o] = self.book.len() as u32;
        }
        c.book = self.book.len() as u64;
        self.book.resize(self.book.len() + SLACK, 0);
        let dt = self.lap(&mut clock);
        self.phases.book += dt;

        self.word.clear();
        self.word.resize(total as usize, 0);
        for y in 0..total as usize {
            let d = self.wd[y];
            let start = self.bookend[self.wo[y] as usize] - d;
            self.word[y] = u64::from(start) << 32 | u64::from(d);
            c.long += u64::from(d > 16);
        }
        let dt = self.lap(&mut clock);
        self.phases.words += dt;

        // the walk
        out.clear();
        if lanes {
            self.walk_lanes(first, total, n as usize, c.max_d as usize, out);
        } else {
            out.resize(n as usize + c.max_d as usize + SLACK + 1, 0);
            let mut y = first as usize;
            let mut at = 0usize;
            while at < n as usize {
                let nx = self.next[y];
                let wd = self.word[y];
                let (st, len) = ((wd >> 32) as usize, (wd & 0xffff_ffff) as usize);
                copy_word(&self.book, st, len, out, at);
                at += len;
                out[at] = (nx >> 20) as u8;
                at += 1;
                y = (nx & NEXT_MASK) as usize;
            }
            out.truncate(n as usize);
        }
        let dt = self.lap(&mut clock);
        self.phases.emit += dt;

        c.scratch_bytes = (self.con.capacity() * 16
            + self.items.capacity() * 12
            + self.spans.capacity() * 16
            + (self.next.capacity() + self.wo.capacity() + self.wd.capacity()) * 4
            + self.word.capacity() * 8
            + self.book.capacity()
            + self.bits.capacity() * 8
            + self.pre.capacity() * 4
            + self.lanes.iter().map(|l| l.capacity()).sum::<usize>()
            + self.lift_bytes(g)) as u64;
        self.counts = c;
    }

    fn lift_bytes(&self, g: usize) -> usize {
        // per-cell vectors of this module
        g * (4 * 9 + 8 + 1)
    }

    /// Eight lanes from rulers spread over the dense ids; segments to scratch, then one ordered copy
    fn walk_lanes(&mut self, first: u32, total: u32, n: usize, maxd: usize, out: &mut Vec<u8>) {
        let nr = (LANES * RULERS_PER_LANE).min(total as usize);
        self.rulers.clear();
        self.rulers.push(first);
        for k in 1..nr {
            let r = (k as u64 * u64::from(total) / nr as u64) as u32;
            if r != first {
                self.rulers.push(r);
            }
        }
        self.rulers.sort_unstable();
        self.rulers.dedup();
        for &r in &self.rulers {
            self.next[r as usize] |= TAG;
        }
        if self.lanes.len() < LANES {
            self.lanes.resize_with(LANES, Vec::new);
        }
        // each lane can hold the whole block: its pages are touched only as it writes
        let room = n + maxd + SLACK + 1;
        for l in self.lanes.iter_mut() {
            if l.len() < room {
                l.resize(room, 0);
            }
        }
        let mut pos = [0usize; LANES];
        self.segs.clear();
        self.seg_of.clear();
        self.seg_of.resize(self.rulers.len(), NIL);
        let mut cur = [0u32; LANES];
        let mut seg = [NIL; LANES];
        let mut taken = 0usize;
        let mut active = 0usize;
        // each lane starts on a ruler; a lane that meets a tagged row ends its segment
        for l in 0..LANES {
            if taken < self.rulers.len() {
                let r = self.rulers[taken];
                self.seg_of[taken] = self.segs.len() as u32;
                self.segs.push(Segment { lane: l as u32, at: pos[l] as u32, len: 0, end: NIL });
                seg[l] = self.segs.len() as u32 - 1;
                cur[l] = r;
                taken += 1;
                active += 1;
            }
        }
        // guard: at most n bytes in all
        let mut written = 0usize;
        let mut first_step = [true; LANES];
        while active > 0 {
            for l in 0..LANES {
                if seg[l] == NIL {
                    continue;
                }
                let y = cur[l] as usize;
                let nx = self.next[y];
                if nx & TAG != 0 && !first_step[l] {
                    // segment ends at a ruler
                    let s = &mut self.segs[seg[l] as usize];
                    s.len = pos[l] as u32 - s.at;
                    s.end = y as u32;
                    if taken < self.rulers.len() {
                        let r = self.rulers[taken];
                        self.seg_of[taken] = self.segs.len() as u32;
                        self.segs.push(Segment { lane: l as u32, at: pos[l] as u32, len: 0, end: NIL });
                        seg[l] = self.segs.len() as u32 - 1;
                        cur[l] = r;
                        taken += 1;
                        first_step[l] = true;
                    } else {
                        seg[l] = NIL;
                        active -= 1;
                    }
                    continue;
                }
                first_step[l] = false;
                let wd = self.word[y];
                let (st, len) = ((wd >> 32) as usize, (wd & 0xffff_ffff) as usize);
                let buf = &mut self.lanes[l];
                let at = pos[l];
                copy_word(&self.book, st, len, buf, at);
                buf[at + len] = (nx >> 20) as u8;
                pos[l] = at + len + 1;
                written += len + 1;
                cur[l] = nx & NEXT_MASK;
                assert!(written <= n + LANES * RULERS_PER_LANE * (maxd + 1) + 64, "bounded walk");
            }
        }
        for &r in &self.rulers {
            self.next[r as usize] &= !TAG;
        }
        let mut clock = Instant::now();
        // join in order from the first ruler
        out.resize(n + SLACK, 0);
        let mut at = 0usize;
        let mut r = first;
        while at < n {
            let ri = self.rulers.binary_search(&r).unwrap();
            let s = self.segs[self.seg_of[ri] as usize];
            let take = (s.len as usize).min(n - at);
            out[at..at + take].copy_from_slice(&self.lanes[s.lane as usize][s.at as usize..s.at as usize + take]);
            at += take;
            r = s.end;
        }
        out.truncate(n);
        if self.instrument {
            self.phases.copy += clock.elapsed().as_nanos() as u64;
            clock = Instant::now();
            let _ = clock;
        }
    }
}

fn clear_bits(bits: &mut [u64], u: u32, v: u32) {
    if u >= v {
        return;
    }
    let (wu, wv) = ((u >> 6) as usize, ((v - 1) >> 6) as usize);
    let lo = !0u64 << (u & 63);
    let hi = !0u64 >> (63 - ((v - 1) & 63));
    if wu == wv {
        bits[wu] &= !(lo & hi);
    } else {
        bits[wu] &= !lo;
        for w in &mut bits[wu + 1..wv] {
            *w = 0;
        }
        bits[wv] &= !hi;
    }
}

#[inline]
fn copy_word(book: &[u8], st: usize, len: usize, out: &mut [u8], at: usize) {
    if len <= 16 {
        out[at..at + 16].copy_from_slice(&book[st..st + 16]);
    } else {
        out[at..at + len].copy_from_slice(&book[st..st + len]);
    }
}
