//! cmo-check: independent E0 re-derivation for the adversarial check of waves/W2/cables-multi-offset.md.
//! Written from the mechanism description (MODEL, W1 TBC, W2 S4), not from the inventor's mo-census.
//!
//! ANALYSIS ORACLE: reads the captures' L, T and sa (u32 LE) to build Open's retained-rank link map.
//!   retained rows = rows of maximal L runs of width <= 16, plus the primary row; rank = row-order index;
//!   tour = retained ranks in text-position order; nxt[x] = the next rank on the tour (cyclic);
//!   word(x) = T[pos(x) .. pos(nxt x)) (the last word ends at n; the primary has pos 0).
//! Equality is WORD equality (byte compare). Open's code equality differs from it only where two adjacent
//! ranks with equal short words sit in different seal bands (the inventor measured 259 of 5.8 M twin bits).
//!
//! twin[x]  = word(x) == word(x+1) && nxt[x+1] == nxt[x] + 1        (x + 1 < m)
//! text frame: twin cleared at root-1, root.  lane frame: also at every anchor a and a-1.
//! chain(a, c) = all twin bits in [min, max) set  =>  word(a) == word(c) and nxt[c] - nxt[a] == c - a.
//!
//! Simulations (theta = minimum visits an event):
//!   text  : one lane in text order; at each target r every WALKED partner r +- d (1..15) whose chain holds is
//!           extended (every source visit must itself be walked: BEST_STRICT); the longest wins.
//!           MO: at a chain break of pair (s, t), if word(s) == word(t) the visit is copied and the event goes on
//!           at d' = nxt[t] - nxt[s] when 1 <= |d'| <= 15, else it ends after this visit (resume nxt[t]).
//!   lanes : Open's chase schedule as described in map/open-route.md s2.7: 96 anchors (root + i*m/96) % m,
//!           12 lanes (8 if m <= 65,536), 32-step quanta, a lane that reaches an anchor idles to the quantum end
//!           and then takes the next unstarted segment. Walker-side stacks per offset; a stack that ends with
//!           h >= theta and an unvisited target start registers a record (longer wins); a lane that reaches a
//!           recorded rank copies the h visits in one tick and resumes at the record's rank.
//!           MO: a breaking stack with h >= hp probes (word compare) and continues at the new offset.
//! Every executed copy is verified: target ranks unvisited, words equal to the source's at every step,
//! resume == the target's real next rank; taken == m and all ranks visited once are asserted per variant.
//! RLE1: count bytes are located by the RLE1 parse of T (4 equal bytes then a count byte). A rank whose word
//! holds a count byte is "edited" (edited_length gives it a fresh code AFTER wiring). A copy is an RLE1
//! "hazard" if source and target words differ in count-byte placement (decoded output would differ).
//!
//! Usage: cmo-check DATA SSET THREADS ID...     (JSON per block). HELD ids need CMO_ALLOW_HELD=1.
//! Env: CMO_TEXT="so:1,so:8,mo:8,..." CMO_LANES="so:8,mo:32:28,..." (mo:hp:theta), CMO_SMALL=dir (synthetic).
use std::env;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

fn rd(path: &str) -> Vec<u8> {
    fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}
