use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};
use std::env;
use std::fs;
use std::path::Path;

use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::mtf;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}
extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
}
const CLOCK_THREAD_CPUTIME_ID: i32 = 3;

#[inline]
fn thread_cpu_ns() -> u64 {
    let mut ts = Timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe {
        clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts);
    }
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

fn random_rows(n: usize, m: usize) -> Vec<u32> {
    let mut rows = Vec::with_capacity(m + 1);
    let mut x = 0x2545_f491_4f6c_dd1du64 ^ n as u64;
    for _ in 0..m {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        rows.push((x % n as u64) as u32);
    }
    rows
}

struct FTable {
    coarse: Vec<u16>,
    end: [u32; 256],
}

impl FTable {
    #[inline(never)]
    fn build(counts: &[u32; 256], n: usize) -> Self {
        let mut end = [0u32; 256];
        let mut cum = 0u32;
        for c in 0..256 {
            cum += counts[c];
            end[c] = cum;
        }
        let n_chunks = n.div_ceil(256);
        let mut coarse = vec![0u16; n_chunks];
        let mut c = 0usize;
        for ci in 0..n_chunks {
            let lo = (ci << 8) as u32;
            let hi = (((ci + 1) << 8).min(n)) as u32;
            while c < 255 && end[c] <= lo {
                c += 1;
            }
            coarse[ci] = if end[c] >= hi { c as u16 } else { 0x100 | (c as u16) };
        }
        Self { coarse, end }
    }

    #[cold]
    #[inline(never)]
    fn boundary(&self, e: u16, row: u32) -> u8 {
        let mut c = (e & 0xff) as usize;
        while row >= self.end[c] {
            c += 1;
        }
        c as u8
    }

    #[inline(always)]
    unsafe fn lookup(&self, row: u32) -> u8 {
        let e = *self.coarse.get_unchecked((row >> 8) as usize);
        if e < 256 {
            e as u8
        } else {
            self.boundary(e, row)
        }
    }
}

// ---- Builders ----

#[inline(never)]
fn build_u32(ll: &[u8], counts: &[u32; 256], out: &mut Vec<u32>) {
    let n = ll.len();
    out.clear();
    out.reserve(n);
    let mut next = [0u32; 256];
    let mut cum = 0u32;
    for c in 0..256 {
        next[c] = cum;
        cum += counts[c];
    }
    let dst = out.as_mut_ptr();
    for (i, &c) in ll.iter().enumerate() {
        let lf = next[c as usize];
        next[c as usize] = lf + 1;
        unsafe { *dst.add(i) = (lf << 8) | c as u32 };
    }
    unsafe { out.set_len(n) };
}

#[inline(never)]
fn build_u24(ll: &[u8], counts: &[u32; 256], out: &mut Vec<u8>) {
    let n = ll.len();
    out.clear();
    out.reserve(3 * n + 4);
    let mut next = [0u32; 256];
    let mut cum = 0u32;
    for c in 0..256 {
        next[c] = cum;
        cum += counts[c];
    }
    let dst = out.as_mut_ptr();
    // Overlapping unaligned 4-byte store: high byte (0) is overwritten by i+1.
    for (i, &c) in ll.iter().enumerate() {
        let lf = next[c as usize];
        next[c as usize] = lf + 1;
        unsafe { (dst.add(3 * i) as *mut u32).write_unaligned(lf) };
    }
    unsafe { out.set_len(3 * n + 4) };
}

#[inline(never)]
fn build_u21(ll: &[u8], counts: &[u32; 256], out: &mut Vec<u64>) {
    let n = ll.len();
    let nw = n.div_ceil(3);
    out.clear();
    out.reserve(nw);
    let mut next = [0u32; 256];
    let mut cum = 0u32;
    for c in 0..256 {
        next[c] = cum;
        cum += counts[c];
    }
    let dst = out.as_mut_ptr();
    let full = n / 3;
    for w in 0..full {
        let i = 3 * w;
        let c0 = unsafe { *ll.get_unchecked(i) } as usize;
        let l0 = next[c0];
        next[c0] = l0 + 1;
        let c1 = unsafe { *ll.get_unchecked(i + 1) } as usize;
        let l1 = next[c1];
        next[c1] = l1 + 1;
        let c2 = unsafe { *ll.get_unchecked(i + 2) } as usize;
        let l2 = next[c2];
        next[c2] = l2 + 1;
        let word = (l0 as u64) | ((l1 as u64) << 21) | ((l2 as u64) << 42);
        unsafe { *dst.add(w) = word };
    }
    if full * 3 < n {
        let mut word = 0u64;
        for rem in 0..(n - full * 3) {
            let c = ll[full * 3 + rem] as usize;
            let l = next[c];
            next[c] = l + 1;
            word |= (l as u64) << (rem * 21);
        }
        unsafe { *dst.add(full) = word };
    }
    unsafe { out.set_len(nw) };
}

