//! E1 kernel for the literal-construction-share angle (uc-intermediate W2).
//!
//! `base`: a safe-Rust replica of Open's shipped construction after Pass 1 on the direct route:
//!   `rank_nodes_from_edges` (retained.rs:59), `eliminate_narrow_bm8_avx2` (out_scratch_flat.rs:2065; the 32 B
//!   join copies are done with safe 32 B array copies), `assign_bottom` (:1449) and the seal loop (:727-866, with
//!   `collect_meta` on: raw mass, suffix bands, interior-quartet SWAR, long dedup through the 1,024-entry hash).
//! `pre2`: the I6 pre-merge body (LBM): `p1_dgaps_scatter` (nonempty d-gaps + the per-byte image scatter Open does
//!   inside its domain loop) -> `p2_igaps` -> `p3_merge` (branch-free two-pointer d-gap x i-gap intersection; pieces
//!   and per-gap cumulative literal counts) -> `p4_coalesce` (maximal literal bands split at queue-byte boundaries)
//!   -> `arena_pre2` (Open's arena loops on contracted coordinates) -> the SAME `eliminate` -> `assign_bottom_pre`
//!   (un-contracts R-ranks with two hole pointers) -> `seal_pre` (interleaves literal bands in queue order, guarded).
//! `pre3`: `pre2` with `p3_merge_m` (masked indices: no bounds checks, same values).
//! `ceil`: ceiling instrument, not a body: the merge outputs turned into a contracted strip list outside the
//!   measured functions (`make_contracted`), then the UNCHANGED `arena_base` on it, `eliminate`, `assign_bottom_pre`,
//!   `seal_pre` (the literal bands delivered pre-merged for free).
//! `pre`: the first, untuned form of the body (kept for the check only).
//! Every phase is `#[inline(never)]` so Cachegrind attributes it by function.
//!
//! usage: lcs-kernel MODE DIR ID [ID ...]   MODE in {check, base, pre, pre2, pre3, ceil, setup, both}
//!   check: every pipeline + oracle and cross checks (per queue rank dst and code), prints counts per block
//!   base / pre2 / pre3 / ceil / setup: one pipeline only (setup = load inputs, no pipeline), for Cachegrind
#![forbid(unsafe_code)]

use std::fs;

const FLAT_SPACE: usize = 512 * 1024;
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;
const INLINE: usize = 16;
const LONG: u8 = 0xFF;
const LONG_TABLE: usize = 1024;
const HP: u64 = (1 << 31) - 1;
const HB: u64 = 1_000_003;

struct Input {
    n: u32,
    m: u32,
    ns: usize,
    thin: [u32; 256],
    thick: [u32; 256],
    strips: Vec<u32>,
}

fn rd(path: &str) -> Vec<u32> {
    let b = fs::read(path).expect("read");
    b.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect()
}

fn load(dir: &str, id: u32) -> Input {
    let v = rd(&format!("{dir}/b{id:04}.in"));
    let (n, m, ns) = (v[0], v[1], v[3] as usize);
    let mut thin = [0u32; 256];
    let mut thick = [0u32; 256];
    thin.copy_from_slice(&v[4..260]);
    thick.copy_from_slice(&v[260..516]);
    let strips = v[516..516 + 3 * ns].to_vec();
    Input { n, m, ns, thin, thick, strips }
}

fn starts(c: &[u32; 256]) -> [u32; 256] {
    let mut s = [0u32; 256];
    let mut acc = 0u32;
    for i in 0..256 {
        s[i] = acc;
        acc += c[i];
    }
    s
}

#[inline(always)]
fn flat_atom(c: u8) -> u32 {
    (1 << 19) | u32::from(c)
}

// ---------------------------------------------------------------- Narrow arena (4 u32 a node)
#[inline(always)]
fn prev(a: &[u32], id: u32, side: usize) -> u32 {
    a[4 * id as usize + side] & 0xffff
}
#[inline(always)]
fn next(a: &[u32], id: u32, side: usize) -> u32 {
    a[4 * id as usize + side] >> 16
}
#[inline(always)]
fn set_prev(a: &mut [u32], id: u32, side: usize, v: u32) {
    let k = 4 * id as usize + side;
    a[k] = (a[k] & 0xffff_0000) | v;
}
#[inline(always)]
fn set_next(a: &mut [u32], id: u32, side: usize, v: u32) {
    let k = 4 * id as usize + side;
    a[k] = (a[k] & 0xffff) | (v << 16);
}
#[inline(always)]
fn width(a: &[u32], id: u32) -> u32 {
    a[4 * id as usize + 2]
}
#[inline(always)]
fn word(a: &[u32], id: u32) -> u32 {
    a[4 * id as usize + 3]
}

/// retained.rs:59 `rank_nodes_from_edges` (program-ranks Starts omitted). Returns (nodes, widest).
#[inline(never)]
fn arena_base(inp: &Input, image: &mut [u32], a: &mut [u32]) -> (u32, u32) {
    let (ns, n, m) = (inp.ns, inp.n, inp.m);
    let most = 3 * ns + 3;
    assert!(inp.strips.len() == 3 * ns && image.len() >= 2 * ns && most <= 65536);
    assert!(a.len() >= 4 * most && m > 0);
    let image = &mut image[..2 * ns];
    let base = starts(&inp.thin);
    let mut write = starts(&inp.thick);
    let (mut last, mut prv, mut tail) = (0u32, 0u32, 0u32);
    let (mut x, mut widest) = (0u32, 0u32);
    a[..4].fill(0);
    macro_rules! bottom {
        ($id:expr) => {{
            let nx = $id;
            a[4 * tail as usize + 1] = prv | (nx << 16);
            prv = tail;
            tail = nx;
        }};
    }
    macro_rules! emit {
        ($w:expr, $word:expr) => {{
            let w = $w;
            let id = last + 1;
            let off = 4 * id as usize;
            let top = last | ((id + 1) << 16);
            a[off..off + 4].copy_from_slice(&[top, 0, w, $word]);
            widest = widest.max(w);
            last = id;
        }};
    }
    for sw in inp.strips.chunks_exact(3) {
        let from = sw[0];
        let thin_before = sw[1];
        let wb = sw[2];
        let c = (wb & 255) as usize;
        let w = wb >> 8;
        assert!(from >= x && from.checked_add(w).is_some_and(|e| e <= n));
        if x < from {
            emit!(from - x, 0);
            bottom!(last);
        }
        emit!(w, flat_atom(c as u8));
        let k = 2 * write[c] as usize;
        image[k..k + 2].copy_from_slice(&[base[c] + thin_before, last]);
        write[c] += 1;
        x = from + w;
    }
    if x < n {
        emit!(n - x, 0);
        bottom!(last);
    }
    let domain_end = last;
    x = 0;
    for pair in image.chunks_exact(2) {
        let rank = pair[0];
        assert!(rank >= x && rank <= m);
        if x < rank {
            emit!(rank - x, 0);
            bottom!(last);
        }
        assert!(pair[1] > 0 && pair[1] <= domain_end);
        bottom!(pair[1]);
        x = rank;
    }
    if x < m {
        emit!(m - x, 0);
        bottom!(last);
    }
    assert!(domain_end > 0 && domain_end < last && (last as usize) < most);
    a[0] = domain_end | ((domain_end + 1) << 16);
    a[4 * (domain_end + 1) as usize] &= !0xffff;
    a[4 * last as usize] = (a[4 * last as usize] & 0xffff) | (1 << 16);
    a[4] |= last;
    a[4 * domain_end as usize] &= 0xffff;
    a[4 * tail as usize + 1] = prv;
    a[1] |= tail;
    (last + 1, widest)
}