fn rd_u32(path: &str) -> Vec<u32> {
    rd(path).chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

struct Frame {
    n: usize,
    m: usize,
    root: usize,
    t: Vec<u8>,
    pos: Vec<u32>,
    vis: Vec<u32>,
    vidx: Vec<u32>,
    nxt: Vec<u32>,
    wlen: Vec<u32>,
    cum_text: Vec<u32>,
    cum_lane: Vec<u32>,
    anchor: Vec<bool>,
    flag_cum: Vec<u32>, // prefix sums of RLE1 count-byte flags over text positions
    edited: Vec<bool>,
    rle_clear: bool,
    twins_text: u64,
    twins_lane: u64,
    weq_pairs: u64,
    tw_edited: u64,
}

impl Frame {
    fn build(n: usize, p: usize, l: &[u8], t: Vec<u8>, sa: &[u32]) -> Frame {
        assert_eq!(l.len(), n);
        assert_eq!(t.len(), n);
        assert_eq!(sa.len(), n);
        // retained rows
        let mut keep = vec![false; n];
        let mut i = 0;
        while i < n {
            let mut j = i + 1;
            while j < n && l[j] == l[i] {
                j += 1;
            }
            if j - i <= 16 {
                for k in i..j {
                    keep[k] = true;
                }
            }
            i = j;
        }
        keep[p] = true;
        let rows: Vec<usize> = (0..n).filter(|&x| keep[x]).collect();
        let m = rows.len();
        let pos: Vec<u32> = rows.iter().map(|&r| sa[r]).collect();
        assert_eq!(sa[p], 0, "primary row must be text position 0");
        let root = rows.binary_search(&p).unwrap();
        // tour: ranks by text position
        let mut at_pos = vec![u32::MAX; n];
        for (r, &ps) in pos.iter().enumerate() {
            assert!(at_pos[ps as usize] == u32::MAX);
            at_pos[ps as usize] = r as u32;
        }
        let vis: Vec<u32> = at_pos.iter().copied().filter(|&x| x != u32::MAX).collect();
        assert_eq!(vis.len(), m);
        assert_eq!(vis[0] as usize, root);
        let mut nxt = vec![0u32; m];
        let mut wlen = vec![0u32; m];
        for k in 0..m {
            let r = vis[k] as usize;
            let nr = vis[(k + 1) % m];
            nxt[r] = nr;
            let e = if k + 1 < m { pos[nr as usize] as usize } else { n };
            wlen[r] = (e - pos[r] as usize) as u32;
        }
        // CMO_CORRUPT=k: k pseudo-random transpositions of link targets (a permutation with several cycles,
        // the only malformed shape a code-bounded, once-written link table can take); words stay with sources.
        let corrupt: u64 = env::var("CMO_CORRUPT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15 ^ (n as u64) ^ ((p as u64) << 20);
        for _ in 0..corrupt {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let a = ((seed >> 33) % m as u64) as usize;
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let b = ((seed >> 33) % m as u64) as usize;
            nxt.swap(a, b);
        }
        // RLE1 count bytes
        let mut flag = vec![false; n];
        let (mut run, mut prev) = (0u32, -1i32);
        for x in 0..n {
            if run == 4 {
                flag[x] = true;
                run = 0;
                prev = -1;
                continue;
            }
            let b = t[x] as i32;
            if b == prev {
                run += 1;
            } else {
                run = 1;
                prev = b;
            }
        }
        let mut flag_cum = vec![0u32; n + 1];
        for x in 0..n {
            flag_cum[x + 1] = flag_cum[x] + flag[x] as u32;
        }
        let edited: Vec<bool> = (0..m)
            .map(|r| {
                let a = pos[r] as usize;
                flag_cum[a + wlen[r] as usize] > flag_cum[a]
            })
            .collect();
        let mut vidx = vec![0u32; m];
        for (k, &r) in vis.iter().enumerate() {
            vidx[r as usize] = k as u32;
        }
        let mut f = Frame {
            n,
            m,
            root,
            t,
            pos,
            vis,
            vidx,
            nxt,
            wlen,
            cum_text: vec![],
            cum_lane: vec![],
            anchor: vec![false; m],
            flag_cum,
            edited,
            rle_clear: env::var("CMO_RLE_CLEAR").map(|v| v == "1").unwrap_or(false),
            twins_text: 0,
            twins_lane: 0,
            weq_pairs: 0,
            tw_edited: 0,
        };
        let mut tw = vec![false; m];
        for x in 0..m.saturating_sub(1) {
            if f.weq(x, x + 1) {
                f.weq_pairs += 1;
                if f.nxt[x + 1] == f.nxt[x].wrapping_add(1) {
                    tw[x] = true;
                }
            }
        }
        for x in [root as i64 - 1, root as i64] {
            if x >= 0 {
                tw[x as usize] = false;
            }
        }
        // CMO_RLE_CLEAR=1: edited_length gives every rank holding an RLE1 count byte a fresh code after
        // wiring, so a twin bit computed in the wiring fill must be cleared on both sides of such a rank.
        if f.rle_clear {
            for x in 0..m {
                if f.edited[x] {
                    tw[x] = false;
                    if x > 0 {
                        tw[x - 1] = false;
                    }
                }
            }
        }
        f.twins_text = tw.iter().filter(|&&b| b).count() as u64;
        f.tw_edited = (0..m.saturating_sub(1)).filter(|&x| tw[x] && (f.edited[x] || f.edited[x + 1])).count() as u64;
        f.cum_text = cum(&tw);
        for i in 0..96usize {
            let a = (root + i * m / 96) % m;
            f.anchor[a] = true;
            tw[a] = false;
            if a > 0 {
                tw[a - 1] = false;
            }
        }
        f.twins_lane = tw.iter().filter(|&&b| b).count() as u64;
        f.cum_lane = cum(&tw);
        f
    }
    #[inline]
    fn weq(&self, a: usize, b: usize) -> bool {
        let la = self.wlen[a] as usize;
        if la != self.wlen[b] as usize {
            return false;
        }
        let pa = self.pos[a] as usize;
        let pb = self.pos[b] as usize;
        self.t[pa..pa + la] == self.t[pb..pb + la]
    }
    #[inline]
    fn chain(cum: &[u32], a: usize, c: usize) -> bool {
        let (lo, hi) = if a < c { (a, c) } else { (c, a) };
        cum[hi] - cum[lo] == (hi - lo) as u32
    }
    /// count-byte placement within the words differs between ranks a and b (equal words assumed)
    fn rle_differs(&self, a: usize, b: usize) -> bool {
        let pa = self.pos[a] as usize;
        let pb = self.pos[b] as usize;
        let l = self.wlen[a] as usize;
        let fa = self.flag_cum[pa + l] - self.flag_cum[pa];
        let fb = self.flag_cum[pb + l] - self.flag_cum[pb];
        if fa == 0 && fb == 0 {
            return false;
        }
        for j in 0..l {
            let x = self.flag_cum[pa + j + 1] - self.flag_cum[pa + j];
            let y = self.flag_cum[pb + j + 1] - self.flag_cum[pb + j];
            if x != y {
                return true;
            }
        }
        false
    }
}

fn cum(b: &[bool]) -> Vec<u32> {
    let mut c = vec![0u32; b.len() + 1];
    for i in 0..b.len() {
        c[i + 1] = c[i] + b[i] as u32;
    }
    c
}

#[derive(Default, Clone)]
struct Cnt {
    events: u64,
    skip: u64,
    skip_lit: u64,
    bytes: u64,
    rev_ev: u64,
    rev_skip: u64,
    rev_bytes: u64,
    dist_ev: [u64; 4],
    dist_bytes: [u64; 4],
    regs: u64,
    regs_over: u64,
    regs_shadow: u64,
    unused: u64,
    probes_ok: u64,
    probes_fail: u64,
    probes_ev: u64,
    rounds: u64,
    walked: u64,
    b2b: u64,
    rle_touch_ev: u64,
    rle_touch_skip: u64,
    rle_hazard_ev: u64,
    dm_grow: u64,
    dm_eq: u64,
    dm_shrink: u64,
    dm_leave: u64,
    segs: [u64; 8],
    src_overlap_ev: u64,
    rev_src_overlap_ev: u64,
    taken: u64,
    fol_hash: u64,
    seq_hash: u64,
}

fn mix(a: u64, b: u64) -> u64 {
    let mut x = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_add(0x632B_E59B_D9B4_E019);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^ (x >> 29)
}

impl Cnt {
    fn json(&self) -> String {
        format!(
            "{{\"events\":{},\"skip\":{},\"skip_lit\":{},\"bytes\":{},\"rev_ev\":{},\"rev_skip\":{},\"rev_bytes\":{},\
\"dist_ev\":[{},{},{},{}],\"dist_bytes\":[{},{},{},{}],\"regs\":{},\"regs_over\":{},\"regs_shadow\":{},\"unused\":{},\
\"probes_ok\":{},\"probes_fail\":{},\"probes_ev\":{},\"rounds\":{},\"walked\":{},\"b2b\":{},\"rle_touch_ev\":{},\
\"rle_touch_skip\":{},\"rle_hazard_ev\":{},\"dm\":[{},{},{},{}],\"segs\":[{},{},{},{},{},{},{},{}],\"src_overlap_ev\":{},\"rev_src_overlap_ev\":{},\"taken\":{},\"fol_hash\":{},\"seq_hash\":{}}}",
            self.events, self.skip, self.skip_lit, self.bytes, self.rev_ev, self.rev_skip, self.rev_bytes,
            self.dist_ev[0], self.dist_ev[1], self.dist_ev[2], self.dist_ev[3],
            self.dist_bytes[0], self.dist_bytes[1], self.dist_bytes[2], self.dist_bytes[3],
            self.regs, self.regs_over, self.regs_shadow, self.unused, self.probes_ok, self.probes_fail,
            self.probes_ev, self.rounds, self.walked, self.b2b, self.rle_touch_ev, self.rle_touch_skip,
            self.rle_hazard_ev, self.dm_grow, self.dm_eq, self.dm_shrink, self.dm_leave,
            self.segs[0], self.segs[1], self.segs[2], self.segs[3], self.segs[4], self.segs[5], self.segs[6],
            self.segs[7], self.src_overlap_ev, self.rev_src_overlap_ev, self.taken, self.fol_hash, self.seq_hash
        )
    }
}

fn dist_class(d: u64) -> usize {
    if d < 4096 {
        0
    } else if d < 32768 {
        1
    } else if d < 262144 {
        2
    } else {
        3
    }
}

/// Book-keeping and asserts shared by both simulations for one executed copy.
/// src0 = source start rank (walked visits follow nxt), tgt0 = target start rank (follows nxt).
fn account_copy(f: &Frame, visited: &mut [bool], src0: usize, tgt0: usize, h: u32, c: &mut Cnt, lane: bool) -> usize {
    let (mut s, mut t) = (src0, tgt0);
    let mut bytes = 0u64;
    let mut lit = 0u64;
    let mut touch = false;
    let mut hazard = false;
    for _ in 0..h {
        assert!(!visited[t], "copy target already visited");
        assert!(f.weq(s, t), "copied word differs from source");
        assert!(!lane || (!f.anchor[t] && !f.anchor[s]), "anchor copied");
        visited[t] = true;
        bytes += f.wlen[t] as u64;
        if f.wlen[t] == 1 {
            lit += 1;
        }
        if f.edited[s] || f.edited[t] {
            touch = true;
        }
        if f.rle_differs(s, t) {
            hazard = true;
        }
        s = f.nxt[s] as usize;
        t = f.nxt[t] as usize;
    }
    c.events += 1;
    c.skip += h as u64;
    c.skip_lit += lit;
    c.bytes += bytes;
    let ps = f.pos[src0] as u64;
    let pt = f.pos[tgt0] as u64;
    let rev = pt < ps;
    if rev {
        c.rev_ev += 1;
        c.rev_skip += h as u64;
        c.rev_bytes += bytes;
    }
    let dc = dist_class(if rev { ps - pt } else { pt - ps });
    c.dist_ev[dc] += 1;
    c.dist_bytes[dc] += bytes;
    if touch {
        c.rle_touch_ev += 1;
        c.rle_touch_skip += h as u64;
    }
    if hazard {
        c.rle_hazard_ev += 1;
    }
    t // the target's real next rank after h steps
}

// ---------------------------------------------------------------- text-order oracle
/// extend a candidate pair from target visit index i (rank r = vis[i]) and walked partner rp.
/// returns (h, resume rank, probes ok, probes fail, segments, dmove counters)
fn extend_text(f: &Frame, walked: &[bool], i: usize, rp: usize, mo: bool, dm: Option<&mut [u64; 4]>) -> (u32, usize, u64, u64, u32) {
    let m = f.m;
    let mut s = rp;
    let mut t = f.vis[i] as usize;
    let mut d = t as i64 - s as i64;
    let mut h = 0u32;
    let (mut ok, mut fail) = (0u64, 0u64);
    let mut segs = 1u32;
    let mut dmv = [0u64; 4];
    loop {
        if i + h as usize >= m {
            break;
        }
        debug_assert_eq!(t, f.vis[i + h as usize] as usize);
        if !walked[s] {
            break;
        }
        if (t as i64 - s as i64) == d && Frame::chain(&f.cum_text, s, t) {
            h += 1;
            let s2 = f.nxt[s] as usize;
            let t2 = f.nxt[t] as usize;
            debug_assert_eq!(t2 as i64 - s2 as i64, d);
            s = s2;
            t = t2;
            continue;
        }
        if mo && s != f.root && t != f.root && !(f.rle_clear && (f.edited[s] || f.edited[t])) {
            if f.weq(s, t) {
                ok += 1;
                h += 1;
                let s2 = f.nxt[s] as usize;
                let t2 = f.nxt[t] as usize;
                let d2 = t2 as i64 - s2 as i64;
                if d2.abs() > d.abs() {
                    dmv[0] += 1
                } else if d2.abs() == d.abs() {
                    dmv[1] += 1
                } else {
                    dmv[2] += 1
                }
                s = s2;
                t = t2;
                if d2 != 0 && d2.abs() <= 15 {
                    d = d2;
                    segs += 1;
                    continue;
                }
                dmv[3] += 1;
                break;
            }
            fail += 1;
        }
        break;
    }
    if let Some(x) = dm {
        for k in 0..4 {
            x[k] += dmv[k];
        }
    }
    (h, t, ok, fail, segs)
}

fn text_oracle(f: &Frame, theta: u32, mo: bool) -> Cnt {
    let m = f.m;
    let mut c = Cnt::default();
    let mut visited = vec![false; m];
    let mut walked = vec![false; m];
    let mut i = 0usize;
    while i < m {
        let r = f.vis[i] as usize;
        let (mut best_h, mut best_rp) = (0u32, usize::MAX);
        for dl in 1..=15i64 {
            for rp in [r as i64 - dl, r as i64 + dl] {
                if rp < 0 || rp >= m as i64 {
                    continue;
                }
                let rp = rp as usize;
                if !walked[rp] || !Frame::chain(&f.cum_text, rp, r) {
                    continue;
                }
                let (h, _, _, _, _) = extend_text(f, &walked, i, rp, mo, None);
                if h > best_h {
                    best_h = h;
                    best_rp = rp;
                }
            }
        }
        if best_h >= theta && best_h > 0 {
            let mut dm = [0u64; 4];
            let (h, resume, ok, fail, segs) = extend_text(f, &walked, i, best_rp, mo, Some(&mut dm));
            assert_eq!(h, best_h);
            let real_next = account_copy(f, &mut visited, best_rp, r, h, &mut c, false);
            let mut tq = r; // target ranks are the tour
            for k in 0..h as usize {
                assert_eq!(f.vis[i + k] as usize, tq);
                tq = f.nxt[tq] as usize;
            }
            if i + (h as usize) < m {
                assert_eq!(resume, real_next);
                assert_eq!(resume, f.vis[i + h as usize] as usize);
            }
            c.probes_ok += ok;
            c.probes_fail += fail;
            c.probes_ev += ok + fail;
            c.segs[(segs as usize).min(7)] += 1;
            c.dm_grow += dm[0];
            c.dm_eq += dm[1];
            c.dm_shrink += dm[2];
            c.dm_leave += dm[3];
            i += h as usize;
        } else {
            visited[r] = true;
            walked[r] = true;
            c.walked += 1;
            i += 1;
        }
    }
    assert!(visited.iter().all(|&v| v));
    c
}

// ---------------------------------------------------------------- lane simulation
#[derive(Clone, Copy)]
struct Stack {
    d: i64,
    s0: u32,
    t0: u32,
    h: u32,
}
#[derive(Clone, Copy)]
struct Rec {
    h: u32,
    resume: u32,
    s0: u32,
    used: bool,
}
struct Lane {
    seg: i64,
    cur: usize,
    first: bool,
    done: bool,
    prev: i64,
    last_copy: bool,
    stacks: Vec<Stack>,
    hsh: u64,
}

struct LaneSim<'a> {
    f: &'a Frame,
    theta: u32,
    mo: bool,
    hp: u32,
    track: bool,
    visited: Vec<bool>,
    rec_at: Vec<u32>,
    recs: Vec<Rec>,
    c: Cnt,
    taken: usize,
    srcs: Vec<(u32, u32, bool)>,
    follower: Vec<i64>,
    anchor_idx: Vec<i32>,
}

impl<'a> LaneSim<'a> {
    fn register(&mut self, st: &Stack, resume: usize) {
        if st.h < self.theta || self.visited[st.t0 as usize] {
            return;
        }
        let t0 = st.t0 as usize;
        let r = Rec { h: st.h, resume: resume as u32, s0: st.s0, used: false };
        if self.rec_at[t0] == u32::MAX {
            self.rec_at[t0] = self.recs.len() as u32;
            self.recs.push(r);
            self.c.regs += 1;
        } else {
            let k = self.rec_at[t0] as usize;
            if self.recs[k].h < st.h {
                self.recs[k] = r;
                self.c.regs += 1;
                self.c.regs_over += 1;
            } else {
                self.c.regs_shadow += 1;
            }
        }
    }
    fn end_all(&mut self, lane: &mut Lane, r: usize) {
        let st = std::mem::take(&mut lane.stacks);
        for s in st.iter() {
            let resume = r as i64 + s.d;
            assert!(resume >= 0 && (resume as usize) < self.f.m);
            self.register(s, resume as usize);
        }
    }
    fn start_stacks(&mut self, lane: &mut Lane, s: usize) {
        let f = self.f;
        for d in -15i64..=15 {
            if d == 0 {
                continue;
            }
            let t = s as i64 + d;
            if t < 0 || t >= f.m as i64 {
                continue;
            }
            let t = t as usize;
            if lane.stacks.iter().any(|x| x.d == d) {
                continue;
            }
            if Frame::chain(&f.cum_lane, s, t) && !self.visited[t] {
                lane.stacks.push(Stack { d, s0: s as u32, t0: t as u32, h: 1 });
            }
        }
    }
    fn update_stacks(&mut self, lane: &mut Lane, s: usize) {
        let f = self.f;
        let old = std::mem::take(&mut lane.stacks);
        let mut keep: Vec<Stack> = Vec::with_capacity(old.len() + 4);
        for mut st in old.into_iter() {
            let t = s as i64 + st.d;
            assert!(t >= 0 && (t as usize) < f.m, "stack target out of range");
            let t = t as usize;
            if self.visited[t] {
                continue; // current target already visited: dropped
            }
            if Frame::chain(&f.cum_lane, s, t) {
                st.h += 1;
                keep.push(st);
                continue;
            }
            if self.mo && st.h >= self.hp && !f.anchor[t] && !f.anchor[s] && !(f.rle_clear && (f.edited[s] || f.edited[t])) {
                if f.weq(s, t) {
                    self.c.probes_ok += 1;
                    st.h += 1;
                    let d2 = f.nxt[t] as i64 - f.nxt[s] as i64;
                    if d2.abs() > st.d.abs() {
                        self.c.dm_grow += 1
                    } else if d2.abs() == st.d.abs() {
                        self.c.dm_eq += 1
                    } else {
                        self.c.dm_shrink += 1
                    }
                    if d2 != 0 && d2.abs() <= 15 {
                        st.d = d2;
                        keep.push(st);
                    } else {
                        self.c.dm_leave += 1;
                        self.register(&st, f.nxt[t] as usize);
                    }
                } else {
                    self.c.probes_fail += 1;
                    self.register(&st, t);
                }
                continue;
            }
            self.register(&st, t);
        }
        // two live stacks can never share a current target in a bijective map; check it
        for a in 0..keep.len() {
            for b in a + 1..keep.len() {
                assert!(keep[a].d != keep[b].d, "stack collision");
            }
        }
        lane.stacks = keep;
        self.start_stacks(lane, s);
    }
    fn act(&mut self, lane: &mut Lane) {
        if lane.seg < 0 || lane.done {
            return;
        }
        let f = self.f;
        let r = lane.cur;
        if !lane.first && f.anchor[r] {
            self.end_all(lane, r);
            lane.done = true;
            self.follower[lane.seg as usize] = self.anchor_idx[r] as i64;
            self.c.seq_hash = self.c.seq_hash.wrapping_add(mix(lane.seg as u64, lane.hsh));
            return;
        }
        if self.rec_at[r] != u32::MAX {
            self.end_all(lane, r);
            let k = self.rec_at[r] as usize;
            self.rec_at[r] = u32::MAX;
            let rc = self.recs[k];
            self.recs[k].used = true;
            let real = account_copy(f, &mut self.visited, rc.s0 as usize, r, rc.h, &mut self.c, true);
            self.srcs.push((f.vidx[rc.s0 as usize], rc.h, f.pos[r] < f.pos[rc.s0 as usize]));
            assert_eq!(real, rc.resume as usize, "resume differs from the target's real next rank");
            let mut tq = r;
            for _ in 0..rc.h {
                lane.hsh = mix(lane.hsh, tq as u64);
                tq = f.nxt[tq] as usize;
            }
            self.taken += rc.h as usize;
            if lane.last_copy {
                self.c.b2b += 1;
            }
            lane.last_copy = true;
            lane.cur = rc.resume as usize;
            lane.first = false;
            lane.prev = -1;
            return;
        }
        assert!(!self.visited[r], "rank walked twice");
        lane.hsh = mix(lane.hsh, r as u64);
        self.visited[r] = true;
        self.taken += 1;
        self.c.walked += 1;
        if self.track {
            if lane.prev >= 0 && f.nxt[lane.prev as usize] as usize == r {
                self.update_stacks(lane, r);
            } else {
                assert!(lane.stacks.is_empty());
                self.start_stacks(lane, r);
            }
        }
        lane.last_copy = false;
        lane.prev = r as i64;
        lane.cur = f.nxt[r] as usize;
        lane.first = false;
    }
}

fn lanes(f: &Frame, theta: u32, mo: bool, hp: u32, track: bool) -> Cnt {
    let m = f.m;
    let nl = if m <= 65536 { 8 } else { 12 };
    let anchors: Vec<usize> = (0..96usize).map(|i| (f.root + i * m / 96) % m).collect();
    let mut sim = LaneSim {
        f,
        theta,
        mo,
        hp,
        track,
        visited: vec![false; m],
        rec_at: vec![u32::MAX; m],
        recs: vec![],
        c: Cnt::default(),
        taken: 0,
        srcs: vec![],
        follower: vec![-1; 96],
        anchor_idx: {
            let mut v = vec![-1i32; m];
            for (i, &a) in anchors.iter().enumerate() {
                if v[a] < 0 {
                    v[a] = i as i32;
                }
            }
            v
        },
    };
    let mut ls: Vec<Lane> = (0..nl)
        .map(|l| Lane {
            seg: if l < 96 { l as i64 } else { -1 },
            cur: anchors[l.min(95)],
            first: true,
            done: false,
            prev: -1,
            last_copy: false,
            stacks: vec![],
            hsh: 0,
        })
        .collect();
    let mut next_seg = nl;
    loop {
        if ls.iter().all(|l| l.seg < 0) {
            break;
        }
        sim.c.rounds += 1;
        for _step in 0..32 {
            for l in ls.iter_mut() {
                sim.act(l);
            }
        }
        for l in ls.iter_mut() {
            if l.seg >= 0 && l.done {
                if next_seg < 96 {
                    *l = Lane {
                        seg: next_seg as i64,
                        cur: anchors[next_seg],
                        first: true,
                        done: false,
                        prev: -1,
                        last_copy: false,
                        stacks: vec![],
                        hsh: 0,
                    };
                    next_seg += 1;
                } else {
                    l.seg = -1;
                }
            }
        }
        assert!(sim.c.rounds < 10_000_000);
    }
    let malformed = env::var("CMO_CORRUPT").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) > 0;
    if !malformed {
        assert_eq!(sim.taken, m, "taken != m");
        assert!(sim.visited.iter().all(|&v| v));
    }
    sim.c.taken = sim.taken as u64;
    sim.c.fol_hash = sim.follower.iter().fold(0u64, |h, &x| mix(h, x as u64));
    sim.c.unused = sim.recs.iter().filter(|r| !r.used).count() as u64;
    // source regions (walker visits, contiguous on the tour) shared by two or more executed events
    let mut v = sim.srcs.clone();
    v.sort();
    let mut ov = vec![false; v.len()];
    let mut rov = vec![false; v.len()];
    let mut far: i64 = -1; // furthest end so far
    let mut far_k: usize = 0;
    let mut far_rev: i64 = -1;
    let mut far_rev_k: usize = 0;
    for k in 0..v.len() {
        let (st, h, rev) = v[k];
        if (st as i64) < far {
            ov[k] = true;
            ov[far_k] = true;
        }
        if rev && (st as i64) < far_rev {
            rov[k] = true;
            rov[far_rev_k] = true;
        }
        let e = st as i64 + h as i64;
        if e > far {
            far = e;
            far_k = k;
        }
        if rev && e > far_rev {
            far_rev = e;
            far_rev_k = k;
        }
    }
    sim.c.src_overlap_ev = ov.iter().filter(|&&b| b).count() as u64;
    sim.c.rev_src_overlap_ev = rov.iter().filter(|&&b| b).count() as u64;
    sim.c
}