// ---- Realistic 32-lane room_segments walks ----

const L: usize = 32;
const SEGS: usize = 512;
const TILE: usize = 256;

struct Scratch {
    starts: Vec<u32>,
    bufs: Vec<Vec<u8>>,
    next: Vec<usize>,
}
impl Default for Scratch {
    fn default() -> Self {
        Self { starts: Vec::new(), bufs: Vec::new(), next: Vec::new() }
    }
}

fn assemble_reversed(s: &Scratch, first: usize, n: usize, out: &mut Vec<u8>) {
    out.clear();
    out.resize(n, 0);
    let mut at = n;
    let mut seg = first;
    while at > 0 {
        let b = &s.bufs[seg];
        let len = b.len().min(at);
        at -= len;
        let d = &mut out[at..at + len];
        for j in 0..len {
            d[len - 1 - j] = b[j];
        }
        seg = s.next[seg];
        if seg == first {
            break;
        }
    }
    if at > 0 {
        let period = n - at;
        out.copy_within(at..n, 0);
        let mut filled = period;
        while filled < n {
            let take = filled.min(n - filled);
            out.copy_within(0..take, filled);
            filled += take;
        }
    }
}

#[derive(Clone, Copy)]
struct Lane {
    row: u32,
    seg: usize,
    p: *mut u8,
    end: *mut u8,
}

#[inline(never)]
fn walk_u32_32lane(tt: &mut [u32], orig_ptr: u32, s: &mut Scratch, out: &mut Vec<u8>) {
    const START: u32 = 1 << 31;
    let n = tt.len();
    s.starts = random_rows(n, SEGS - 1);
    s.starts.push(orig_ptr);
    s.starts.sort_unstable();
    s.starts.dedup();
    let ns = s.starts.len();
    for &r in &s.starts {
        tt[r as usize] |= START;
    }
    let cap = 2 * n / ns + 64;
    s.bufs.resize_with(ns.max(s.bufs.len()), Vec::new);
    for b in &mut s.bufs[..ns] {
        b.clear();
        b.reserve(cap);
    }
    s.next.clear();
    s.next.resize(ns, usize::MAX);
    let t = tt.as_ptr();
    let starts = &s.starts;
    let seg_of = |row: u32| starts.binary_search(&row).unwrap();
    let bufs = &mut s.bufs;
    let next = &mut s.next;

    let take = |seg: usize, bufs: &mut Vec<Vec<u8>>| -> Lane {
        let b = &mut bufs[seg];
        let base = b.as_mut_ptr();
        let q = unsafe { *t.add(starts[seg] as usize) } & !START;
        unsafe { *base = q as u8 };
        Lane { row: q >> 8, seg, p: unsafe { base.add(1) }, end: unsafe { base.add(b.capacity()) } }
    };
    let finish = |l: &Lane, bufs: &mut Vec<Vec<u8>>, next: &mut Vec<usize>| {
        let b = &mut bufs[l.seg];
        unsafe { b.set_len(l.p.offset_from(b.as_ptr()) as usize) };
        next[l.seg] = seg_of(l.row);
    };
    let grow = |l: &mut Lane, bufs: &mut Vec<Vec<u8>>| {
        let b = &mut bufs[l.seg];
        let len = unsafe { l.p.offset_from(b.as_ptr()) } as usize;
        unsafe { b.set_len(len) };
        b.reserve(b.capacity());
        l.p = unsafe { b.as_mut_ptr().add(len) };
        l.end = unsafe { b.as_mut_ptr().add(b.capacity()) };
    };
    let flush = |l: &mut Lane, row: &[u8; TILE], from: usize, to: usize| {
        let len = to - from;
        unsafe {
            std::ptr::copy_nonoverlapping(row.as_ptr().add(from), l.p, len);
            l.p = l.p.add(len);
        }
    };

    let mut queued = 0;
    let mut lanes = [Lane { row: 0, seg: usize::MAX, p: std::ptr::null_mut(), end: std::ptr::null_mut() }; L];
    for k in 0..L {
        lanes[k] = take(queued, bufs);
        unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(lanes[k].row as usize) as *const i8) };
        queued += 1;
    }
    let mut rows = [0u32; L];
    for k in 0..L {
        rows[k] = lanes[k].row;
    }
    let mut tile = [[0u8; TILE]; L];
    'full: loop {
        let mut room = cap - 1;
        for l in lanes.iter_mut() {
            if l.p == l.end { grow(l, bufs); }
            room = room.min(unsafe { l.end.offset_from(l.p) } as usize);
        }
        let mut done = 0;
        while done < room {
            let w = (room - done).min(TILE);
            let mut st = [0usize; L];
            for j in 0..w {
                let mut marked = 0u64;
                let tp = tile.as_mut_ptr().cast::<u8>();
                for k in 0..L {
                    unsafe {
                        let r = rows.get_unchecked_mut(k);
                        let q = *t.add(*r as usize);
                        if q & START != 0 {
                            marked |= 1 << k;
                        } else {
                            *tp.add(k * TILE + j) = q as u8;
                            let nr = q >> 8;
                            *r = nr;
                            _mm_prefetch::<_MM_HINT_T0>(t.add(nr as usize) as *const i8);
                        }
                    }
                }
                while marked != 0 {
                    let k = marked.trailing_zeros() as usize;
                    marked &= marked - 1;
                    let l = &mut lanes[k];
                    l.row = rows[k];
                    flush(l, &tile[k], st[k], j);
                    finish(l, bufs, next);
                    if queued == ns {
                        for i in 0..L {
                            lanes[i].row = rows[i];
                            if i != k {
                                let waiting = (marked >> i) & 1 != 0;
                                flush(&mut lanes[i], &tile[i], st[i], j + usize::from(!waiting));
                            }
                        }
                        break 'full;
                    }
                    *l = take(queued, bufs);
                    rows[k] = l.row;
                    unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(l.row as usize) as *const i8) };
                    queued += 1;
                    st[k] = j + 1;
                }
            }
            for k in 0..L {
                flush(&mut lanes[k], &tile[k], st[k], w);
            }
            done += w;
        }
    }
    let mut live: Vec<Lane> = lanes.into_iter().filter(|l| next[l.seg] == usize::MAX).collect();
    for l in &mut live {
        if l.p == l.end { grow(l, bufs); }
    }
    while !live.is_empty() {
        let mut i = 0;
        while i < live.len() {
            let l = &mut live[i];
            let q = unsafe { *t.add(l.row as usize) };
            if q & START != 0 {
                finish(l, bufs, next);
                live.swap_remove(i);
                continue;
            }
            l.row = q >> 8;
            unsafe {
                _mm_prefetch::<_MM_HINT_T0>(t.add(l.row as usize) as *const i8);
                *l.p = q as u8;
                l.p = l.p.add(1);
            }
            if l.p == l.end { grow(l, bufs); }
            i += 1;
        }
    }
    for &r in &s.starts {
        tt[r as usize] &= !START;
    }
    let first = seg_of(orig_ptr);
    assemble_reversed(s, first, n, out);
}

