//! mo-census: E0 counts for multi-offset co-travel (cable) events in Open's frame.
//! uc-intermediate wave W2, angle cables-multi-offset.
//!
//! ANALYSIS ORACLE: reads the captures' L, T and sa to build Open's retained-rank link map:
//!   rank   = index of a retained row (L run of width <= 16, or the primary) in row order;
//!   nxt[x] = rank of the next retained visit along the tour (text order);
//!   word[x] = T[pos(x) .. pos(nxt x)), the bytes the walk spells at rank x.
//! Nothing here is a decoder; every quantity is a count over the captures.
//!
//! Twin bit (1 bit a rank): twin[x] = word[x+1] == word[x] && nxt[x+1] == nxt[x] + 1.
//! chain(a, c): every twin bit in [min, max) set, which implies word[a] == word[c] and
//! nxt[c] - nxt[a] == c - a (constant-offset co-travel for one step).
//!
//! Two simulations, each with SO (single offset, W1 TBC) and MO (multi-offset) events.
//! MO: when the twin chain of a live pair (s, t = s + d) breaks, the pair is PROBED:
//! one read of t's link (within 15 ranks of the walker's own link, so on its line or the next),
//! comparing codes (here: words). If equal, the visit is copied and the target's next rank comes
//! from the probed link, so the event continues at the new offset d' = nxt[t] - nxt[s] if
//! |d'| <= 15 (testable from the same bitmap window), or ends right after this visit (resume
//! nxt[t], exact) otherwise. One event = one source region (contiguous text) and one target region:
//! one registration, one flag, one record, one resume, one memcpy.
//!
//! 1. text: single text-order lane, W1 BEST_STRICT rule (any walked partner within +-15 ranks whose
//!    chain holds; every source visit walked; best total h wins; theta = minimum h of an event).
//!    SO must reproduce waves/W1/text-order-reconstruction/twin_check.py best_strict exactly.
//!    MOF continues past |d'| > 15 by probing every step (ceiling only; such probes are walks).
//! 2. lanes: Open's chase schedule (96 anchors at (root + i*m/96) % m in rank space, sentinel at
//!    each, 12 lanes (8 if m <= 65,536), 32-step quanta, a finished lane takes the next unstarted
//!    segment after the quantum). Walker-side tracking: every walked visit s checks the 30 offsets
//!    of its bitmap window, keeps live stacks (target t, offset d, h), registers a stack with
//!    h >= theta at its end if its target start is still unvisited (a longer record wins). A lane
//!    reaching a flagged rank copies h visits in one tick and resumes at the record's rank.
//!    Twin bits are cleared at every anchor and its predecessor, so no event touches an anchor.
//!    Every executed copy is verified (target ranks unvisited and equal to the tour, words equal to
//!    the walked source's, resume rank exact) and taken == m is asserted.
//!
//! Code-equality mode (keys prefixed c_): with BANDS_DIR (bands_export.py), equality is Open's code
//! equality: literal codes = byte, LONG words deduplicated (word equality), short (2..16 B) words a new
//! code per seal band. Twins and probes both use it.
//!
//! Usage: mo-census DATA_DIR SSET THREADS BANDS_DIR|- ID...   (one JSON object per block on stdout)
use std::fs;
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
    t: Vec<u8>,
    pos: Vec<u32>,  // rank -> text position
    vis: Vec<u32>,  // visit index -> rank
    vidx: Vec<u32>, // rank -> visit index
    vpos: Vec<u32>, // visit index -> text position, vpos[m] = n
    nxt: Vec<u32>,
    lens: Vec<u32>,
    pr: usize, // rank of the primary row (tour start, anchor 0)
    twin: Vec<bool>,
    lit_rank: Vec<bool>, // word length 1
    lrow: Vec<u8>,       // L byte of each rank's row (its queue)
    ckey: Vec<u32>,      // 0, or (code-equality mode) band id + 1 for 2..16 B spelled words
}

impl Frame {
    /// equal codes: equal words, and for short (2..16 B) words the same seal band (no dedup);
    /// literals have code = byte and LONG words are deduplicated (word equality decides)
    #[inline]
    fn weq(&self, a: usize, b: usize) -> bool {
        if self.ckey[a] != self.ckey[b] {
            return false;
        }
        let la = self.lens[a];
        if la != self.lens[b] {
            return false;
        }
        let (pa, pb, l) = (self.pos[a] as usize, self.pos[b] as usize, la as usize);
        self.t[pa..pa + l] == self.t[pb..pb + l]
    }
}