fn parse_list(var: &str, default: &str) -> Vec<String> {
    env::var(var).unwrap_or_else(|_| default.to_string()).split(',').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect()
}

fn run_block(f: &Frame, id: usize, text: &[String], lanes_v: &[String]) -> String {
    let mut out = format!(
        "{{\"id\":{},\"n\":{},\"m\":{},\"twins_text\":{},\"twins_lane\":{},\"weq_pairs\":{},\"edited\":{},\"tw_edited\":{}",
        id,
        f.n,
        f.m,
        f.twins_text,
        f.twins_lane,
        f.weq_pairs,
        f.edited.iter().filter(|&&b| b).count(),
        f.tw_edited
    );
    let base = lanes(f, u32::MAX, false, 0, false);
    out += &format!(",\"base_rounds\":{},\"base_taken\":{},\"base_fol\":{},\"base_seq\":{}", base.rounds, base.taken, base.fol_hash, base.seq_hash);
    for v in text {
        let p: Vec<&str> = v.split(':').collect();
        let th: u32 = p[1].parse().unwrap();
        let c = text_oracle(f, th, p[0] == "mo");
        out += &format!(",\"text_{}_{}\":{}", p[0], th, c.json());
    }
    for v in lanes_v {
        let p: Vec<&str> = v.split(':').collect();
        let (mo, hp, th) = if p[0] == "mo" {
            (true, p[1].parse().unwrap(), p[2].parse().unwrap())
        } else {
            (false, 0u32, p[1].parse().unwrap())
        };
        let c = lanes(f, th, mo, hp, true);
        let key = if mo { format!("lanes_mo{}_{}", hp, th) } else { format!("lanes_so_{}", th) };
        out += &format!(",\"{}\":{}", key, c.json());
    }
    out += "}";
    out
}

