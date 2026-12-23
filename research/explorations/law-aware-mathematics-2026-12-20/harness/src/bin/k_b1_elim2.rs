//! Real-data kernel `k_b1_elim2`: 233 Open Wikidata blocks (`2,668,970` steps).
//! Compares exact final node widths & active lists on real `WordIET` arenas:
//!   Arm 0: 1-block `eliminate_narrow` (V6b-style, branched `botWins`/`topWins`/`equal`)
//!   Arm 1: 2-block interleaved `eliminate_narrow` (branched — isolates 2-block ILP alone)
//!   Arm 2: 2-block interleaved Z2-symmetric branch-free `eliminate_narrow` (cmov unifying
//!          `botWins` & `topWins` across 2 independent blocks!)

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::path::Path;
use std::time::Instant;

const LIMIT: u32 = 16;

#[derive(Clone)]
struct ArenaInit {
    nodes: usize,
    init_a: Vec<u32>, // 4 u32 per node: [links0(prev|next<<16), links1(prev|next<<16), width, word_len]
    remaining: u32,
}

fn load_open_ids(path: &Path) -> Vec<bool> {
    let txt = std::fs::read_to_string(path).expect("read block-costs.tsv");
    let mut out = vec![false; 431];
    for (i, line) in txt.lines().enumerate() {
        if i == 0 || line.trim().is_empty() { continue; }
        let c: Vec<&str> = line.split('\t').collect();
        if c[1] == "1" { out[c[0].parse::<usize>().unwrap()] = true; }
    }
    out
}

fn build_arena(l: &[u8], counts: &[u32; 256], p: u32) -> ArenaInit {
    // Build domain & image piece lists matching RankGaps.lean (retained coords)
    struct Piece { byte: u8, width: u32, is_gap: bool, id: u32 }
    let mut pieces = Vec::new();
    let mut i = 0usize;
    let mut x = 0u32;
    let mut m = 0u32;
    while i < l.len() {
        let c = l[i];
        let mut j = i + 1;
        while j < l.len() && l[j] == c { j += 1; }
        let w = (j - i) as u32;
        if w <= LIMIT {
            pieces.push((x, c, w, true));
            m += w;
        } else if p >= x && p < x + w {
            let left = p - x;
            let right = (x + w) - (p + 1);
            if left > 0 { pieces.push((x, c, left, false)); }
            pieces.push((p, c, 1, true));
            m += 1;
            if right > 0 { pieces.push((p + 1, c, right, false)); }
        } else {
            pieces.push((x, c, w, false));
        }
        x += w;
        i = j;
    }
    let _ = counts;
    // Domain order: strips + domain gaps
    let mut dom = Vec::new();
    let mut prev = 0u32;
    let mut cur = 0u32;
    let mut next_id = 1u32;
    let mut strip_ids = Vec::new();
    for &(px, _c, w, keep) in &pieces {
        let _ = px;
        if keep { cur += w; }
        else {
            if cur > prev { dom.push((next_id, cur - prev, true)); next_id += 1; }
            let id = next_id; next_id += 1;
            strip_ids.push(id);
            dom.push((id, w, false));
            prev = cur;
        }
    }
    if cur > prev { dom.push((next_id, cur - prev, true)); next_id += 1; }

    // Image order (stable sort by byte)
    let mut img_pieces: Vec<(usize, u8, u32, bool)> = pieces.iter().enumerate().map(|(k, &(_, c, w, kp))| (k, c, w, kp)).collect();
    img_pieces.sort_by_key(|&(k, c, _, _)| (c, k));
    let mut strip_idx_by_k = vec![0u32; pieces.len()];
    let mut si = 0usize;
    for (k, &(_, _, _, keep)) in pieces.iter().enumerate() {
        if !keep { strip_idx_by_k[k] = strip_ids[si]; si += 1; }
    }
    let mut img = Vec::new();
    prev = 0; cur = 0;
    for &(k, _c, w, keep) in &img_pieces {
        if keep { cur += w; }
        else {
            if cur > prev { img.push((next_id, cur - prev, true)); next_id += 1; }
            img.push((strip_idx_by_k[k], w, false));
            prev = cur;
        }
    }
    if cur > prev { img.push((next_id, cur - prev, true)); next_id += 1; }
    let nodes = next_id as usize;
    let mut a = vec![0u32; 4 * nodes];
    // side 0 = image gaps ++ dom; side 1 = dom gaps ++ img
    let mut s0 = Vec::with_capacity(nodes);
    s0.push(0u32);
    for &(id, w, ig) in &img { if ig { s0.push(id); a[4 * id as usize + 2] = w; a[4 * id as usize + 3] = 1; } }
    for &(id, w, ig) in &dom { s0.push(id); a[4 * id as usize + 2] = w; a[4 * id as usize + 3] = if ig { 1 } else { 1 }; }
    let mut s1 = Vec::with_capacity(nodes);
    s1.push(0u32);
    for &(id, _, ig) in &dom { if ig { s1.push(id); } }
    for &(id, _, _) in &img { s1.push(id); }

    let link = |a: &mut [u32], side: usize, seq: &[u32]| {
        let len = seq.len();
        for idx in 0..len {
            let u = seq[idx] as usize;
            let pr = seq[(idx + len - 1) % len];
            let nx = seq[(idx + 1) % len];
            a[4 * u + side] = pr | (nx << 16);
        }
    };
    link(&mut a, 0, &s0);
    link(&mut a, 1, &s1);
    let sum0: u32 = s0.iter().skip(1).map(|&id| a[4 * id as usize + 2]).sum();
    let sum1: u32 = s1.iter().skip(1).map(|&id| a[4 * id as usize + 2]).sum();
    assert_eq!(sum0, sum1, "sum0={sum0} != sum1={sum1} (m={m}, n={})", l.len());
    // Note: in Open, strips + dom_gaps = n and strips + img_gaps = n; adding opposite terminals
    // makes BOTH lists total n + m, and eliminating `n` rows stops at width `m`.
    ArenaInit { nodes, init_a: a, remaining: sum0 - m }
}