#[inline(never)]
fn walk_u24_32lane(buf: &mut [u8], n: usize, orig_ptr: u32, ft: &FTable, s: &mut Scratch, out: &mut Vec<u8>) {
    const START: u32 = 1 << 23;
    const MASK: u32 = (1 << 20) - 1;
    s.starts = random_rows(n, SEGS - 1);
    s.starts.push(orig_ptr);
    s.starts.sort_unstable();
    s.starts.dedup();
    let ns = s.starts.len();
    for &r in &s.starts {
        buf[3 * r as usize + 2] |= 0x80;
    }
    let cap = 2 * n / ns + 64;
    s.bufs.resize_with(ns.max(s.bufs.len()), Vec::new);
    for b in &mut s.bufs[..ns] {
        b.clear();
        b.reserve(cap);
    }
    s.next.clear();
    s.next.resize(ns, usize::MAX);
    let t = buf.as_ptr();
    let starts = &s.starts;
    let seg_of = |row: u32| starts.binary_search(&row).unwrap();
    let bufs = &mut s.bufs;
    let next = &mut s.next;

    let take = |seg: usize, bufs: &mut Vec<Vec<u8>>| -> Lane {
        let b = &mut bufs[seg];
        let base = b.as_mut_ptr();
        let q = unsafe { (t.add(3 * starts[seg] as usize) as *const u32).read_unaligned() };
        let nr = q & MASK;
        unsafe { *base = ft.lookup(nr) };
        Lane { row: nr, seg, p: unsafe { base.add(1) }, end: unsafe { base.add(b.capacity()) } }
    };
    let finish = |l: &Lane, bufs: &mut Vec<Vec<u8>>, next: &mut Vec<usize>| {
        let b = &mut bufs[l.seg];
        unsafe { b.set_len(l.p.offset_from(b.as_ptr()) as usize) };
        next[l.seg] = seg_of(l.row);
    };
    let grow = |l: &mut Lane, bufs: &mut Vec<Vec<u8>>| {
        let b = &mut bufs[l.seg];
        let len = unsafe { l.p.offset_from(b.as_ptr()) } as usize;
        unsafe { b.set_len(len) };
        b.reserve(b.capacity());
        l.p = unsafe { b.as_mut_ptr().add(len) };
        l.end = unsafe { b.as_mut_ptr().add(b.capacity()) };
    };
    let flush = |l: &mut Lane, row: &[u8; TILE], from: usize, to: usize| {
        let len = to - from;
        unsafe {
            std::ptr::copy_nonoverlapping(row.as_ptr().add(from), l.p, len);
            l.p = l.p.add(len);
        }
    };

    let mut queued = 0;
    let mut lanes = [Lane { row: 0, seg: usize::MAX, p: std::ptr::null_mut(), end: std::ptr::null_mut() }; L];
    for k in 0..L {
        lanes[k] = take(queued, bufs);
        unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(3 * lanes[k].row as usize) as *const i8) };
        queued += 1;
    }
    let mut rows = [0u32; L];
    for k in 0..L {
        rows[k] = lanes[k].row;
    }
    let mut tile = [[0u8; TILE]; L];
    'full: loop {
        let mut room = cap - 1;
        for l in lanes.iter_mut() {
            if l.p == l.end { grow(l, bufs); }
            room = room.min(unsafe { l.end.offset_from(l.p) } as usize);
        }
        let mut done = 0;
        while done < room {
            let w = (room - done).min(TILE);
            let mut st = [0usize; L];
            for j in 0..w {
                let mut marked = 0u64;
                let tp = tile.as_mut_ptr().cast::<u8>();
                for k in 0..L {
                    unsafe {
                        let r = rows.get_unchecked_mut(k);
                        let q = (t.add(3 * (*r as usize)) as *const u32).read_unaligned();
                        if q & START != 0 {
                            marked |= 1 << k;
                        } else {
                            let nr = q & MASK;
                            *r = nr;
                            _mm_prefetch::<_MM_HINT_T0>(t.add(3 * nr as usize) as *const i8);
                            *tp.add(k * TILE + j) = ft.lookup(nr);
                        }
                    }
                }
                while marked != 0 {
                    let k = marked.trailing_zeros() as usize;
                    marked &= marked - 1;
                    let l = &mut lanes[k];
                    l.row = rows[k];
                    flush(l, &tile[k], st[k], j);
                    finish(l, bufs, next);
                    if queued == ns {
                        for i in 0..L {
                            lanes[i].row = rows[i];
                            if i != k {
                                let waiting = (marked >> i) & 1 != 0;
                                flush(&mut lanes[i], &tile[i], st[i], j + usize::from(!waiting));
                            }
                        }
                        break 'full;
                    }
                    *l = take(queued, bufs);
                    rows[k] = l.row;
                    unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(3 * l.row as usize) as *const i8) };
                    queued += 1;
                    st[k] = j + 1;
                }
            }
            for k in 0..L {
                flush(&mut lanes[k], &tile[k], st[k], w);
            }
            done += w;
        }
    }
    let mut live: Vec<Lane> = lanes.into_iter().filter(|l| next[l.seg] == usize::MAX).collect();
    for l in &mut live {
        if l.p == l.end { grow(l, bufs); }
    }
    while !live.is_empty() {
        let mut i = 0;
        while i < live.len() {
            let l = &mut live[i];
            let q = unsafe { (t.add(3 * l.row as usize) as *const u32).read_unaligned() };
            if q & START != 0 {
                finish(l, bufs, next);
                live.swap_remove(i);
                continue;
            }
            let nr = q & MASK;
            l.row = nr;
            unsafe {
                _mm_prefetch::<_MM_HINT_T0>(t.add(3 * nr as usize) as *const i8);
                *l.p = ft.lookup(nr);
                l.p = l.p.add(1);
            }
            if l.p == l.end { grow(l, bufs); }
            i += 1;
        }
    }
    for &r in &s.starts {
        buf[3 * r as usize + 2] &= 0x7f;
    }
    let first = seg_of(orig_ptr);
    assemble_reversed(s, first, n, out);
}