// ---------------------------------------------------------------- flat tape + elimination
struct Tape {
    v: Vec<u8>,
    limit: usize,
    stop: usize,
    failed: bool,
}

impl Tape {
    fn new() -> Self {
        let mut v = vec![0u8; FLAT_SPACE + 64];
        for c in 0..256 {
            v[c] = c as u8;
        }
        Tape { v, limit: FLAT_SPACE - 32, stop: 256, failed: false }
    }
    fn reset(&mut self) {
        self.stop = 256;
        self.failed = false;
    }
    #[inline(always)]
    fn get(&self, x: u32) -> (usize, usize) {
        let p = (x & FLAT_MASK) as usize;
        let n = (x >> 19) as usize;
        if n >= FLAT_ESC {
            (p, u32::from_le_bytes(self.v[p - 4..p].try_into().unwrap()) as usize)
        } else {
            (p, n)
        }
    }
}

/// put_cold_bm8 semantics (escape prefix for >= 8191 B), safe copies.
#[cold]
#[inline(never)]
fn put_cold(t: &mut Tape, wx: u32, wy: u32) -> u32 {
    let (pa, m) = t.get(wx);
    let (pb, n) = t.get(wy);
    let total = m + n;
    let prefix = if total >= FLAT_ESC { 4 } else { 0 };
    let p = t.stop + prefix;
    let end = p + total;
    if end > t.limit || p > FLAT_MASK as usize {
        t.failed = true;
        return 0;
    }
    if prefix != 0 {
        t.v[p - 4..p].copy_from_slice(&(total as u32).to_le_bytes());
    }
    t.v.copy_within(pa..pa + m, p);
    t.v.copy_within(pb..pb + n, p + m);
    t.stop = end;
    ((total.min(FLAT_ESC) as u32) << 19) | (p as u32)
}

#[derive(Default, Clone, Copy, Debug)]
struct ElimStats {
    steps: u64,
    bot: u64,
    top: u64,
    eq: u64,
    joins: u64,
}

/// out_scratch_flat.rs:2065 `eliminate_narrow_bm8_avx2`, safe: left = n rows to remove.
#[inline(never)]
fn eliminate(a: &mut [u32], t: &mut Tape, n: u32) -> ElimStats {
    let mut st = ElimStats::default();
    let limit = t.limit;
    let mut stop = t.stop;
    let mut left = n;
    let mut x = prev(a, 0, 0);
    let mut y = prev(a, 0, 1);
    let (mut aw, mut bw) = (width(a, x), width(a, y));
    let (mut wx, mut wy) = (word(a, x), word(a, y));
    while left != 0 && !t.failed {
        let w = aw.min(bw);
        if w.wrapping_sub(1) >= left {
            break;
        }
        left -= w;
        st.steps += 1;
        if x == y {
            let (px, py) = (prev(a, x, 0), prev(a, x, 1));
            set_next(a, px, 0, 0);
            set_next(a, py, 1, 0);
            (x, y) = (px, py);
            (aw, bw) = (width(a, x), width(a, y));
            (wx, wy) = (word(a, x), word(a, y));
            continue;
        }
        let wd = if wx == 0 {
            wy
        } else if wy == 0 {
            wx
        } else {
            st.joins += 1;
            let (mm, nn) = ((wx >> 19) as usize, (wy >> 19) as usize);
            let p = stop;
            let end = p + mm + nn;
            if mm <= 32 && nn <= 32 && end <= limit {
                let (pa, pb) = ((wx & FLAT_MASK) as usize, (wy & FLAT_MASK) as usize);
                let u: [u8; 32] = t.v[pa..pa + 32].try_into().unwrap();
                let s: [u8; 32] = t.v[pb..pb + 32].try_into().unwrap();
                t.v[p..p + 32].copy_from_slice(&u);
                t.v[p + mm..p + mm + 32].copy_from_slice(&s);
                stop = end;
                (((mm + nn) as u32) << 19) | (p as u32)
            } else {
                t.stop = stop;
                let r = put_cold(t, wx, wy);
                stop = t.stop;
                r
            }
        };
        if aw < bw {
            st.bot += 1;
            let px = prev(a, x, 0);
            set_next(a, px, 0, 0);
            let ny = next(a, y, 0);
            set_prev(a, x, 0, y);
            set_next(a, x, 0, ny);
            set_next(a, y, 0, x);
            set_prev(a, ny, 0, x);
            a[4 * x as usize + 2] = aw;
            a[4 * x as usize + 3] = wd;
            bw -= aw;
            if ny == 0 {
                wx = wd;
            } else {
                x = px;
                (aw, wx) = (width(a, x), word(a, x));
            }
        } else if aw > bw {
            st.top += 1;
            let py = prev(a, y, 1);
            set_next(a, py, 1, 0);
            let nx = next(a, x, 1);
            set_prev(a, y, 1, x);
            set_next(a, y, 1, nx);
            set_next(a, x, 1, y);
            set_prev(a, nx, 1, y);
            a[4 * y as usize + 2] = bw;
            a[4 * y as usize + 3] = wd;
            aw -= bw;
            if nx == 0 {
                wy = wd;
            } else {
                y = py;
                (bw, wy) = (width(a, y), word(a, y));
            }
        } else {
            st.eq += 1;
            let px = prev(a, x, 0);
            set_next(a, px, 0, 0);
            let (py0, ny0) = (prev(a, y, 0), next(a, y, 0));
            set_prev(a, x, 0, py0);
            set_next(a, x, 0, ny0);
            set_next(a, py0, 0, x);
            set_prev(a, ny0, 0, x);
            let py1 = prev(a, y, 1);
            set_next(a, py1, 1, 0);
            a[4 * x as usize + 2] = aw;
            a[4 * x as usize + 3] = wd;
            if ny0 == 0 {
                wx = wd;
            } else {
                x = px;
                (aw, wx) = (width(a, x), word(a, x));
            }
            y = py1;
            (bw, wy) = (width(a, y), word(a, y));
        }
    }
    set_prev(a, 0, 0, x);
    set_prev(a, 0, 1, y);
    if x != 0 {
        a[4 * x as usize + 2] = aw;
    }
    if y != 0 {
        a[4 * y as usize + 2] = bw;
    }
    t.stop = stop;
    assert!(left == 0 || t.failed, "step out of range");
    st
}

/// out_scratch_flat.rs:1449 `assign_bottom`: writes each surviving node's first bottom rank into word 1.
#[inline(never)]
fn assign_bottom(a: &mut [u32], rows: u32) {
    let mut first = next(a, 0, 1);
    let mut last = prev(a, 0, 1);
    let (mut lo, mut hi) = (0u32, rows);
    while first != last {
        let nx = next(a, first, 1);
        let pv = prev(a, last, 1);
        let w = width(a, first);
        hi -= width(a, last);
        a[4 * first as usize + 1] = lo;
        a[4 * last as usize + 1] = hi;
        lo += w;
        if nx == last {
            assert_eq!(lo, hi);
            return;
        }
        first = nx;
        last = pv;
    }
    if first != 0 {
        a[4 * first as usize + 1] = lo;
        lo += width(a, first);
    }
    assert_eq!(lo, hi);
}