#[inline(always)]
unsafe fn get_u16(a: *const u32, id: u32, side: usize, hi: usize) -> u32 {
    let p = (a as *const u16).add((id as usize) * 8 + side * 2 + hi);
    *p as u32
}

#[inline(always)]
unsafe fn set_u16(a: *mut u32, id: u32, side: usize, hi: usize, val: u32) {
    let p = (a as *mut u16).add((id as usize) * 8 + side * 2 + hi);
    *p = val as u16;
}

#[inline(always)]
unsafe fn step_one_branchless(
    ap: *mut u32,
    x: &mut u32,
    y: &mut u32,
    aw: &mut u32,
    bw: &mut u32,
    left: &mut u32,
    hash: &mut u64,
) {
    let (xv, yv, awv, bwv) = (*x, *y, *aw, *bw);
    if xv == yv {
        let px = get_u16(ap, xv, 0, 0);
        let py = get_u16(ap, xv, 1, 0);
        set_u16(ap, px, 0, 1, 0);
        set_u16(ap, py, 1, 1, 0);
        *left -= awv;
        *x = px;
        *y = py;
        *aw = *ap.add(px as usize * 4 + 2);
        *bw = *ap.add(py as usize * 4 + 2);
    } else if awv != bwv {
        // Z2-symmetric branch-free step unifying botWins (aw<bw) and topWins (aw>bw).
        // Mirrors out_scratch_flat.rs:1067-1111 with prev(0, side) held purely in registers.
        let top_wins = awv > bwv;
        let loser = if top_wins { yv } else { xv };
        let winner = if top_wins { xv } else { yv };
        let lside = if top_wins { 1usize } else { 0usize };
        let lw = if top_wins { bwv } else { awv };
        let ww = if top_wins { awv } else { bwv };
        *left -= lw;
        let pl = get_u16(ap, loser, lside, 0);
        set_u16(ap, pl, lside, 1, 0);
        let nw = get_u16(ap, winner, lside, 1);
        set_u16(ap, loser, lside, 0, winner);
        set_u16(ap, loser, lside, 1, nw);
        set_u16(ap, winner, lside, 1, loser);
        // Safe when nw == 0: writes prev(0, lside), never read inside the loop and restored at exit.
        set_u16(ap, nw, lside, 0, loser);
        *ap.add(loser as usize * 4 + 2) = lw;
        *hash = hash.wrapping_add(lw as u64 ^ loser as u64);
        let at_tail = nw == 0;
        let nl = if at_tail { loser } else { pl };
        let nlw = if at_tail { lw } else { *ap.add(pl as usize * 4 + 2) };
        let nww = ww - lw;
        if top_wins {
            *y = nl;
            *bw = nlw;
            *aw = nww;
        } else {
            *x = nl;
            *aw = nlw;
            *bw = nww;
        }
    } else {
        *left -= awv;
        let px = get_u16(ap, xv, 0, 0);
        set_u16(ap, px, 0, 1, 0);
        let py0 = get_u16(ap, yv, 0, 0);
        let ny0 = get_u16(ap, yv, 0, 1);
        set_u16(ap, xv, 0, 0, py0);
        set_u16(ap, xv, 0, 1, ny0);
        set_u16(ap, py0, 0, 1, xv);
        if ny0 != 0 {
            set_u16(ap, ny0, 0, 0, xv);
        }
        let py1 = get_u16(ap, yv, 1, 0);
        set_u16(ap, py1, 1, 1, 0);
        *ap.add(xv as usize * 4 + 2) = awv;
        *hash = hash.wrapping_add(awv as u64 ^ (xv as u64 * 3) ^ yv as u64);
        if ny0 != 0 {
            *x = px;
            *aw = *ap.add(px as usize * 4 + 2);
        }
        *y = py1;
        *bw = *ap.add(py1 as usize * 4 + 2);
    }
}