fn build(data: &str, sset: &str, id: usize) -> Frame {
    let man = String::from_utf8(rd(&format!("{data}/{sset}/manifest.tsv"))).unwrap();
    let mut n = 0usize;
    let mut p = 0usize;
    let mut found = false;
    for line in man.lines().skip(1) {
        let f: Vec<usize> = line.split('\t').map(|x| x.parse().unwrap()).collect();
        if f[0] == id {
            n = f[2];
            p = f[3];
            found = true;
        }
    }
    assert!(found, "id {id} not in manifest");
    let l = rd(&format!("{data}/{sset}/b{id:04}.L"));
    let t = rd(&format!("{data}/{sset}/b{id:04}.T"));
    let sa = rd_u32(&format!("{data}/{sset}/b{id:04}.sa"));
    assert!(l.len() == n && t.len() == n && sa.len() == n);
    assert_eq!(sa[p], 0, "primary row is text position 0");
    // retained rows: maximal L runs of width <= 16, plus the primary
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
    let rows: Vec<u32> = (0..n).filter(|&r| keep[r]).map(|r| r as u32).collect();
    let m = rows.len();
    let pos: Vec<u32> = rows.iter().map(|&r| sa[r as usize]).collect();
    let mut at_pos = vec![u32::MAX; n];
    for (rk, &q) in pos.iter().enumerate() {
        at_pos[q as usize] = rk as u32;
    }
    let vis: Vec<u32> = at_pos.iter().copied().filter(|&x| x != u32::MAX).collect();
    assert_eq!(vis.len(), m);
    let mut vidx = vec![0u32; m];
    for (i, &rk) in vis.iter().enumerate() {
        vidx[rk as usize] = i as u32;
    }
    let mut vpos: Vec<u32> = vis.iter().map(|&rk| pos[rk as usize]).collect();
    vpos.push(n as u32);
    let mut nxt = vec![0u32; m];
    let mut lens = vec![0u32; m];
    for i in 0..m {
        nxt[vis[i] as usize] = vis[(i + 1) % m];
        lens[vis[i] as usize] = vpos[i + 1] - vpos[i];
    }
    let pr = vis[0] as usize;
    assert_eq!(rows[pr] as usize, p);
    let lrow: Vec<u8> = rows.iter().map(|&r| l[r as usize]).collect();
    let mut f = Frame { n, m, t, pos, vis, vidx, vpos, nxt, lens, pr, twin: vec![], lit_rank: vec![], lrow, ckey: vec![0; m] };
    f.lit_rank = f.lens.iter().map(|&x| x == 1).collect();
    set_twins(&mut f);
    f
}

fn set_twins(f: &mut Frame) {
    let m = f.m;
    let mut twin = vec![false; m];
    for x in 0..m - 1 {
        twin[x] = f.nxt[x + 1] == f.nxt[x] + 1 && f.weq(x, x + 1);
    }
    f.twin = twin;
}

/// code-equality mode: band[k] from bands_export.py (k = queue rank in (L byte, row) order)
fn set_codes(f: &mut Frame, band_path: &str) {
    let band = rd_u32(band_path);
    let m = f.m;
    assert_eq!(band.len(), m, "band file length");
    let mut base = [0usize; 257];
    for &a in &f.lrow {
        base[a as usize + 1] += 1;
    }
    for a in 0..256 {
        base[a + 1] += base[a];
    }
    let mut fill = base;
    let mut k_of = vec![0u32; m];
    for y in 0..m {
        let a = f.lrow[y] as usize;
        k_of[y] = fill[a] as u32;
        fill[a] += 1;
    }
    let ck: Vec<u32> = (0..m)
        .map(|x| {
            let l = f.lens[x];
            if (2..=16).contains(&l) {
                band[k_of[f.nxt[x] as usize] as usize] + 1
            } else {
                0
            }
        })
        .collect();
    f.ckey = ck;
    set_twins(f);
}

fn cum_of(tw: &[bool]) -> Vec<u32> {
    let mut c = vec![0u32; tw.len() + 1];
    for i in 0..tw.len() {
        c[i + 1] = c[i] + tw[i] as u32;
    }
    c
}