fn main() {
    let a: Vec<String> = env::args().collect();
    if a.len() < 4 {
        eprintln!("usage: cmo-check DATA SSET THREADS ID...");
        std::process::exit(2);
    }
    let data = a[1].clone();
    let sset = a[2].clone();
    let threads: usize = a[3].parse().unwrap();
    let ids: Vec<usize> = a[4..].iter().map(|s| s.parse().unwrap()).collect();
    let allow_held = env::var("CMO_ALLOW_HELD").map(|v| v == "1").unwrap_or(false);
    for &i in ids.iter() {
        let held = match sset.as_str() {
            "x1" => i >= 117,
            "distinct" => i % 50 == 25,
            _ => false,
        };
        let train = match sset.as_str() {
            "x1" => i < 117,
            "distinct" => i % 50 == 0,
            _ => true,
        };
        assert!(train || (held && allow_held), "id {i} of {sset} is not in the permitted split");
    }
    let text = parse_list("CMO_TEXT", "so:1,so:8,so:32,mo:1,mo:8,mo:32");
    let lanes_v = parse_list("CMO_LANES", "so:8,so:16,so:32,mo:8:8,mo:4:8,mo:16:16,mo:32:28");
    // manifest
    let man = String::from_utf8(rd(&format!("{data}/{sset}/manifest.tsv"))).unwrap();
    let mut np = std::collections::HashMap::new();
    for line in man.lines().skip(1) {
        let v: Vec<usize> = line.split('\t').map(|x| x.parse().unwrap()).collect();
        np.insert(v[0], (v[2], v[3]));
    }
    let ids = Arc::new(ids);
    let next = Arc::new(AtomicUsize::new(0));
    let outv = Arc::new(Mutex::new(vec![String::new(); ids.len()]));
    let text = Arc::new(text);
    let lanes_v = Arc::new(lanes_v);
    let np = Arc::new(np);
    let mut hs = vec![];
    for _ in 0..threads {
        let (ids, next, outv, text, lanes_v, np, data, sset) =
            (ids.clone(), next.clone(), outv.clone(), text.clone(), lanes_v.clone(), np.clone(), data.clone(), sset.clone());
        hs.push(std::thread::spawn(move || loop {
            let k = next.fetch_add(1, Ordering::SeqCst);
            if k >= ids.len() {
                break;
            }
            let i = ids[k];
            let (n, p) = np[&i];
            let base = format!("{data}/{sset}/b{i:04}");
            let l = rd(&format!("{base}.L"));
            let t = rd(&format!("{base}.T"));
            let sa = rd_u32(&format!("{base}.sa"));
            let f = Frame::build(n, p, &l, t, &sa);
            let s = run_block(&f, i, &text, &lanes_v);
            eprintln!("block {i} done");
            outv.lock().unwrap()[k] = s;
        }));
    }
    for h in hs {
        h.join().unwrap();
    }
    for s in outv.lock().unwrap().iter() {
        println!("{s}");
    }
}