#[inline(always)]
unsafe fn step_one_branched(
    ap: *mut u32,
    x: &mut u32,
    y: &mut u32,
    aw: &mut u32,
    bw: &mut u32,
    left: &mut u32,
    hash: &mut u64,
) {
    let (xv, yv, awv, bwv) = (*x, *y, *aw, *bw);
    if xv == yv {
        *left -= awv;
        let px = get_u16(ap, xv, 0, 0);
        let py = get_u16(ap, xv, 1, 0);
        set_u16(ap, px, 0, 1, 0);
        set_u16(ap, py, 1, 1, 0);
        *x = px;
        *y = py;
        *aw = *ap.add(px as usize * 4 + 2);
        *bw = *ap.add(py as usize * 4 + 2);
    } else if awv < bwv {
        *left -= awv;
        let px = get_u16(ap, xv, 0, 0);
        set_u16(ap, px, 0, 1, 0);
        let ny = get_u16(ap, yv, 0, 1);
        set_u16(ap, xv, 0, 0, yv);
        set_u16(ap, xv, 0, 1, ny);
        set_u16(ap, yv, 0, 1, xv);
        if ny != 0 {
            set_u16(ap, ny, 0, 0, xv);
        }
        *ap.add(xv as usize * 4 + 2) = awv;
        *bw = bwv - awv;
        *hash = hash.wrapping_add(awv as u64 ^ xv as u64);
        if ny != 0 {
            *x = px;
            *aw = *ap.add(px as usize * 4 + 2);
        }
    } else if awv > bwv {
        *left -= bwv;
        let py = get_u16(ap, yv, 1, 0);
        set_u16(ap, py, 1, 1, 0);
        let nx = get_u16(ap, xv, 1, 1);
        set_u16(ap, yv, 1, 0, xv);
        set_u16(ap, yv, 1, 1, nx);
        set_u16(ap, xv, 1, 1, yv);
        if nx != 0 {
            set_u16(ap, nx, 1, 0, yv);
        }
        *ap.add(yv as usize * 4 + 2) = bwv;
        *aw = awv - bwv;
        *hash = hash.wrapping_add(bwv as u64 ^ yv as u64);
        if nx != 0 {
            *y = py;
            *bw = *ap.add(py as usize * 4 + 2);
        }
    } else {
        *left -= awv;
        let px = get_u16(ap, xv, 0, 0);
        set_u16(ap, px, 0, 1, 0);
        let py0 = get_u16(ap, yv, 0, 0);
        let ny0 = get_u16(ap, yv, 0, 1);
        set_u16(ap, xv, 0, 0, py0);
        set_u16(ap, xv, 0, 1, ny0);
        set_u16(ap, py0, 0, 1, xv);
        if ny0 != 0 {
            set_u16(ap, ny0, 0, 0, xv);
        }
        let py1 = get_u16(ap, yv, 1, 0);
        set_u16(ap, py1, 1, 1, 0);
        *ap.add(xv as usize * 4 + 2) = awv;
        *hash = hash.wrapping_add(awv as u64 ^ (xv as u64 * 3) ^ yv as u64);
        if ny0 != 0 {
            *x = px;
            *aw = *ap.add(px as usize * 4 + 2);
        }
        *y = py1;
        *bw = *ap.add(py1 as usize * 4 + 2);
    }
}