#[inline]
fn chain(cum: &[u32], a: i64, c: i64) -> bool {
    let (lo, hi) = if a < c { (a, c) } else { (c, a) };
    if lo < 0 || hi as usize >= cum.len() {
        return false;
    }
    (cum[hi as usize] - cum[lo as usize]) as i64 == hi - lo
}

const EDGES: [u64; 4] = [0, 4096, 32768, 262144];
fn dcls(d: u64) -> usize {
    if d >= EDGES[3] {
        3
    } else if d >= EDGES[2] {
        2
    } else if d >= EDGES[1] {
        1
    } else {
        0
    }
}
fn hcls(h: u32) -> usize {
    match h {
        0..=1 => 0,
        2..=3 => 1,
        4..=7 => 2,
        8..=15 => 3,
        16..=31 => 4,
        32..=63 => 5,
        64..=127 => 6,
        _ => 7,
    }
}
fn segcls(s: u32) -> usize {
    (s as usize).min(7)
}

#[derive(Default, Clone)]
struct St {
    events: u64,
    skip: u64,
    skip_lit: u64,
    probes_ok: u64,   // probes that continued an event (offset changes, incl. same-offset re-checks)
    probes_fail: u64, // probes that ended a stack
    probes_far: u64,  // MOF: probes past |d| > 15
    probe_visits: u64,
    bytes: u64,
    dist_ev: [u64; 4],
    dist_bytes: [u64; 4],
    hh: [u64; 8],
    segs: [u64; 8],
    b2b: u64, // events starting right after a copied visit (no walked visit between)
    // lanes only
    rev_events: u64,
    rev_skip: u64,
    rev_bytes: u64,
    regs: u64,
    regs_over: u64,
    regs_dead: u64,
    regs_shadow: u64,
    recs_unused: u64,
    stack_drop_visited: u64,
    stacks_started: u64,
    quanta: u64,
    wasted_wait: u64, // sentinel design: lane turns lost waiting for the quantum end after a flag hit
    stack_steps: u64, // live stacks summed over walked visits (tracking load)
    walked: u64,
    dmove: [u64; 4], // text MO, chosen path, successful probes: |d'| > |d| / == / < / |d'| > 15 (exit)
}

fn arr(v: &[u64]) -> String {
    v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}