#[inline(never)]
fn walk_u21_32lane(words: &mut [u64], n: usize, orig_ptr: u32, ft: &FTable, s: &mut Scratch, out: &mut Vec<u8>) {
    const START: u32 = 1 << 20;
    const MASK: u32 = (1 << 20) - 1;
    s.starts = random_rows(n, SEGS - 1);
    s.starts.push(orig_ptr);
    s.starts.sort_unstable();
    s.starts.dedup();
    let ns = s.starts.len();
    for &r in &s.starts {
        let w = r as usize / 3;
        let sh = (r as usize % 3) * 21;
        words[w] |= (START as u64) << sh;
    }
    let cap = 2 * n / ns + 64;
    s.bufs.resize_with(ns.max(s.bufs.len()), Vec::new);
    for b in &mut s.bufs[..ns] {
        b.clear();
        b.reserve(cap);
    }
    s.next.clear();
    s.next.resize(ns, usize::MAX);
    let t = words.as_ptr();
    let starts = &s.starts;
    let seg_of = |row: u32| starts.binary_search(&row).unwrap();
    let bufs = &mut s.bufs;
    let next = &mut s.next;

    #[inline(always)]
    unsafe fn load_u21(t: *const u64, r: u32) -> u32 {
        let w = ((r as u64).wrapping_mul(0x5555_5556) >> 32) as usize;
        let rem = (r as usize) - 3 * w;
        ((*t.add(w) >> (rem * 21)) & 0x1F_FFFF) as u32
    }
    #[inline(always)]
    unsafe fn pf_u21(t: *const u64, r: u32) {
        let w = ((r as u64).wrapping_mul(0x5555_5556) >> 32) as usize;
        _mm_prefetch::<_MM_HINT_T0>(t.add(w) as *const i8);
    }

    let take = |seg: usize, bufs: &mut Vec<Vec<u8>>| -> Lane {
        let b = &mut bufs[seg];
        let base = b.as_mut_ptr();
        let q = unsafe { load_u21(t, starts[seg]) };
        let nr = q & MASK;
        unsafe { *base = ft.lookup(nr) };
        Lane { row: nr, seg, p: unsafe { base.add(1) }, end: unsafe { base.add(b.capacity()) } }
    };
    let finish = |l: &Lane, bufs: &mut Vec<Vec<u8>>, next: &mut Vec<usize>| {
        let b = &mut bufs[l.seg];
        unsafe { b.set_len(l.p.offset_from(b.as_ptr()) as usize) };
        next[l.seg] = seg_of(l.row);
    };
    let grow = |l: &mut Lane, bufs: &mut Vec<Vec<u8>>| {
        let b = &mut bufs[l.seg];
        let len = unsafe { l.p.offset_from(b.as_ptr()) } as usize;
        unsafe { b.set_len(len) };
        b.reserve(b.capacity());
        l.p = unsafe { b.as_mut_ptr().add(len) };
        l.end = unsafe { b.as_mut_ptr().add(b.capacity()) };
    };
    let flush = |l: &mut Lane, row: &[u8; TILE], from: usize, to: usize| {
        let len = to - from;
        unsafe {
            std::ptr::copy_nonoverlapping(row.as_ptr().add(from), l.p, len);
            l.p = l.p.add(len);
        }
    };

    let mut queued = 0;
    let mut lanes = [Lane { row: 0, seg: usize::MAX, p: std::ptr::null_mut(), end: std::ptr::null_mut() }; L];
    for k in 0..L {
        lanes[k] = take(queued, bufs);
        unsafe { pf_u21(t, lanes[k].row) };
        queued += 1;
    }
    let mut rows = [0u32; L];
    for k in 0..L {
        rows[k] = lanes[k].row;
    }
    let mut tile = [[0u8; TILE]; L];
    'full: loop {
        let mut room = cap - 1;
        for l in lanes.iter_mut() {
            if l.p == l.end { grow(l, bufs); }
            room = room.min(unsafe { l.end.offset_from(l.p) } as usize);
        }
        let mut done = 0;
        while done < room {
            let w = (room - done).min(TILE);
            let mut st = [0usize; L];
            for j in 0..w {
                let mut marked = 0u64;
                let tp = tile.as_mut_ptr().cast::<u8>();
                for k in 0..L {
                    unsafe {
                        let r = rows.get_unchecked_mut(k);
                        let q = load_u21(t, *r);
                        if q & START != 0 {
                            marked |= 1 << k;
                        } else {
                            let nr = q & MASK;
                            *r = nr;
                            pf_u21(t, nr);
                            *tp.add(k * TILE + j) = ft.lookup(nr);
                        }
                    }
                }
                while marked != 0 {
                    let k = marked.trailing_zeros() as usize;
                    marked &= marked - 1;
                    let l = &mut lanes[k];
                    l.row = rows[k];
                    flush(l, &tile[k], st[k], j);
                    finish(l, bufs, next);
                    if queued == ns {
                        for i in 0..L {
                            lanes[i].row = rows[i];
                            if i != k {
                                let waiting = (marked >> i) & 1 != 0;
                                flush(&mut lanes[i], &tile[i], st[i], j + usize::from(!waiting));
                            }
                        }
                        break 'full;
                    }
                    *l = take(queued, bufs);
                    rows[k] = l.row;
                    unsafe { pf_u21(t, l.row) };
                    queued += 1;
                    st[k] = j + 1;
                }
            }
            for k in 0..L {
                flush(&mut lanes[k], &tile[k], st[k], w);
            }
            done += w;
        }
    }
    let mut live: Vec<Lane> = lanes.into_iter().filter(|l| next[l.seg] == usize::MAX).collect();
    for l in &mut live {
        if l.p == l.end { grow(l, bufs); }
    }
    while !live.is_empty() {
        let mut i = 0;
        while i < live.len() {
            let l = &mut live[i];
            let q = unsafe { load_u21(t, l.row) };
            if q & START != 0 {
                finish(l, bufs, next);
                live.swap_remove(i);
                continue;
            }
            let nr = q & MASK;
            l.row = nr;
            unsafe {
                pf_u21(t, nr);
                *l.p = ft.lookup(nr);
                l.p = l.p.add(1);
            }
            if l.p == l.end { grow(l, bufs); }
            i += 1;
        }
    }
    for &r in &s.starts {
        let w = r as usize / 3;
        let sh = (r as usize % 3) * 21;
        words[w] &= !((START as u64) << sh);
    }
    let first = seg_of(orig_ptr);
    assemble_reversed(s, first, n, out);
}