#[inline(always)]
unsafe fn store_tails(ap: *mut u32, x: u32, y: u32, aw: u32, bw: u32) {
    set_u16(ap, 0, 0, 0, x);
    set_u16(ap, 0, 1, 0, y);
    if x != 0 { *ap.add(x as usize * 4 + 2) = aw; }
    if y != 0 { *ap.add(y as usize * 4 + 2) = bw; }
}

/// Arm 0: 1-block register-chain `eliminate_narrow` (matches out_scratch_flat.rs:1016-1150)
#[inline(never)]
unsafe fn arm0_elim1_branched(a: &mut [u32], mut left: u32) -> (usize, u64) {
    let ap = a.as_mut_ptr();
    let mut x = get_u16(ap, 0, 0, 0);
    let mut y = get_u16(ap, 0, 1, 0);
    let mut aw = *ap.add(x as usize * 4 + 2);
    let mut bw = *ap.add(y as usize * 4 + 2);
    let mut steps = 0usize;
    let mut hash = 0u64;
    while left != 0 {
        let w = aw.min(bw);
        if w.wrapping_sub(1) >= left { break; }
        steps += 1;
        assert!(steps <= 1_000_000, "arm0 infinite loop: left={left} x={x} y={y} aw={aw} bw={bw}");
        step_one_branched(ap, &mut x, &mut y, &mut aw, &mut bw, &mut left, &mut hash);
    }
    store_tails(ap, x, y, aw, bw);
    assert_eq!(left, 0, "arm0 step out of range: left={left} x={x} y={y} aw={aw} bw={bw}");
    (steps, hash)
}

/// Arm 1: 1-block Z2-symmetric branch-free `eliminate_narrow` (row 216 control)
#[inline(never)]
unsafe fn arm1_elim1_z2_symm(a: &mut [u32], mut left: u32) -> (usize, u64) {
    let ap = a.as_mut_ptr();
    let mut x = get_u16(ap, 0, 0, 0);
    let mut y = get_u16(ap, 0, 1, 0);
    let mut aw = *ap.add(x as usize * 4 + 2);
    let mut bw = *ap.add(y as usize * 4 + 2);
    let mut steps = 0usize;
    let mut hash = 0u64;
    while left != 0 {
        let w = aw.min(bw);
        if w.wrapping_sub(1) >= left { break; }
        steps += 1;
        assert!(steps <= 1_000_000, "arm1 infinite loop: left={left} x={x} y={y} aw={aw} bw={bw}");
        step_one_branchless(ap, &mut x, &mut y, &mut aw, &mut bw, &mut left, &mut hash);
    }
    store_tails(ap, x, y, aw, bw);
    assert_eq!(left, 0, "arm1 step out of range: left={left} x={x} y={y} aw={aw} bw={bw}");
    (steps, hash)
}