impl St {
    fn js(&self) -> String {
        format!(
            "{{\"events\":{},\"skip\":{},\"skip_lit\":{},\"probes_ok\":{},\"probes_fail\":{},\"probes_far\":{},\"probe_visits\":{},\"bytes\":{},\"dist_ev\":[{}],\"dist_bytes\":[{}],\"hh\":[{}],\"segs\":[{}],\"b2b\":{},\"rev_events\":{},\"rev_skip\":{},\"rev_bytes\":{},\"regs\":{},\"regs_over\":{},\"regs_dead\":{},\"regs_shadow\":{},\"recs_unused\":{},\"stack_drop_visited\":{},\"stacks_started\":{},\"quanta\":{},\"wasted_wait\":{},\"stack_steps\":{},\"walked\":{},\"dmove\":[{}]}}",
            self.events, self.skip, self.skip_lit, self.probes_ok, self.probes_fail, self.probes_far, self.probe_visits, self.bytes,
            arr(&self.dist_ev), arr(&self.dist_bytes), arr(&self.hh), arr(&self.segs), self.b2b, self.rev_events, self.rev_skip,
            self.rev_bytes, self.regs, self.regs_over, self.regs_dead, self.regs_shadow, self.recs_unused, self.stack_drop_visited,
            self.stacks_started, self.quanta, self.wasted_wait, self.stack_steps, self.walked, arr(&self.dmove)
        )
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    SO,
    MO,
    MOF,
}

/// Text-order greedy (W1 BEST_STRICT with optional multi-offset continuation).
fn text_greedy(f: &Frame, cum: &[u32], th: u32, mode: Mode) -> St {
    let m = f.m;
    let mut walked = vec![false; m];
    let mut st = St::default();
    let mut i = 0usize;
    let mut prev_copied = false;
    // follow a candidate: returns (h, probes within the window, probes past it, offset moves)
    let follow = |walked: &Vec<bool>, i: usize, rp: i64, r: i64| -> (u32, u32, u32, [u32; 4]) {
        let (mut s, mut t, mut h, mut pk, mut pf) = (rp, r, 0u32, 0u32, 0u32);
        let mut dm = [0u32; 4];
        while i + (h as usize) < m {
            if !walked[s as usize] {
                break;
            }
            let d = t - s;
            if d.abs() <= 15 && chain(cum, s, t) {
                let sn = f.nxt[s as usize] as i64;
                debug_assert_eq!(f.nxt[t as usize] as i64, sn + d);
                h += 1;
                s = sn;
                t = sn + d;
                continue;
            }
            if mode == Mode::SO {
                break;
            }
            if s as usize != f.pr && t as usize != f.pr && f.weq(s as usize, t as usize) {
                if d.abs() > 15 {
                    pf += 1;
                } else {
                    pk += 1;
                }
                h += 1;
                let sn = f.nxt[s as usize] as i64;
                let tn = f.nxt[t as usize] as i64;
                let dn = tn - sn;
                if dn.abs() > d.abs() {
                    dm[0] += 1;
                } else if dn.abs() == d.abs() {
                    dm[1] += 1;
                } else {
                    dm[2] += 1;
                }
                if dn.abs() > 15 {
                    dm[3] += 1;
                }
                s = sn;
                t = tn;
                if mode == Mode::MO && (tn - sn).abs() > 15 {
                    break; // resume tn (known from the probe)
                }
                continue;
            }
            break;
        }
        (h, pk, pf, dm)
    };
    while i < m {
        let r = f.vis[i] as i64;
        let (mut bh, mut brp, mut bpk, mut bpf) = (0u32, -1i64, 0u32, 0u32);
        let mut bdm = [0u32; 4];
        for dl in 1..=15i64 {
            for rp in [r - dl, r + dl] {
                if rp < 0 || rp >= m as i64 || !walked[rp as usize] || !chain(cum, rp, r) {
                    continue;
                }
                let (h, pk, pf, dm) = follow(&walked, i, rp, r);
                if h > bh {
                    bh = h;
                    brp = rp;
                    bpk = pk;
                    bpf = pf;
                    bdm = dm;
                }
            }
        }
        if bh >= th && bh > 0 {
            // exactness: the copied target visits are the tour's, with the walked source's words
            let (mut s, mut t) = (brp as usize, r as usize);
            for k in 0..bh as usize {
                assert_eq!(f.vis[i + k] as usize, t, "target visit is the tour's");
                assert!(f.weq(s, t), "copied word equals the source's");
                assert!(walked[s], "strict: source visit walked");
                if f.lit_rank[t] {
                    st.skip_lit += 1;
                }
                s = f.nxt[s] as usize;
                t = f.nxt[t] as usize;
            }
            if i + (bh as usize) < m {
                assert_eq!(f.vis[i + bh as usize] as usize, t, "resume is the tour's next visit");
            }
            st.events += 1;
            st.skip += bh as u64;
            st.probes_ok += bpk as u64;
            st.probes_far += bpf as u64;
            st.probe_visits += (bpk + bpf) as u64;
            for q in 0..4 {
                st.dmove[q] += bdm[q] as u64;
            }
            let by = (f.vpos[i + bh as usize] - f.vpos[i]) as u64;
            st.bytes += by;
            let dist = (f.pos[r as usize] - f.pos[brp as usize]) as u64;
            let c = dcls(dist);
            st.dist_ev[c] += 1;
            st.dist_bytes[c] += by;
            st.hh[hcls(bh)] += 1;
            st.segs[segcls(bpk + bpf + 1)] += 1;
            if prev_copied {
                st.b2b += 1;
            }
            prev_copied = true;
            i += bh as usize;
        } else {
            walked[r as usize] = true;
            prev_copied = false;
            i += 1;
        }
    }
    st
}

#[derive(Clone, Copy)]
struct Stk {
    t0: u32,
    s0: u32,
    h: u32,
    d: i32,
    probes: u32,
}
#[derive(Clone, Copy)]
struct Rec {
    h: u32,
    resume: u32,
    s0: u32,
    probes: u32,
    used: bool,
}

struct Lane {
    active: bool,
    cur: u32,
    first: bool,
    stacks: Vec<Stk>,
    wait: bool,
}

fn end_stack(s: &Stk, resume: u32, th: u32, visited: &[u8], flag: &mut [u32], recs: &mut Vec<Rec>, st: &mut St) {
    if s.h < th {
        return;
    }
    let t0 = s.t0 as usize;
    if visited[t0] != 0 {
        st.regs_dead += 1;
        return;
    }
    let idx = flag[t0];
    if idx != u32::MAX && recs[idx as usize].h >= s.h {
        st.regs_shadow += 1;
        return;
    }
    if idx != u32::MAX {
        st.regs_over += 1;
    }
    flag[t0] = recs.len() as u32;
    recs.push(Rec { h: s.h, resume, s0: s.s0, probes: s.probes, used: false });
    st.regs += 1;
}

/// Open's chase schedule with walker-side cable tracking. copies = false gives the baseline
/// quanta. hp = minimum stack length before a break is probed (MO). sentinel = flag hits are
/// detected at the quantum end (Open's sentinel path) instead of by an in-loop branch.
#[allow(clippy::too_many_arguments)]
fn lanes(f: &Frame, cum: &[u32], is_anchor: &[bool], at: &[u32], th: u32, mode: Mode, hp: u32, copies: bool, sentinel: bool) -> St {
    let m = f.m;
    let nl = if m <= 65536 { 8 } else { 12 };
    let nseg = at.len();
    let mut visited = vec![0u8; m];
    let mut flag = vec![u32::MAX; m];
    let mut recs: Vec<Rec> = Vec::new();
    let mut st = St::default();
    let mut lanes: Vec<Lane> = (0..nl)
        .map(|k| Lane { active: true, cur: at[k], first: true, stacks: Vec::with_capacity(32), wait: false })
        .collect();
    let mut next_seg = nl;
    let mut taken = 0usize;
    let mut kept: Vec<Stk> = Vec::with_capacity(64);
    loop {
        let mut any = false;
        for _step in 0..32 {
            for k in 0..nl {
                let ln = &mut lanes[k];
                if !ln.active {
                    continue;
                }
                any = true;
                if ln.wait {
                    st.wasted_wait += 1;
                    continue;
                }
                let x = ln.cur as usize;
                if is_anchor[x] && !ln.first {
                    // segment end: live stacks end; the next target of each is x + d
                    for s in ln.stacks.drain(..) {
                        let res = (x as i64 + s.d as i64) as u32;
                        end_stack(&s, res, th, &visited, &mut flag, &mut recs, &mut st);
                    }
                    ln.active = false;
                    continue;
                }
                ln.first = false;
                if copies && flag[x] != u32::MAX {
                    if sentinel {
                        // the flag reads as a stop code; the lane idles until the quantum ends
                        ln.wait = true;
                        continue;
                    }
                    do_copy(f, x, ln, &mut visited, &mut flag, &mut recs, &mut st, &mut taken, th);
                    continue;
                }
                // walk x
                visited[x] = 1;
                taken += 1;
                st.walked += 1;
                st.stack_steps += ln.stacks.len() as u64;
                let nx = f.nxt[x] as i64;
                kept.clear();
                for s in ln.stacks.drain(..) {
                    let mut s = s;
                    let t = x as i64 + s.d as i64;
                    let tu = t as usize;
                    if visited[tu] != 0 {
                        st.stack_drop_visited += 1;
                        continue;
                    }
                    if chain(cum, x as i64, t) {
                        s.h += 1;
                        kept.push(s);
                    } else if mode != Mode::SO && s.h >= hp && !is_anchor[x] && !is_anchor[tu] && f.weq(x, tu) {
                        s.h += 1;
                        s.probes += 1;
                        st.probes_ok += 1;
                        let tn = f.nxt[tu] as i64;
                        let dn = tn - nx;
                        if dn.abs() > 15 {
                            end_stack(&s, tn as u32, th, &visited, &mut flag, &mut recs, &mut st);
                        } else {
                            s.d = dn as i32;
                            kept.push(s);
                        }
                    } else {
                        if mode != Mode::SO && s.h >= hp {
                            st.probes_fail += 1;
                        }
                        end_stack(&s, tu as u32, th, &visited, &mut flag, &mut recs, &mut st);
                    }
                }
                // de-duplicate converged stacks (same next target): keep the longest
                kept.sort_by(|a, b| a.d.cmp(&b.d).then(b.h.cmp(&a.h)));
                kept.dedup_by(|a, b| a.d == b.d);
                // new stacks at this visit
                for d in -15i64..=15 {
                    if d == 0 {
                        continue;
                    }
                    let t = x as i64 + d;
                    if t < 0 || t >= m as i64 || visited[t as usize] != 0 || !chain(cum, x as i64, t) {
                        continue;
                    }
                    if kept.iter().any(|s| s.d as i64 == d) {
                        continue;
                    }
                    kept.push(Stk { t0: t as u32, s0: x as u32, h: 1, d: d as i32, probes: 0 });
                    st.stacks_started += 1;
                }
                ln.stacks.extend(kept.drain(..));
                ln.cur = nx as u32;
            }
        }
        st.quanta += 1;
        for k in 0..nl {
            let ln = &mut lanes[k];
            if ln.wait {
                ln.wait = false;
                let x = ln.cur as usize;
                do_copy(f, x, ln, &mut visited, &mut flag, &mut recs, &mut st, &mut taken, th);
            }
        }
        for k in 0..nl {
            if !lanes[k].active && next_seg < nseg {
                let ln = &mut lanes[k];
                ln.active = true;
                ln.cur = at[next_seg];
                ln.first = true;
                ln.stacks.clear();
                next_seg += 1;
            }
        }
        if !any && next_seg >= nseg {
            break;
        }
    }
    assert_eq!(taken, m, "taken == m");
    assert!(visited.iter().all(|&v| v != 0));
    st.recs_unused = recs.iter().filter(|r| !r.used).count() as u64;
    st
}

#[allow(clippy::too_many_arguments)]
fn do_copy(f: &Frame, x: usize, ln: &mut Lane, visited: &mut [u8], flag: &mut [u32], recs: &mut Vec<Rec>, st: &mut St, taken: &mut usize, th: u32) {
    let ri = flag[x] as usize;
    let rec = recs[ri];
    // the copying lane's own live stacks end here (x is not walked); the next target of each is x + d
    let live: Vec<Stk> = ln.stacks.drain(..).collect();
    for s in live {
        let res = (x as i64 + s.d as i64) as u32;
        end_stack(&s, res, th, visited, flag, recs, st);
    }
    let (mut s, mut t) = (rec.s0 as usize, x);
    let v0 = f.vidx[x] as usize;
    for k in 0..rec.h as usize {
        assert_eq!(visited[t], 0, "copied target visit unvisited");
        assert_eq!(f.vidx[t] as usize, v0 + k, "copied target visits follow the tour");
        assert_eq!(visited[s], 1, "strict: source visit walked");
        assert!(f.weq(s, t), "copied word equals the source's");
        visited[t] = 2;
        if f.lit_rank[t] {
            st.skip_lit += 1;
        }
        s = f.nxt[s] as usize;
        t = f.nxt[t] as usize;
    }
    assert_eq!(t as u32, rec.resume, "resume rank exact");
    *taken += rec.h as usize;
    recs[ri].used = true;
    st.events += 1;
    st.skip += rec.h as u64;
    st.probe_visits += rec.probes as u64;
    let by = (f.vpos[v0 + rec.h as usize] - f.vpos[v0]) as u64;
    st.bytes += by;
    let (pt, ps) = (f.pos[x] as u64, f.pos[rec.s0 as usize] as u64);
    let dist = if pt > ps { pt - ps } else { ps - pt };
    let c = dcls(dist);
    st.dist_ev[c] += 1;
    st.dist_bytes[c] += by;
    st.hh[hcls(rec.h)] += 1;
    st.segs[segcls(rec.probes + 1)] += 1;
    if pt < ps {
        st.rev_events += 1;
        st.rev_skip += rec.h as u64;
        st.rev_bytes += by;
    }
    ln.cur = rec.resume;
}

fn env_ths() -> Vec<u32> {
    match std::env::var("MO_THS") {
        Ok(v) => v.split(',').map(|x| x.parse().unwrap()).collect(),
        Err(_) => vec![1, 2, 4, 8, 16, 32],
    }
}
fn env_only() -> Option<Vec<String>> {
    std::env::var("MO_ONLY").ok().map(|v| v.split(',').map(|x| x.to_string()).collect())
}

fn run_mode(f: &Frame, pre: &str) -> Vec<String> {
    let m = f.m;
    // text frame: twin bits cleared at the primary and its predecessor (W1 twin_check.py)
    let mut tw = f.twin.clone();
    for x in [f.pr as i64 - 1, f.pr as i64] {
        if x >= 0 && (x as usize) < m {
            tw[x as usize] = false;
        }
    }
    let twins_text: u64 = tw.iter().filter(|&&b| b).count() as u64;
    let cum = cum_of(&tw);
    // lanes frame: 96 anchors, bits cleared at each anchor and its predecessor
    let nseg = 96usize;
    let at: Vec<u32> = (0..nseg).map(|i| ((f.pr + i * m / nseg) % m) as u32).collect();
    let mut is_anchor = vec![false; m];
    for &a in &at {
        is_anchor[a as usize] = true;
    }
    let mut twl = f.twin.clone();
    for &a in &at {
        let a = a as i64;
        for x in [a - 1, a] {
            if x >= 0 && (x as usize) < m {
                twl[x as usize] = false;
            }
        }
    }
    let cuml = cum_of(&twl);
    let mut parts = vec![
        format!("\"{pre}twins\":{twins_text}"),
        format!("\"{pre}twins_lanes\":{}", twl.iter().filter(|&&b| b).count()),
    ];
    let ths = env_ths();
    let only = env_only();
    let want = |nm: &str| only.as_ref().map(|o| o.iter().any(|x| x == nm)).unwrap_or(true);
    for (nm, mode) in [("text_so", Mode::SO), ("text_mo", Mode::MO), ("text_mof", Mode::MOF)] {
        if !want(nm) {
            continue;
        }
        let v: Vec<String> = ths.iter().map(|&th| text_greedy(f, &cum, th, mode).js()).collect();
        parts.push(format!("\"{pre}{nm}\":[{}]", v.join(",")));
    }
    let base = lanes(f, &cuml, &is_anchor, &at, 1, Mode::SO, 1, false, false);
    parts.push(format!("\"{pre}lanes_base_quanta\":{}", base.quanta));
    for (nm, mode, hp, sent) in [
        ("lanes_so", Mode::SO, 1, false),
        ("lanes_mo1", Mode::MO, 1, false),
        ("lanes_mo2", Mode::MO, 2, false),
        ("lanes_mo4", Mode::MO, 4, false),
        ("lanes_mo8", Mode::MO, 8, false),
        ("lanes_mo16", Mode::MO, 16, false),
        ("lanes_mo32", Mode::MO, 32, false),
        ("lanes_so_sent", Mode::SO, 1, true),
        ("lanes_mo4_sent", Mode::MO, 4, true),
    ] {
        if !want(nm) || (nm == "lanes_mo32" && only.is_none()) {
            continue;
        }
        let v: Vec<String> = ths.iter().map(|&th| lanes(f, &cuml, &is_anchor, &at, th, mode, hp, true, sent).js()).collect();
        parts.push(format!("\"{pre}{nm}\":[{}]", v.join(",")));
    }
    parts
}

fn run_block(data: &str, sset: &str, id: usize, bands: &str) -> String {
    let mut f = build(data, sset, id);
    let lits = f.lit_rank.iter().filter(|&&b| b).count();
    let mut parts = vec![format!("\"sset\":\"{sset}\",\"id\":{id},\"n\":{},\"m\":{},\"lits\":{lits}", f.n, f.m)];
    if std::env::var("MO_CODE_ONLY").is_err() || bands.is_empty() {
        parts.extend(run_mode(&f, ""));
    }
    if !bands.is_empty() {
        set_codes(&mut f, &format!("{bands}/{sset}/b{id:04}.band"));
        parts.extend(run_mode(&f, "c_"));
    }
    format!("{{{}}}", parts.join(","))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    assert!(a.len() >= 6, "usage: mo-census DATA_DIR SSET THREADS BANDS_DIR|- ID...");
    let data = a[1].clone();
    let sset = a[2].clone();
    let nth: usize = a[3].parse().unwrap();
    let bands = if a[4] == "-" { String::new() } else { a[4].clone() };
    let ids: Vec<usize> = a[5..].iter().map(|x| x.parse().unwrap()).collect();
    if sset == "x1" {
        assert!(ids.iter().all(|&i| i < 117), "x1: TRAIN only (ord < 117)");
    } else {
        assert!(ids.iter().all(|&i| i % 50 == 0), "distinct: DEV only (ord % 50 == 0)");
    }
    let q = Arc::new(Mutex::new(ids));
    let mut hs = Vec::new();
    for _ in 0..nth {
        let q = Arc::clone(&q);
        let (data, sset, bands) = (data.clone(), sset.clone(), bands.clone());
        hs.push(std::thread::spawn(move || loop {
            let id = match q.lock().unwrap().pop() {
                Some(i) => i,
                None => break,
            };
            let s = run_block(&data, &sset, id, &bands);
            println!("{s}");
        }));
    }
    for h in hs {
        h.join().unwrap();
    }
}