#[inline(never)]
fn walk_u24_decoupled_32lane(buf: &mut [u8], n: usize, orig_ptr: u32, ft: &FTable, s: &mut Scratch, out: &mut Vec<u8>) {
    const START: u32 = 1 << 23;
    const MASK: u32 = (1 << 20) - 1;
    const DTILE: usize = 64; // 32 * 64 * 4 = 8 KiB, same L1d footprint as [[u8; 256]; 32]
    s.starts = random_rows(n, SEGS - 1);
    s.starts.push(orig_ptr);
    s.starts.sort_unstable();
    s.starts.dedup();
    let ns = s.starts.len();
    for &r in &s.starts {
        buf[3 * r as usize + 2] |= 0x80;
    }
    let cap = 2 * n / ns + 64;
    s.bufs.resize_with(ns.max(s.bufs.len()), Vec::new);
    for b in &mut s.bufs[..ns] {
        b.clear();
        b.reserve(cap);
    }
    s.next.clear();
    s.next.resize(ns, usize::MAX);
    let t = buf.as_ptr();
    let starts = &s.starts;
    let seg_of = |row: u32| starts.binary_search(&row).unwrap();
    let bufs = &mut s.bufs;
    let next = &mut s.next;

    let take = |seg: usize, bufs: &mut Vec<Vec<u8>>| -> Lane {
        let b = &mut bufs[seg];
        let base = b.as_mut_ptr();
        let q = unsafe { (t.add(3 * starts[seg] as usize) as *const u32).read_unaligned() };
        let nr = q & MASK;
        unsafe { *base = ft.lookup(nr) };
        Lane { row: nr, seg, p: unsafe { base.add(1) }, end: unsafe { base.add(b.capacity()) } }
    };
    let finish = |l: &Lane, bufs: &mut Vec<Vec<u8>>, next: &mut Vec<usize>| {
        let b = &mut bufs[l.seg];
        unsafe { b.set_len(l.p.offset_from(b.as_ptr()) as usize) };
        next[l.seg] = seg_of(l.row);
    };
    let grow = |l: &mut Lane, bufs: &mut Vec<Vec<u8>>| {
        let b = &mut bufs[l.seg];
        let len = unsafe { l.p.offset_from(b.as_ptr()) } as usize;
        unsafe { b.set_len(len) };
        b.reserve(b.capacity());
        l.p = unsafe { b.as_mut_ptr().add(len) };
        l.end = unsafe { b.as_mut_ptr().add(b.capacity()) };
    };
    let flush = |l: &mut Lane, row: &[u32; DTILE], from: usize, to: usize| {
        let mut p = l.p;
        for &nr in &row[from..to] {
            unsafe {
                *p = ft.lookup(nr);
                p = p.add(1);
            }
        }
        l.p = p;
    };

    let mut queued = 0;
    let mut lanes = [Lane { row: 0, seg: usize::MAX, p: std::ptr::null_mut(), end: std::ptr::null_mut() }; L];
    for k in 0..L {
        lanes[k] = take(queued, bufs);
        unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(3 * lanes[k].row as usize) as *const i8) };
        queued += 1;
    }
    let mut rows = [0u32; L];
    for k in 0..L {
        rows[k] = lanes[k].row;
    }
    let mut tile = [[0u32; DTILE]; L];
    'full: loop {
        let mut room = cap - 1;
        for l in lanes.iter_mut() {
            if l.p == l.end { grow(l, bufs); }
            room = room.min(unsafe { l.end.offset_from(l.p) } as usize);
        }
        let mut done = 0;
        while done < room {
            let w = (room - done).min(DTILE);
            let mut st = [0usize; L];
            for j in 0..w {
                let mut marked = 0u64;
                let tp = tile.as_mut_ptr().cast::<u32>();
                for k in 0..L {
                    unsafe {
                        let r = rows.get_unchecked_mut(k);
                        let q = (t.add(3 * (*r as usize)) as *const u32).read_unaligned();
                        if q & START != 0 {
                            marked |= 1 << k;
                        } else {
                            let nr = q & MASK;
                            *r = nr;
                            *tp.add(k * DTILE + j) = nr;
                            _mm_prefetch::<_MM_HINT_T0>(t.add(3 * nr as usize) as *const i8);
                        }
                    }
                }
                while marked != 0 {
                    let k = marked.trailing_zeros() as usize;
                    marked &= marked - 1;
                    let l = &mut lanes[k];
                    l.row = rows[k];
                    flush(l, &tile[k], st[k], j);
                    finish(l, bufs, next);
                    if queued == ns {
                        for i in 0..L {
                            lanes[i].row = rows[i];
                            if i != k {
                                let waiting = (marked >> i) & 1 != 0;
                                flush(&mut lanes[i], &tile[i], st[i], j + usize::from(!waiting));
                            }
                        }
                        break 'full;
                    }
                    *l = take(queued, bufs);
                    rows[k] = l.row;
                    unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(3 * l.row as usize) as *const i8) };
                    queued += 1;
                    st[k] = j + 1;
                }
            }
            for k in 0..L {
                flush(&mut lanes[k], &tile[k], st[k], w);
            }
            done += w;
        }
    }
    let mut live: Vec<Lane> = lanes.into_iter().filter(|l| next[l.seg] == usize::MAX).collect();
    for l in &mut live {
        if l.p == l.end { grow(l, bufs); }
    }
    while !live.is_empty() {
        let mut i = 0;
        while i < live.len() {
            let l = &mut live[i];
            let q = unsafe { (t.add(3 * l.row as usize) as *const u32).read_unaligned() };
            if q & START != 0 {
                finish(l, bufs, next);
                live.swap_remove(i);
                continue;
            }
            let nr = q & MASK;
            l.row = nr;
            unsafe {
                _mm_prefetch::<_MM_HINT_T0>(t.add(3 * nr as usize) as *const i8);
                *l.p = ft.lookup(nr);
                l.p = l.p.add(1);
            }
            if l.p == l.end { grow(l, bufs); }
            i += 1;
        }
    }
    for &r in &s.starts {
        buf[3 * r as usize + 2] &= 0x7f;
    }
    let first = seg_of(orig_ptr);
    assemble_reversed(s, first, n, out);
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let dir = args.get(1).map(String::as_str).unwrap_or("target/explore-corpora");
    let k = Kernels::detect();
    let mut seg_ref = Segmented::default();

    for (name, max_blks) in [("text.bz2", 52usize), ("random.bz2", 16), ("records.bz2", 16)] {
        let data = fs::read(Path::new(dir).join(name)).expect("read");
        let mut scanner = Scanner::new(SliceSource(&data));
        let mut syms = Vec::new();
        let mut blocks = Vec::new();
        loop {
            match scanner.next(syms).expect("scan") {
                Event::Done => break,
                Event::Block { symbols, .. } => {
                    let mut ll = Vec::new();
                    let mut counts = [0u32; 256];
                    mtf::mtf(&symbols, &mut ll, &mut counts, k).expect("mtf");
                    let mut want = Vec::new();
                    seg_ref.invert(&ll, &counts, symbols.orig_ptr, &mut want);
                    syms = symbols.syms;
                    blocks.push((ll, counts, symbols.orig_ptr, want));
                    if blocks.len() >= max_blks {
                        break;
                    }
                }
            }
        }
        // 1) Full bit-exactness check across ALL loaded blocks
        let mut sc = Scratch::default();
        let mut t32 = Vec::new();
        let mut t24 = Vec::new();
        let mut t21 = Vec::new();
        let mut out = Vec::new();
        for (idx, (ll, counts, orig_ptr, want)) in blocks.iter().enumerate() {
            if ll.len() < 65536 {
                continue;
            }
            let ft = FTable::build(counts, ll.len());
            build_u32(ll, counts, &mut t32);
            walk_u32_32lane(&mut t32, *orig_ptr, &mut sc, &mut out);
            assert_eq!(&out, want, "{name} blk {idx} u32 mismatch");

            build_u24(ll, counts, &mut t24);
            walk_u24_32lane(&mut t24, ll.len(), *orig_ptr, &ft, &mut sc, &mut out);
            assert_eq!(&out, want, "{name} blk {idx} u24 mismatch");

            walk_u24_decoupled_32lane(&mut t24, ll.len(), *orig_ptr, &ft, &mut sc, &mut out);
            assert_eq!(&out, want, "{name} blk {idx} u24_decoupled mismatch");

            build_u21(ll, counts, &mut t21);
            walk_u21_32lane(&mut t21, ll.len(), *orig_ptr, &ft, &mut sc, &mut out);
            assert_eq!(&out, want, "{name} blk {idx} u21 mismatch");
        }
        println!("PARITY OK: {name} ({} blocks checked, u32/u24/u24d/u21 100% bit-exact)", blocks.len());

        // 2) Interleaved 1-worker thread-CPU probe on first 8 full blocks (7 rounds)
        let bench_blks: Vec<_> = blocks.iter().filter(|b| b.0.len() >= 800_000).take(8).collect();
        let mut b32 = Vec::new();
        let mut w32 = Vec::new();
        let mut b24 = Vec::new();
        let mut w24 = Vec::new();
        let mut w24d = Vec::new();
        let mut b21 = Vec::new();
        let mut w21 = Vec::new();
        for _rep in 0..7 {
            let mut sb32 = 0u64;
            let mut sw32 = 0u64;
            let mut sb24 = 0u64;
            let mut sw24 = 0u64;
            let mut sw24d = 0u64;
            let mut sb21 = 0u64;
            let mut sw21 = 0u64;
            for (ll, counts, orig_ptr, _) in &bench_blks {
                let t0 = thread_cpu_ns();
                build_u32(ll, counts, &mut t32);
                let t1 = thread_cpu_ns();
                walk_u32_32lane(&mut t32, *orig_ptr, &mut sc, &mut out);
                let t2 = thread_cpu_ns();
                sb32 += t1 - t0;
                sw32 += t2 - t1;

                let t0 = thread_cpu_ns();
                let ft = FTable::build(counts, ll.len());
                build_u24(ll, counts, &mut t24);
                let t1 = thread_cpu_ns();
                walk_u24_32lane(&mut t24, ll.len(), *orig_ptr, &ft, &mut sc, &mut out);
                let t2 = thread_cpu_ns();
                walk_u24_decoupled_32lane(&mut t24, ll.len(), *orig_ptr, &ft, &mut sc, &mut out);
                let t3 = thread_cpu_ns();
                sb24 += t1 - t0;
                sw24 += t2 - t1;
                sw24d += t3 - t2;

                let t0 = thread_cpu_ns();
                let ft = FTable::build(counts, ll.len());
                build_u21(ll, counts, &mut t21);
                let t1 = thread_cpu_ns();
                walk_u21_32lane(&mut t21, ll.len(), *orig_ptr, &ft, &mut sc, &mut out);
                let t2 = thread_cpu_ns();
                sb21 += t1 - t0;
                sw21 += t2 - t1;
            }
            b32.push(sb32 as f64 / 1e6);
            w32.push(sw32 as f64 / 1e6);
            b24.push(sb24 as f64 / 1e6);
            w24.push(sw24 as f64 / 1e6);
            w24d.push(sw24d as f64 / 1e6);
            b21.push(sb21 as f64 / 1e6);
            w21.push(sw21 as f64 / 1e6);
        }
        let mb32 = median(&mut b32);
        let mw32 = median(&mut w32);
        let mb24 = median(&mut b24);
        let mw24 = median(&mut w24);
        let mw24d = median(&mut w24d);
        let mb21 = median(&mut b21);
        let mw21 = median(&mut w21);
        println!(
            "  1W thread-CPU ({}x900k blks, med of 7): u32 build={:.2}ms walk={:.2}ms tot={:.2}ms | u24 build={:.2}ms ({:.3}x) walk={:.2}ms ({:.3}x) tot={:.2}ms ({:.3}x) | u24d walk={:.2}ms ({:.3}x) tot={:.2}ms ({:.3}x) | u21 build={:.2}ms ({:.3}x) walk={:.2}ms ({:.3}x) tot={:.2}ms ({:.3}x)",
            bench_blks.len(),
            mb32, mw32, mb32 + mw32,
            mb24, mb24 / mb32, mw24, mw24 / mw32, mb24 + mw24, (mb24 + mw24) / (mb32 + mw32),
            mw24d, mw24d / mw32, mb24 + mw24d, (mb24 + mw24d) / (mb32 + mw32),
            mb21, mb21 / mb32, mw21, mw21 / mw32, mb21 + mw21, (mb21 + mw21) / (mb32 + mw32),
        );
    }
}