/// Arm 2: 2-block interleaved branched `eliminate_narrow` (isolates 2-block ILP alone)
#[inline(never)]
unsafe fn arm2_elim2_branched(
    a0: &mut [u32], mut l0: u32,
    a1: &mut [u32], mut l1: u32,
) -> (usize, usize, u64, u64) {
    let ap0 = a0.as_mut_ptr();
    let ap1 = a1.as_mut_ptr();
    let (mut x0, mut y0) = (get_u16(ap0, 0, 0, 0), get_u16(ap0, 0, 1, 0));
    let (mut aw0, mut bw0) = (*ap0.add(x0 as usize * 4 + 2), *ap0.add(y0 as usize * 4 + 2));
    let (mut x1, mut y1) = (get_u16(ap1, 0, 0, 0), get_u16(ap1, 0, 1, 0));
    let (mut aw1, mut bw1) = (*ap1.add(x1 as usize * 4 + 2), *ap1.add(y1 as usize * 4 + 2));
    let (mut s0, mut s1) = (0usize, 0usize);
    let (mut h0, mut h1) = (0u64, 0u64);
    while l0 != 0 && l1 != 0 {
        if aw0.min(bw0).wrapping_sub(1) >= l0 || aw1.min(bw1).wrapping_sub(1) >= l1 { break; }
        s0 += 1; s1 += 1;
        assert!(s0 <= 1_000_000 && s1 <= 1_000_000, "arm2 infinite loop");
        step_one_branched(ap0, &mut x0, &mut y0, &mut aw0, &mut bw0, &mut l0, &mut h0);
        step_one_branched(ap1, &mut x1, &mut y1, &mut aw1, &mut bw1, &mut l1, &mut h1);
    }
    while l0 != 0 {
        if aw0.min(bw0).wrapping_sub(1) >= l0 { break; }
        s0 += 1;
        assert!(s0 <= 1_000_000, "arm2 tail0 infinite loop");
        step_one_branched(ap0, &mut x0, &mut y0, &mut aw0, &mut bw0, &mut l0, &mut h0);
    }
    while l1 != 0 {
        if aw1.min(bw1).wrapping_sub(1) >= l1 { break; }
        s1 += 1;
        assert!(s1 <= 1_000_000, "arm2 tail1 infinite loop");
        step_one_branched(ap1, &mut x1, &mut y1, &mut aw1, &mut bw1, &mut l1, &mut h1);
    }
    store_tails(ap0, x0, y0, aw0, bw0);
    store_tails(ap1, x1, y1, aw1, bw1);
    assert_eq!((l0, l1), (0, 0), "arm2 step out of range");
    (s0, s1, h0, h1)
}