// ---------------------------------------------------------------- seal
#[inline(always)]
fn long_hash(bytes: &[u8]) -> u64 {
    let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let low = part(0);
    let high = part(bytes.len() - 8);
    let middle = part(bytes.len() / 2 - 4);
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (bytes.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

fn swar_interior_quartet(arr: [u8; INLINE], len: usize) -> bool {
    let u = u128::from_le_bytes(arr);
    let d = u ^ (u >> 8);
    let q = d | (d >> 8) | (d >> 16);
    let mask_unused = !0u128 << ((len - 4) * 8);
    let qm = q | mask_unused;
    let z = qm.wrapping_sub(0x0101_0101_0101_0101_0101_0101_0101_0101u128)
        & !qm
        & 0x8080_8080_8080_8080_8080_8080_8080_8080u128;
    z != 0
}

fn scan_long_flags(bytes: &[u8]) -> u8 {
    let len = bytes.len();
    let last = bytes[len - 1];
    let mut suff = 1u8;
    if bytes[len - 2] == last {
        suff = 2;
        if bytes[len - 3] == last {
            suff = 3;
            if bytes[len - 4] == last {
                suff = 4;
            }
        }
    }
    const MASK13: u128 = !0u128 << (13 * 8);
    const LO: u128 = 0x0101_0101_0101_0101_0101_0101_0101_0101;
    const HI: u128 = 0x8080_8080_8080_8080_8080_8080_8080_8080;
    let check16 = |s: &[u8]| -> bool {
        let u = u128::from_le_bytes(s.try_into().unwrap());
        let d = u ^ (u >> 8);
        let q = d | (d >> 8) | (d >> 16) | MASK13;
        (q.wrapping_sub(LO) & !q & HI) != 0
    };
    let mut has = 0u8;
    let mut i = 0usize;
    let limit = len - 17;
    while i < limit {
        if check16(&bytes[i..i + 16]) {
            has = 1;
            break;
        }
        i += 13;
    }
    if has == 0 && check16(&bytes[limit..limit + 16]) {
        has = 1;
    }
    (has << 3) | suff
}

fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut s = [0u8; INLINE];
    s[..4].copy_from_slice(&start.to_le_bytes());
    s[4..8].copy_from_slice(&end.to_le_bytes());
    s
}

#[derive(Default)]
struct Dict {
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    spelling: Vec<u8>,
    bands: Vec<u64>,
    long_table: Vec<u32>,
    suffix: Vec<[u32; 3]>,
    interior: Vec<[u32; 3]>,
    raw_mass: u64,
    cursors: Vec<usize>,
}

impl Dict {
    fn reset(&mut self) {
        self.inline16.clear();
        self.lens.clear();
        if self.inline16.capacity() < 2048 {
            self.inline16.reserve_exact(2048);
            self.lens.reserve_exact(2048);
        }
        self.inline16.resize(256, [0; INLINE]);
        for (b, s) in self.inline16.iter_mut().enumerate() {
            s[0] = b as u8;
        }
        self.lens.resize(256, 1);
        self.spelling.clear();
        self.spelling.reserve(48 * 1024);
        self.bands.clear();
        self.long_table.clear();
        self.long_table.resize(LONG_TABLE, 0);
        self.suffix.clear();
        self.interior.clear();
        self.raw_mass = 0;
        self.cursors.clear();
    }

    /// the word part of the seal for one band piece (wlen >= 1), shipped classes
    #[inline(always)]
    fn code_of(&mut self, tape: &Tape, p: usize, wlen: usize, a: usize, dst: u32, width: u32) -> u32 {
        if wlen < INLINE {
            let mut arr: [u8; INLINE] = tape.v[p..p + INLINE].try_into().unwrap();
            arr[wlen] = a as u8;
            let code = self.lens.len() as u32;
            let ab = a as u8;
            if arr[wlen - 1] == ab {
                let mut max_j = 2u32;
                if wlen >= 2 && arr[wlen - 2] == ab {
                    max_j = 3;
                    if wlen >= 3 && arr[wlen - 3] == ab {
                        max_j = 4;
                    }
                }
                self.suffix.push([dst, width, (u32::from(ab) << 8) | max_j]);
            }
            if wlen >= 4 && swar_interior_quartet(arr, wlen + 1) {
                self.interior.push([dst, width, code]);
            }
            self.inline16.push(arr);
            self.lens.push((wlen + 1) as u8);
            code
        } else {
            let start = self.spelling.len();
            self.spelling.extend_from_slice(&tape.v[p..p + wlen]);
            self.spelling.push(a as u8);
            let bytes = &self.spelling[start..];
            let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
            let old_raw = self.long_table[idx];
            let old = (old_raw & 0xFFFF) as usize;
            let hit = old != 0 && self.lens[old] == LONG && {
                let s = &self.inline16[old];
                let a0 = u32::from_le_bytes(s[..4].try_into().unwrap()) as usize;
                let a1 = u32::from_le_bytes(s[4..8].try_into().unwrap()) as usize;
                self.spelling[a0..a1] == self.spelling[start..]
            };
            let (code, flags) = if hit {
                self.spelling.truncate(start);
                (old as u32, (old_raw >> 16) as u8)
            } else {
                let flags = scan_long_flags(&self.spelling[start..]);
                let code = self.lens.len() as u32;
                self.inline16.push(long_slot(start as u32, self.spelling.len() as u32));
                self.lens.push(LONG);
                if code < 65_536 {
                    self.long_table[idx] = (u32::from(flags) << 16) | code;
                }
                (code, flags)
            };
            let suff = flags & 7;
            if suff >= 2 {
                self.suffix.push([dst, width, ((a as u32) << 8) | u32::from(suff)]);
            }
            if (flags >> 3) != 0 {
                self.interior.push([dst, width, code]);
            }
            code
        }
    }
}

#[inline(always)]
fn band(end: u32, dst: u32, code: u32) -> u64 {
    u64::from(end) | (u64::from(dst) << 20) | (u64::from(code) << 40)
}

/// out_scratch_flat.rs:727-866 seal loop (collect_meta on)
#[inline(never)]
fn seal_base(a: &[u32], tape: &Tape, thin: &[u32; 256], d: &mut Dict) {
    let mut id = next(a, 0, 0);
    let mut in_node = 0u32;
    let mut k = 0u32;
    for av in 0..256usize {
        d.cursors.push(d.bands.len());
        let end = k + thin[av];
        while k < end {
            let node_width = width(a, id);
            let node_word = word(a, id);
            let w = (end - k).min(node_width - in_node);
            assert!(w > 0);
            let dst = a[4 * id as usize + 1] + in_node;
            let (p, wlen) = tape.get(node_word);
            d.raw_mass += u64::from(w) * (wlen as u64 + 1);
            let code = if wlen == 0 { av as u32 } else { d.code_of(tape, p, wlen, av, dst, w) };
            d.bands.push(band(k + w, dst, code));
            in_node += w;
            k += w;
            if in_node == node_width {
                id = next(a, id, 0);
                in_node = 0;
            }
        }
    }
    assert_eq!(id, 0);
}

// ---------------------------------------------------------------- the pre-merge body
/// literal band: q start (original queue rank), r start (original R-rank), width, hole position in contracted
/// R-rank coordinates
#[derive(Clone, Copy, Default)]
struct Lit {
    q: u32,
    r: u32,
    w: u32,
    h: u32,
}

#[derive(Default)]
struct Pre {
    fimg: Vec<u32>, // F-order strip images: (rank, node-order index i, w) triples
    lits: Vec<Lit>,
    cum_a: Vec<u32>, // per d-gap (L order): literal rows up to the end of the gap
    cum_b: Vec<u32>, // per i-gap (F order): literal queue ranks up to the end of the gap
    thin2: Vec<u32>,
    node_of: Vec<u32>,
    lit_total: u32,
    pieces: u64,
    iters: u64,
}

/// the per-byte stable scatter of strip images (Open does it inside its domain loop)
#[inline(never)]
fn scatter(inp: &Input, pre: &mut Pre) {
    let ns = inp.ns;
    pre.fimg.clear();
    pre.fimg.resize(3 * ns, 0);
    let base = starts(&inp.thin);
    let mut write = starts(&inp.thick);
    for (i, sw) in inp.strips.chunks_exact(3).enumerate() {
        let c = (sw[2] & 255) as usize;
        let k = 3 * write[c] as usize;
        pre.fimg[k..k + 3].copy_from_slice(&[base[c] + sw[1], i as u32, sw[2] >> 8]);
        write[c] += 1;
    }
}

/// gap cursor: the next nonempty gap of a partition walk; (lo, hi) in rows, s = strip rows before the gap
#[derive(Clone, Copy)]
struct Gap {
    lo: u32,
    hi: u32,
    s: u32,
}

/// d-gaps in L order (rows between strips)
#[inline(always)]
fn next_dgap(strips: &[u32], n: u32, i: &mut usize, x: &mut u32, s: &mut u32) -> Gap {
    let ns = strips.len() / 3;
    while *i < ns {
        let from = strips[3 * *i];
        let w = strips[3 * *i + 2] >> 8;
        let g = Gap { lo: *x, hi: from, s: *s };
        *x = from + w;
        *s += w;
        *i += 1;
        if g.lo < g.hi {
            return g;
        }
    }
    if *i == ns {
        *i += 1;
        if *x < n {
            return Gap { lo: *x, hi: n, s: *s };
        }
    }
    Gap { lo: n, hi: n, s: *s }
}

/// i-gaps in F order (F rows between strip images); fimg = (rank, L index, w) triples in F order
#[inline(always)]
fn next_igap(fimg: &[u32], n: u32, m: u32, i: &mut usize, x: &mut u32, s: &mut u32) -> Gap {
    let ns = fimg.len() / 3;
    while *i < ns {
        let rank = fimg[3 * *i];
        let w = fimg[3 * *i + 2];
        let g = Gap { lo: *x + *s, hi: rank + *s, s: *s };
        *x = rank;
        *s += w;
        *i += 1;
        if g.lo < g.hi {
            return g;
        }
    }
    if *i == ns {
        *i += 1;
        if *x < m {
            return Gap { lo: *x + *s, hi: m + *s, s: *s };
        }
    }
    Gap { lo: n, hi: n, s: *s }
}

/// I6 merge: d-gaps (L order) x i-gaps (F order) in row coordinates. Emits the maximal literal bands (consecutive
/// queue ranks AND consecutive R-ranks, split at queue-byte boundaries), the cumulative literal count at the end of
/// every nonempty d-gap and i-gap, and the contracted thin counts.
#[inline(never)]
fn merge(inp: &Input, pre: &mut Pre) {
    let (n, m) = (inp.n, inp.m);
    pre.lits.clear();
    pre.cum_a.clear();
    pre.cum_b.clear();
    let qb = starts(&inp.thin);
    let mut byte = 0usize;
    let mut lit_total = 0u32;
    let mut lit_byte = [0u32; 256];
    let (mut ia, mut xa, mut sa) = (0usize, 0u32, 0u32);
    let (mut ib, mut xb, mut sb) = (0usize, 0u32, 0u32);
    let mut a = next_dgap(&inp.strips, n, &mut ia, &mut xa, &mut sa);
    let mut b = next_igap(&pre.fimg, n, m, &mut ib, &mut xb, &mut sb);
    let mut cur = Lit { q: u32::MAX, r: u32::MAX, w: 0, h: 0 };
    let mut have = false;
    while a.lo < n && b.lo < n {
        pre.iters += 1;
        if a.hi <= b.lo {
            pre.cum_a.push(lit_total);
            a = next_dgap(&inp.strips, n, &mut ia, &mut xa, &mut sa);
            continue;
        }
        if b.hi <= a.lo {
            pre.cum_b.push(lit_total);
            b = next_igap(&pre.fimg, n, m, &mut ib, &mut xb, &mut sb);
            continue;
        }
        let lo = a.lo.max(b.lo);
        let hi = a.hi.min(b.hi);
        pre.pieces += 1;
        let (mut q, mut r, mut w) = (lo - b.s, lo - a.s, hi - lo);
        while w > 0 {
            while byte < 255 && q >= qb[byte] + inp.thin[byte] {
                byte += 1;
            }
            let take = w.min(qb[byte] + inp.thin[byte] - q);
            if have && cur.q + cur.w == q && cur.r + cur.w == r && q != qb[byte] {
                cur.w += take;
            } else {
                if have {
                    pre.lits.push(cur);
                }
                cur = Lit { q, r, w: take, h: r - lit_total };
                have = true;
            }
            lit_byte[byte] += take;
            lit_total += take;
            q += take;
            r += take;
            w -= take;
        }
        if a.hi == hi {
            pre.cum_a.push(lit_total);
            a = next_dgap(&inp.strips, n, &mut ia, &mut xa, &mut sa);
        }
        if b.hi == hi {
            pre.cum_b.push(lit_total);
            b = next_igap(&pre.fimg, n, m, &mut ib, &mut xb, &mut sb);
        }
    }
    if have {
        pre.lits.push(cur);
    }
    while a.lo < n {
        pre.cum_a.push(lit_total);
        a = next_dgap(&inp.strips, n, &mut ia, &mut xa, &mut sa);
    }
    while b.lo < n {
        pre.cum_b.push(lit_total);
        b = next_igap(&pre.fimg, n, m, &mut ib, &mut xb, &mut sb);
    }
    pre.lit_total = lit_total;
    pre.thin2.clear();
    pre.thin2.extend((0..256).map(|c| inp.thin[c] - lit_byte[c]));
}

/// Contracted arena: Open's domain loop over strips (L order) with contracted positions, and Open's image loop
/// over the F-order images with contracted ranks; gaps that become empty emit nothing.
#[inline(never)]
fn arena_pre(inp: &Input, pre: &mut Pre, a: &mut [u32]) -> (u32, u32, u32, u32) {
    let ns = inp.ns;
    let lit_total = pre.lit_total;
    let n2 = inp.n - lit_total;
    let m2 = inp.m - lit_total;
    let most = 3 * ns + 3;
    assert!(most <= 65536 && a.len() >= 4 * most && m2 > 0);
    let (mut last, mut prv, mut tail) = (0u32, 0u32, 0u32);
    let (mut x, mut widest) = (0u32, 0u32);
    a[..4].fill(0);
    macro_rules! bottom {
        ($id:expr) => {{
            let nx = $id;
            a[4 * tail as usize + 1] = prv | (nx << 16);
            prv = tail;
            tail = nx;
        }};
    }
    macro_rules! emit {
        ($w:expr, $word:expr) => {{
            let w = $w;
            let id = last + 1;
            let off = 4 * id as usize;
            let top = last | ((id + 1) << 16);
            a[off..off + 4].copy_from_slice(&[top, 0, w, $word]);
            widest = widest.max(w);
            last = id;
        }};
    }
    // node id of each strip, indexed by L order (written here, read by the image loop)
    pre.node_of.clear();
    pre.node_of.resize(ns, 0);
    let mut g = 0usize;
    let mut off = 0u32; // literal rows before the current strip
    let mut xo = 0u32; // original end of the previous strip
    for (i, sw) in inp.strips.chunks_exact(3).enumerate() {
        let from = sw[0];
        let wb = sw[2];
        let c = (wb & 255) as u8;
        let w = wb >> 8;
        if xo < from {
            off = pre.cum_a[g];
            g += 1;
        }
        let f2 = from - off;
        assert!(f2 >= x);
        if x < f2 {
            emit!(f2 - x, 0);
            bottom!(last);
        }
        emit!(w, flat_atom(c));
        pre.node_of[i] = last;
        x = f2 + w;
        xo = from + w;
    }
    if x < n2 {
        emit!(n2 - x, 0);
        bottom!(last);
    }
    let domain_end = last;
    x = 0;
    let mut gb = 0usize;
    let mut offb = 0u32;
    let mut xr = 0u32; // original rank of the previous image
    for t in pre.fimg.chunks_exact(3) {
        let rank = t[0];
        if xr < rank {
            offb = pre.cum_b[gb];
            gb += 1;
        }
        let r2 = rank - offb;
        assert!(r2 >= x && r2 <= m2);
        if x < r2 {
            emit!(r2 - x, 0);
            bottom!(last);
        }
        let id = pre.node_of[t[1] as usize];
        assert!(id > 0 && id <= domain_end);
        bottom!(id);
        x = r2;
        xr = rank;
    }
    if x < m2 {
        emit!(m2 - x, 0);
        bottom!(last);
    }
    assert!(domain_end > 0 && domain_end < last && (last as usize) < most);
    a[0] = domain_end | ((domain_end + 1) << 16);
    a[4 * (domain_end + 1) as usize] &= !0xffff;
    a[4 * last as usize] = (a[4 * last as usize] & 0xffff) | (1 << 16);
    a[4] |= last;
    a[4 * domain_end as usize] &= 0xffff;
    a[4 * tail as usize + 1] = prv;
    a[1] |= tail;
    (last + 1, widest, n2, m2)
}

/// assign_bottom + un-contraction of R-ranks: a node at contracted bottom c starts at c + (literal widths of the
/// holes at positions <= c); front and back hole pointers move monotonically with the two-ended walk.
#[inline(never)]
fn assign_bottom_pre(a: &mut [u32], rows: u32, lits: &[Lit]) {
    let nl = lits.len();
    let total: u32 = lits.iter().map(|l| l.w).sum();
    let (mut f, mut off_f) = (0usize, 0u32);
    let (mut g, mut off_b) = (nl, total);
    let mut first = next(a, 0, 1);
    let mut last = prev(a, 0, 1);
    let (mut lo, mut hi) = (0u32, rows);
    while first != last {
        let nx = next(a, first, 1);
        let pv = prev(a, last, 1);
        let w = width(a, first);
        hi -= width(a, last);
        while f < nl && lits[f].h <= lo {
            off_f += lits[f].w;
            f += 1;
        }
        while g > 0 && lits[g - 1].h > hi {
            off_b -= lits[g - 1].w;
            g -= 1;
        }
        a[4 * first as usize + 1] = lo + off_f;
        a[4 * last as usize + 1] = hi + off_b;
        lo += w;
        if nx == last {
            assert_eq!(lo, hi);
            return;
        }
        first = nx;
        last = pv;
    }
    if first != 0 {
        while f < nl && lits[f].h <= lo {
            off_f += lits[f].w;
            f += 1;
        }
        a[4 * first as usize + 1] = lo + off_f;
        lo += width(a, first);
    }
    assert_eq!(lo, hi);
}

/// seal with the literal bands interleaved in queue order (original coordinates). A non-literal piece that would
/// overrun the next literal band or carry an empty word is refused (returns false: fall back to Open).
#[inline(never)]
fn seal_pre(a: &[u32], tape: &Tape, thin: &[u32; 256], lits: &[Lit], d: &mut Dict) -> bool {
    let mut id = next(a, 0, 0);
    let mut in_node = 0u32;
    let mut k = 0u32;
    let mut lb = 0usize;
    let nl = lits.len();
    let mut lq = if nl > 0 { lits[0].q } else { u32::MAX };
    for av in 0..256usize {
        d.cursors.push(d.bands.len());
        let end = k + thin[av];
        while k < end {
            if k == lq {
                let l = lits[lb];
                if l.w == 0 || k + l.w > end {
                    return false;
                }
                d.raw_mass += u64::from(l.w);
                d.bands.push(band(k + l.w, l.r, av as u32));
                k += l.w;
                lb += 1;
                lq = if lb < nl { lits[lb].q } else { u32::MAX };
                continue;
            }
            let node_width = width(a, id);
            let node_word = word(a, id);
            let w = (end - k).min(node_width - in_node);
            let (p, wlen) = tape.get(node_word);
            if w == 0 || wlen == 0 || k + w > lq {
                return false;
            }
            let dst = a[4 * id as usize + 1] + in_node;
            d.raw_mass += u64::from(w) * (wlen as u64 + 1);
            let code = d.code_of(tape, p, wlen, av, dst, w);
            d.bands.push(band(k + w, dst, code));
            in_node += w;
            k += w;
            if in_node == node_width {
                id = next(a, id, 0);
                in_node = 0;
            }
        }
    }
    id == 0 && lb == nl
}

// ---------------------------------------------------------------- the pre-merge body, tuned form (pre2)
const NSMAX: usize = 22_000;

/// buffers sized once per worker (no per-block zero fill); every slot read is written first in the same block
struct Pre2 {
    a: Vec<[u32; 3]>,    // d-gaps (lo, hi, s) in L order
    b: Vec<[u32; 3]>,    // i-gaps (lo, hi, s) in F order
    fimg: Vec<[u32; 3]>, // F-order images (rank, L index, w)
    pieces: Vec<[u32; 3]>,
    cum_a: Vec<u32>, // cum_a[g] = literal rows up to the end of d-gap g-1 (cum_a[0] = 0)
    cum_b: Vec<u32>,
    lits: Vec<Lit>, // lits[0] is a sentinel; bands are lits[1..nl]
    nl: usize,
    node_of: Vec<u32>,
    na: usize,
    nb: usize,
    np: usize,
    lit_total: u32,
    iters: u64,
}

impl Pre2 {
    fn new() -> Self {
        Pre2 {
            a: vec![[0; 3]; M16 + 1],
            b: vec![[0; 3]; M16 + 1],
            fimg: vec![[0; 3]; NSMAX],
            pieces: vec![[0; 3]; M16 + 1],
            cum_a: vec![0; M16 + 1],
            cum_b: vec![0; M16 + 1],
            lits: vec![Lit::default(); 2 * NSMAX + 8],
            nl: 0,
            node_of: vec![0; NSMAX],
            na: 0,
            nb: 0,
            np: 0,
            lit_total: 0,
            iters: 0,
        }
    }
}

/// P1 (L order over strips): nonempty d-gaps (branch-free append) and the per-byte image scatter Open does in its
/// domain loop.
#[inline(never)]
fn p1_dgaps_scatter(inp: &Input, p: &mut Pre2) {
    let (n, ns) = (inp.n, inp.ns);
    assert!(ns <= NSMAX && inp.strips.len() == 3 * ns);
    let base = starts(&inp.thin);
    let mut write = starts(&inp.thick);
    let Pre2 { a, fimg, .. } = p;
    let a = &mut a[..ns + 1];
    let fimg = &mut fimg[..ns];
    let (mut x, mut s, mut na) = (0u32, 0u32, 0usize);
    for (i, sw) in inp.strips.chunks_exact(3).enumerate() {
        let (from, tb, wb) = (sw[0], sw[1], sw[2]);
        let c = (wb & 255) as usize;
        let w = wb >> 8;
        assert!(from >= x && from <= n && w <= n - from);
        a[na] = [x, from, s];
        na += usize::from(x < from);
        let k = write[c] as usize;
        fimg[k] = [base[c] + tb, i as u32, w];
        write[c] += 1;
        x = from + w;
        s += w;
    }
    a[na] = [x, n, s];
    na += usize::from(x < n);
    p.na = na;
}

/// P2 (F order over images): nonempty i-gaps in F rows.
#[inline(never)]
fn p2_igaps(inp: &Input, p: &mut Pre2) {
    let (m, ns) = (inp.m, inp.ns);
    let Pre2 { b, fimg, .. } = p;
    let b = &mut b[..ns + 1];
    let (mut x, mut s, mut nb) = (0u32, 0u32, 0usize);
    for &[rank, _i, w] in &fimg[..ns] {
        assert!(rank >= x && rank <= m);
        b[nb] = [x + s, rank + s, s];
        nb += usize::from(x < rank);
        x = rank;
        s += w;
    }
    b[nb] = [x + s, m + s, s];
    nb += usize::from(x < m);
    p.nb = nb;
}

/// P3: branch-free two-pointer intersection of the d-gap and i-gap lists; pieces (q, r, w) and per-gap
/// cumulative literal counts (cum_a[g] = literal rows in d-gaps before g; likewise cum_b).
#[inline(never)]
fn p3_merge(p: &mut Pre2) {
    let (na, nb) = (p.na, p.nb);
    let Pre2 { a, b, cum_a, cum_b, pieces, .. } = p;
    let a = &a[..na];
    let b = &b[..nb];
    let cum_a = &mut cum_a[..na + 1];
    let cum_b = &mut cum_b[..nb + 1];
    let pieces = &mut pieces[..na + nb + 1];
    let (mut i, mut j, mut np, mut lit, mut it) = (0usize, 0usize, 0usize, 0u32, 0u64);
    cum_a[0] = 0;
    cum_b[0] = 0;
    while i < na && j < nb {
        let [alo, ahi, as_] = a[i];
        let [blo, bhi, bs] = b[j];
        let lo = alo.max(blo);
        let hi = ahi.min(bhi);
        let w = hi.saturating_sub(lo);
        pieces[np] = [lo.wrapping_sub(bs), lo.wrapping_sub(as_), w];
        np += usize::from(w > 0);
        lit += w;
        cum_a[i + 1] = lit;
        cum_b[j + 1] = lit;
        i += usize::from(ahi <= bhi);
        j += usize::from(bhi <= ahi);
        it += 1;
    }
    cum_a[i + 1..].fill(lit);
    cum_b[j + 1..].fill(lit);
    p.np = np;
    p.lit_total = lit;
    p.iters = it;
}

/// P3, tuned form: the same merge with power-of-two masked indices (bounds checks elided in safe code; every index
/// is < na + nb + 1 <= 2 * NSMAX + 3 < 65536 by the loop bounds, so the masks never change a value) and no
/// diagnostic counter in the loop.
const M16: usize = 65535;
#[inline(never)]
fn p3_merge_m(p: &mut Pre2) {
    let (na, nb) = (p.na, p.nb);
    assert!(na + nb + 1 <= M16 && p.a.len() > M16 && p.b.len() > M16 && p.pieces.len() > M16);
    assert!(p.cum_a.len() > M16 && p.cum_b.len() > M16);
    let Pre2 { a, b, cum_a, cum_b, pieces, .. } = p;
    let (a, b) = (&a[..=M16], &b[..=M16]);
    let (cum_a, cum_b, pieces) = (&mut cum_a[..=M16], &mut cum_b[..=M16], &mut pieces[..=M16]);
    let (mut i, mut j, mut np, mut lit) = (0usize, 0usize, 0usize, 0u32);
    cum_a[0] = 0;
    cum_b[0] = 0;
    while i < na && j < nb {
        let [alo, ahi, as_] = a[i & M16];
        let [blo, bhi, bs] = b[j & M16];
        let lo = alo.max(blo);
        let w = ahi.min(bhi).saturating_sub(lo);
        pieces[np & M16] = [lo.wrapping_sub(bs), lo.wrapping_sub(as_), w];
        np += usize::from(w > 0);
        lit += w;
        cum_a[(i + 1) & M16] = lit;
        cum_b[(j + 1) & M16] = lit;
        i += usize::from(ahi <= bhi);
        j += usize::from(bhi <= ahi);
    }
    cum_a[i + 1..=na].fill(lit);
    cum_b[j + 1..=nb].fill(lit);
    p.np = np;
    p.lit_total = lit;
    p.iters = 0;
}

/// P4: pieces -> maximal literal bands (consecutive q and r, not across a queue-byte start), split at queue-byte
/// ends; hole positions in contracted R-rank coordinates; contracted thin counts.
#[inline(never)]
fn p4_coalesce(inp: &Input, p: &mut Pre2, thin2: &mut [u32; 256]) {
    let qb = starts(&inp.thin);
    let np = p.np;
    let Pre2 { pieces, lits, .. } = p;
    let lits = &mut lits[..2 * np + 2];
    let mut byte = 0usize;
    let mut qend = inp.thin[0];
    let mut lit_before = 0u32;
    let mut nl = 1usize;
    lits[0] = Lit { q: u32::MAX / 2, r: u32::MAX / 2, w: 0, h: 0 };
    *thin2 = inp.thin;
    for &[mut q, mut r, mut w] in &pieces[..np] {
        while w > 0 {
            while q >= qend {
                byte += 1;
                qend = qb[byte] + inp.thin[byte];
            }
            let take = w.min(qend - q);
            let last = lits[nl - 1];
            let cont = (last.q + last.w == q) & (last.r + last.w == r) & (q != qb[byte]);
            let slot = nl - usize::from(cont);
            lits[slot] = if cont { Lit { w: last.w + take, ..last } } else { Lit { q, r, w: take, h: r - lit_before } };
            nl = slot + 1;
            thin2[byte] -= take;
            lit_before += take;
            q += take;
            r += take;
            w -= take;
        }
    }
    p.nl = nl;
}

/// P5: Open's arena loops (retained.rs:59) on contracted coordinates read from the merge; no scatter here.
#[inline(never)]
fn arena_pre2(inp: &Input, p: &mut Pre2, a: &mut [u32]) -> (u32, u32, u32, u32) {
    let ns = inp.ns;
    let n2 = inp.n - p.lit_total;
    let m2 = inp.m - p.lit_total;
    let most = 3 * ns + 3;
    assert!(most <= 65536 && a.len() >= 4 * most && m2 > 0);
    let (mut last, mut prv, mut tail) = (0u32, 0u32, 0u32);
    let (mut x, mut widest) = (0u32, 0u32);
    a[..4].fill(0);
    macro_rules! bottom {
        ($id:expr) => {{
            let nx = $id;
            a[4 * tail as usize + 1] = prv | (nx << 16);
            prv = tail;
            tail = nx;
        }};
    }
    macro_rules! emit {
        ($w:expr, $word:expr) => {{
            let w = $w;
            let id = last + 1;
            let off = 4 * id as usize;
            let top = last | ((id + 1) << 16);
            a[off..off + 4].copy_from_slice(&[top, 0, w, $word]);
            widest = widest.max(w);
            last = id;
        }};
    }
    let Pre2 { cum_a, cum_b, fimg, node_of, na, nb, .. } = p;
    let cum_a = &cum_a[..*na + 1];
    let cum_b = &cum_b[..*nb + 1];
    let node_of = &mut node_of[..ns];
    // g = nonempty d-gaps so far, from the original coordinates (xo); the contracted position is from - cum_a[g]
    let (mut xo, mut g) = (0u32, 0usize);
    for (i, sw) in inp.strips.chunks_exact(3).enumerate() {
        let (from, wb) = (sw[0], sw[2]);
        let w = wb >> 8;
        g += usize::from(xo < from);
        let f2 = from - cum_a[g];
        assert!(f2 >= x);
        if x < f2 {
            emit!(f2 - x, 0);
            bottom!(last);
        }
        emit!(w, flat_atom((wb & 255) as u8));
        node_of[i] = last;
        x = f2 + w;
        xo = from + w;
    }
    if x < n2 {
        emit!(n2 - x, 0);
        bottom!(last);
    }
    let domain_end = last;
    x = 0;
    let (mut xo, mut g) = (0u32, 0usize);
    for &[rank, li, _w] in &fimg[..ns] {
        g += usize::from(xo < rank);
        let r2 = rank - cum_b[g];
        assert!(r2 >= x && r2 <= m2);
        if x < r2 {
            emit!(r2 - x, 0);
            bottom!(last);
        }
        let id = node_of[li as usize];
        assert!(id > 0 && id <= domain_end);
        bottom!(id);
        x = r2;
        xo = rank;
    }
    if x < m2 {
        emit!(m2 - x, 0);
        bottom!(last);
    }
    assert!(domain_end > 0 && domain_end < last && (last as usize) < most);
    a[0] = domain_end | ((domain_end + 1) << 16);
    a[4 * (domain_end + 1) as usize] &= !0xffff;
    a[4 * last as usize] = (a[4 * last as usize] & 0xffff) | (1 << 16);
    a[4] |= last;
    a[4 * domain_end as usize] &= 0xffff;
    a[4 * tail as usize + 1] = prv;
    a[1] |= tail;
    (last + 1, widest, n2, m2)
}

// ---------------------------------------------------------------- drivers and checks
struct Work {
    edges: Vec<u32>,
    image: Vec<u32>,
    tape: Tape,
    dict: Dict,
    pre: Pre,
    pre2: Pre2,
    thin2: [u32; 256],
}

impl Work {
    fn new() -> Self {
        Work {
            edges: vec![0u32; 4 * 65536 + 16],
            image: vec![0u32; 2 * 22000],
            tape: Tape::new(),
            dict: Dict::default(),
            pre: Pre::default(),
            pre2: Pre2::new(),
            thin2: [0; 256],
        }
    }
}

#[derive(Default, Debug)]
struct Out {
    nodes: u32,
    st: ElimStats,
    bands: usize,
    lits: usize,
    pieces: u64,
    iters: u64,
    ok: bool,
}

fn run_base(inp: &Input, w: &mut Work) -> Out {
    w.tape.reset();
    let (nodes, _widest) = arena_base(inp, &mut w.image, &mut w.edges);
    let st = eliminate(&mut w.edges, &mut w.tape, inp.n);
    assert!(!w.tape.failed);
    assign_bottom(&mut w.edges, inp.m);
    w.dict.reset();
    seal_base(&w.edges, &w.tape, &inp.thin, &mut w.dict);
    Out { nodes, st, bands: w.dict.bands.len(), ok: true, ..Default::default() }
}

fn run_pre(inp: &Input, w: &mut Work) -> Out {
    w.tape.reset();
    w.pre.pieces = 0;
    w.pre.iters = 0;
    scatter(inp, &mut w.pre);
    merge(inp, &mut w.pre);
    let (nodes, _widest, n2, m2) = arena_pre(inp, &mut w.pre, &mut w.edges);
    let st = eliminate(&mut w.edges, &mut w.tape, n2);
    assert!(!w.tape.failed);
    assign_bottom_pre(&mut w.edges, m2, &w.pre.lits);
    w.dict.reset();
    let thin = inp.thin;
    let ok = seal_pre(&w.edges, &w.tape, &thin, &w.pre.lits, &mut w.dict);
    Out {
        nodes,
        st,
        bands: w.dict.bands.len(),
        lits: w.pre.lits.len(),
        pieces: w.pre.pieces,
        iters: w.pre.iters,
        ok,
    }
}

fn run_pre2(inp: &Input, w: &mut Work) -> Out {
    w.tape.reset();
    p1_dgaps_scatter(inp, &mut w.pre2);
    p2_igaps(inp, &mut w.pre2);
    p3_merge(&mut w.pre2);
    p4_coalesce(inp, &mut w.pre2, &mut w.thin2);
    let (nodes, _widest, n2, m2) = arena_pre2(inp, &mut w.pre2, &mut w.edges);
    let st = eliminate(&mut w.edges, &mut w.tape, n2);
    assert!(!w.tape.failed);
    let nl = w.pre2.nl;
    assign_bottom_pre(&mut w.edges, m2, &w.pre2.lits[1..nl]);
    w.dict.reset();
    let thin = inp.thin;
    let ok = seal_pre(&w.edges, &w.tape, &thin, &w.pre2.lits[1..nl], &mut w.dict);
    Out {
        nodes,
        st,
        bands: w.dict.bands.len(),
        lits: nl - 1,
        pieces: w.pre2.np as u64,
        iters: w.pre2.iters,
        ok,
    }
}

fn run_pre3(inp: &Input, w: &mut Work) -> Out {
    w.tape.reset();
    p1_dgaps_scatter(inp, &mut w.pre2);
    p2_igaps(inp, &mut w.pre2);
    p3_merge_m(&mut w.pre2);
    p4_coalesce(inp, &mut w.pre2, &mut w.thin2);
    let (nodes, _widest, n2, m2) = arena_pre2(inp, &mut w.pre2, &mut w.edges);
    let st = eliminate(&mut w.edges, &mut w.tape, n2);
    assert!(!w.tape.failed);
    let nl = w.pre2.nl;
    assign_bottom_pre(&mut w.edges, m2, &w.pre2.lits[1..nl]);
    w.dict.reset();
    let thin = inp.thin;
    let ok = seal_pre(&w.edges, &w.tape, &thin, &w.pre2.lits[1..nl], &mut w.dict);
    Out {
        nodes,
        st,
        bands: w.dict.bands.len(),
        lits: nl - 1,
        pieces: w.pre2.np as u64,
        iters: w.pre2.iters,
        ok,
    }
}

/// ceiling instrument (not a body): the contracted strip list handed over for free, so `arena_base` runs on it
/// unchanged. Built from the merge outputs outside the measured functions.
#[inline(never)]
fn make_contracted(inp: &Input, p: &Pre2, thin2: &[u32; 256]) -> Input {
    let ns = inp.ns;
    let base2 = starts(thin2);
    let mut strips = inp.strips.clone();
    let (mut xo, mut g) = (0u32, 0usize);
    for sw in strips.chunks_exact_mut(3) {
        let from = sw[0];
        g += usize::from(xo < from);
        sw[0] = from - p.cum_a[g];
        xo = from + (sw[2] >> 8);
    }
    let (mut xo, mut g) = (0u32, 0usize);
    for &[rank, li, _w] in &p.fimg[..ns] {
        g += usize::from(xo < rank);
        let r2 = rank - p.cum_b[g];
        let c = (strips[3 * li as usize + 2] & 255) as usize;
        strips[3 * li as usize + 1] = r2 - base2[c];
        xo = rank;
    }
    Input { n: inp.n - p.lit_total, m: inp.m - p.lit_total, ns, thin: *thin2, thick: inp.thick, strips }
}

fn run_ceil(inp: &Input, w: &mut Work) -> Out {
    w.tape.reset();
    p1_dgaps_scatter(inp, &mut w.pre2);
    p2_igaps(inp, &mut w.pre2);
    p3_merge(&mut w.pre2);
    p4_coalesce(inp, &mut w.pre2, &mut w.thin2);
    let inp2 = make_contracted(inp, &w.pre2, &w.thin2);
    let (nodes, _widest) = arena_base(&inp2, &mut w.image, &mut w.edges);
    let st = eliminate(&mut w.edges, &mut w.tape, inp2.n);
    assert!(!w.tape.failed);
    let nl = w.pre2.nl;
    assign_bottom_pre(&mut w.edges, inp2.m, &w.pre2.lits[1..nl]);
    w.dict.reset();
    let thin = inp.thin;
    let ok = seal_pre(&w.edges, &w.tape, &thin, &w.pre2.lits[1..nl], &mut w.dict);
    Out { nodes, st, bands: w.dict.bands.len(), lits: nl - 1, pieces: w.pre2.np as u64, iters: w.pre2.iters, ok }
}

/// per queue rank: (dst, code) and the spelled word hash/length, from the bands + dictionary
fn expand(d: &Dict, m: u32, thin: &[u32; 256]) -> (Vec<u32>, Vec<u32>, Vec<u32>, Vec<u32>) {
    let mut dst = vec![u32::MAX; m as usize];
    let mut code = vec![u32::MAX; m as usize];
    let mut wl = vec![0u32; m as usize];
    let mut wh = vec![0u32; m as usize];
    let qb = starts(thin);
    let mut k = 0u32;
    let mut byte = 0usize;
    for &b in &d.bands {
        let end = (b & 0xFFFFF) as u32;
        let ds = ((b >> 20) & 0xFFFFF) as u32;
        let c = (b >> 40) as u32;
        while byte < 255 && k >= qb[byte] + thin[byte] {
            byte += 1;
        }
        let bytes: Vec<u8> = if c < 256 {
            vec![c as u8]
        } else if d.lens[c as usize] == LONG {
            let s = &d.inline16[c as usize];
            let a0 = u32::from_le_bytes(s[..4].try_into().unwrap()) as usize;
            let a1 = u32::from_le_bytes(s[4..8].try_into().unwrap()) as usize;
            d.spelling[a0..a1].to_vec()
        } else {
            d.inline16[c as usize][..d.lens[c as usize] as usize].to_vec()
        };
        let mut h = 0u64;
        for &x in &bytes {
            h = (h * HB + u64::from(x)) % HP;
        }
        for q in k..end {
            dst[q as usize] = ds + (q - k);
            code[q as usize] = c;
            wl[q as usize] = bytes.len() as u32 - 1;
            wh[q as usize] = h as u32;
        }
        k = end;
    }
    assert_eq!(k, m);
    (dst, code, wl, wh)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args[1].as_str();
    let dir = args[2].as_str();
    let ids: Vec<u32> = args[3..].iter().map(|s| s.parse().unwrap()).collect();
    let inputs: Vec<Input> = ids.iter().map(|&i| load(dir, i)).collect();
    let mut w = Work::new();
    let mut acc = 0u64;
    for (inp, &id) in inputs.iter().zip(&ids) {
        match mode {
            "setup" => acc += u64::from(inp.n),
            "base" => acc += run_base(inp, &mut w).bands as u64,
            "pre" => acc += run_pre(inp, &mut w).bands as u64,
            "pre2" => acc += run_pre2(inp, &mut w).bands as u64,
            "ceil" => acc += run_ceil(inp, &mut w).bands as u64,
            "pre3" => acc += run_pre3(inp, &mut w).bands as u64,
            "both" => {
                acc += run_base(inp, &mut w).bands as u64;
                acc += run_pre(inp, &mut w).bands as u64;
            }
            "check" => {
                let ob = run_base(inp, &mut w);
                let (d0, c0, l0, h0) = expand(&w.dict, inp.m, &inp.thin);
                let base_dict_len = w.dict.lens.len();
                let op = run_pre(inp, &mut w);
                assert!(op.ok, "seal_pre refused block {id}");
                let (d1, c1, l1, h1) = expand(&w.dict, inp.m, &inp.thin);
                let o2 = run_pre2(inp, &mut w);
                assert!(o2.ok, "seal_pre (pre2) refused block {id}");
                let (d2, c2, l2, h2) = expand(&w.dict, inp.m, &inp.thin);
                let bad2 = (0..inp.m as usize).filter(|&q| d0[q] != d2[q] || c0[q] != c2[q] || l0[q] != l2[q] || h0[q] != h2[q]).count();
                let o4 = run_pre3(inp, &mut w);
                assert!(o4.ok && o4.st.steps == op.st.steps && o4.nodes == op.nodes && o4.bands == op.bands);
                let (d4, c4, l4, h4) = expand(&w.dict, inp.m, &inp.thin);
                let bad2 = bad2 + (0..inp.m as usize).filter(|&q| d0[q] != d4[q] || c0[q] != c4[q] || l0[q] != l4[q] || h0[q] != h4[q]).count();
                let o3 = run_ceil(inp, &mut w);
                assert!(o3.ok && o3.st.steps == op.st.steps && o3.nodes == op.nodes && o3.bands == op.bands);
                let (d3, c3, l3, h3) = expand(&w.dict, inp.m, &inp.thin);
                let bad2 = bad2 + (0..inp.m as usize).filter(|&q| d0[q] != d3[q] || c0[q] != c3[q] || l0[q] != l3[q] || h0[q] != h3[q]).count();
                assert!(o2.st.steps == op.st.steps && o2.nodes == op.nodes && o2.bands == op.bands && o2.lits == op.lits);
                let orc = rd(&format!("{dir}/b{id:04}.oracle"));
                let m = inp.m as usize;
                let (od, ol, oh) = (&orc[..m], &orc[m..2 * m], &orc[2 * m..3 * m]);
                let bad0 = (0..m).filter(|&q| d0[q] != od[q] || l0[q] != ol[q] || h0[q] != oh[q]).count();
                let bad1 = (0..m).filter(|&q| d1[q] != od[q] || l1[q] != ol[q] || h1[q] != oh[q]).count();
                let badx = (0..m).filter(|&q| d0[q] != d1[q] || c0[q] != c1[q]).count();
                println!(
                    "{{\"id\":{id},\"nodes\":{},\"steps\":{},\"bot\":{},\"top\":{},\"eq\":{},\"joins\":{},\"bands\":{},\
\"dict\":{},\"c_nodes\":{},\"c_steps\":{},\"c_bands\":{},\"c_dict\":{},\"lits\":{},\"pieces\":{},\"iters\":{},\
\"bad_base_vs_oracle\":{bad0},\"bad_pre_vs_oracle\":{bad1},\"bad_pre_vs_base\":{badx},\"bad_pre2_vs_base\":{bad2},\"pre2_iters\":{}}}",
                    ob.nodes - 1,
                    ob.st.steps,
                    ob.st.bot,
                    ob.st.top,
                    ob.st.eq,
                    ob.st.joins,
                    ob.bands,
                    base_dict_len,
                    op.nodes - 1,
                    op.st.steps,
                    op.bands,
                    w.dict.lens.len(),
                    op.lits,
                    op.pieces,
                    op.iters,
                    o2.iters
                );
            }
            _ => panic!("mode"),
        }
    }
    println!("acc {acc}");
}