/// Arm 3: 2-block interleaved Z2-symmetric branch-free `eliminate_narrow` (B1)
#[inline(never)]
unsafe fn arm3_elim2_z2_symm(
    a0: &mut [u32], mut l0: u32,
    a1: &mut [u32], mut l1: u32,
) -> (usize, usize, u64, u64) {
    let ap0 = a0.as_mut_ptr();
    let ap1 = a1.as_mut_ptr();
    let (mut x0, mut y0) = (get_u16(ap0, 0, 0, 0), get_u16(ap0, 0, 1, 0));
    let (mut aw0, mut bw0) = (*ap0.add(x0 as usize * 4 + 2), *ap0.add(y0 as usize * 4 + 2));
    let (mut x1, mut y1) = (get_u16(ap1, 0, 0, 0), get_u16(ap1, 0, 1, 0));
    let (mut aw1, mut bw1) = (*ap1.add(x1 as usize * 4 + 2), *ap1.add(y1 as usize * 4 + 2));
    let (mut s0, mut s1) = (0usize, 0usize);
    let (mut h0, mut h1) = (0u64, 0u64);
    while l0 != 0 && l1 != 0 {
        if aw0.min(bw0).wrapping_sub(1) >= l0 || aw1.min(bw1).wrapping_sub(1) >= l1 { break; }
        s0 += 1; s1 += 1;
        assert!(s0 <= 1_000_000 && s1 <= 1_000_000, "arm3 infinite loop");
        step_one_branchless(ap0, &mut x0, &mut y0, &mut aw0, &mut bw0, &mut l0, &mut h0);
        step_one_branchless(ap1, &mut x1, &mut y1, &mut aw1, &mut bw1, &mut l1, &mut h1);
    }
    while l0 != 0 {
        if aw0.min(bw0).wrapping_sub(1) >= l0 { break; }
        s0 += 1;
        assert!(s0 <= 1_000_000, "arm3 tail0 infinite loop");
        step_one_branchless(ap0, &mut x0, &mut y0, &mut aw0, &mut bw0, &mut l0, &mut h0);
    }
    while l1 != 0 {
        if aw1.min(bw1).wrapping_sub(1) >= l1 { break; }
        s1 += 1;
        assert!(s1 <= 1_000_000, "arm3 tail1 infinite loop");
        step_one_branchless(ap1, &mut x1, &mut y1, &mut aw1, &mut bw1, &mut l1, &mut h1);
    }
    store_tails(ap0, x0, y0, aw0, bw0);
    store_tails(ap1, x1, y1, aw1, bw1);
    assert_eq!((l0, l1), (0, 0), "arm3 step out of range");
    (s0, s1, h0, h1)
}

fn main() {
    let data = std::fs::read("corpora/wikidata.bz2").expect("read wikidata.bz2");
    let is_open = load_open_ids(Path::new("research/cost-map/results/block-costs.tsv"));
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut idx = 0usize;
    let mut arenas = Vec::with_capacity(233);
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let is_o = idx < is_open.len() && is_open[idx];
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        syms = b.syms;
        if is_o { arenas.push(build_arena(&ll, &counts, b.orig_ptr)); }
        idx += 1;
    }
    let n_pairs = arenas.len() / 2;
    let max_len = arenas.iter().map(|a| a.init_a.len()).max().unwrap();
    let mut w0 = vec![0u32; max_len];
    let mut w1 = vec![0u32; max_len];
    let mut tot_steps = 0usize;
    for p in 0..n_pairs {
        let (a0, a1) = (&arenas[2 * p], &arenas[2 * p + 1]);
        let (r0, r1) = unsafe {
            w0[..a0.init_a.len()].copy_from_slice(&a0.init_a);
            w1[..a1.init_a.len()].copy_from_slice(&a1.init_a);
            (arm0_elim1_branched(&mut w0[..a0.init_a.len()], a0.remaining),
             arm0_elim1_branched(&mut w1[..a1.init_a.len()], a1.remaining))
        };
        let (z0, z1) = unsafe {
            w0[..a0.init_a.len()].copy_from_slice(&a0.init_a);
            w1[..a1.init_a.len()].copy_from_slice(&a1.init_a);
            (arm1_elim1_z2_symm(&mut w0[..a0.init_a.len()], a0.remaining),
             arm1_elim1_z2_symm(&mut w1[..a1.init_a.len()], a1.remaining))
        };
        let (b0, b1) = unsafe {
            w0[..a0.init_a.len()].copy_from_slice(&a0.init_a);
            w1[..a1.init_a.len()].copy_from_slice(&a1.init_a);
            let (sa, sb, ha, hb) = arm2_elim2_branched(
                &mut w0[..a0.init_a.len()], a0.remaining,
                &mut w1[..a1.init_a.len()], a1.remaining,
            );
            ((sa, ha), (sb, hb))
        };
        let (t0, t1) = unsafe {
            w0[..a0.init_a.len()].copy_from_slice(&a0.init_a);
            w1[..a1.init_a.len()].copy_from_slice(&a1.init_a);
            let (sa, sb, ha, hb) = arm3_elim2_z2_symm(
                &mut w0[..a0.init_a.len()], a0.remaining,
                &mut w1[..a1.init_a.len()], a1.remaining,
            );
            ((sa, ha), (sb, hb))
        };
        assert_eq!(r0, z0, "arm1 mismatch blk {}", 2 * p);
        assert_eq!(r1, z1, "arm1 mismatch blk {}", 2 * p + 1);
        assert_eq!(r0, b0, "arm2 mismatch blk {}", 2 * p);
        assert_eq!(r1, b1, "arm2 mismatch blk {}", 2 * p + 1);
        assert_eq!(r0, t0, "arm3 mismatch blk {}", 2 * p);
        assert_eq!(r1, t1, "arm3 mismatch blk {}", 2 * p + 1);
        tot_steps += r0.0 + r1.0;
    }
    println!("EXACTNESS OK: {}/{} blocks ({} steps + hash exact)", n_pairs * 2, arenas.len(), tot_steps);

    let mut tm = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for r in 0..15 {
        for off in 0..4 {
            let arm = (r + off) % 4;
            let mut ns = 0u128;
            let mut chk = 0u64;
            for p in 0..n_pairs {
                let (a0, a1) = (&arenas[2 * p], &arenas[2 * p + 1]);
                w0[..a0.init_a.len()].copy_from_slice(&a0.init_a);
                w1[..a1.init_a.len()].copy_from_slice(&a1.init_a);
                let ts = Instant::now();
                unsafe {
                    match arm {
                        0 => {
                            let (_, h0) = arm0_elim1_branched(&mut w0[..a0.init_a.len()], a0.remaining);
                            let (_, h1) = arm0_elim1_branched(&mut w1[..a1.init_a.len()], a1.remaining);
                            chk = chk.wrapping_add(h0 ^ h1);
                        }
                        1 => {
                            let (_, h0) = arm1_elim1_z2_symm(&mut w0[..a0.init_a.len()], a0.remaining);
                            let (_, h1) = arm1_elim1_z2_symm(&mut w1[..a1.init_a.len()], a1.remaining);
                            chk = chk.wrapping_add(h0 ^ h1);
                        }
                        2 => {
                            let (_, _, h0, h1) = arm2_elim2_branched(
                                &mut w0[..a0.init_a.len()], a0.remaining,
                                &mut w1[..a1.init_a.len()], a1.remaining,
                            );
                            chk = chk.wrapping_add(h0 ^ h1);
                        }
                        _ => {
                            let (_, _, h0, h1) = arm3_elim2_z2_symm(
                                &mut w0[..a0.init_a.len()], a0.remaining,
                                &mut w1[..a1.init_a.len()], a1.remaining,
                            );
                            chk = chk.wrapping_add(h0 ^ h1);
                        }
                    }
                }
                ns += ts.elapsed().as_nanos();
            }
            std::hint::black_box(chk);
            tm[arm].push(ns as f64 / 1e6);
        }
    }
    for v in &mut tm { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); }
    let b0 = tm[0][7];
    let names = [
        "Arm 0: 1-blk V6b branched   ",
        "Arm 1: 1-blk Z2-symm b-free ",
        "Arm 2: 2-blk V6b branched   ",
        "Arm 3: 2-blk Z2-symm b-free ",
    ];
    for i in 0..4 {
        println!("{} : med={:6.2} ms [min={:.2}, max={:.2}] ({:.3}x, {:.2} ns/step)",
            names[i], tm[i][7], tm[i][0], tm[i][14], tm[i][7] / b0, tm[i][7] * 1e6 / tot_steps as f64);
    }
}
