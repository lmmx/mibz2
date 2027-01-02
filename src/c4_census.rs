//! Opt-in C4 fresh whole-output inverse-BWT census (behind `--features c4-census`).
//! Pure safe Rust; never compiled into default builds.
#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Default, Clone, Debug)]
pub struct ChaseSim {
    pub n_anchors: usize,
    pub lanes: usize,
    pub quantum: usize,
    pub total_steps: u64,
    pub ideal_steps: f64,
    pub drain_steps: u64,
    pub overshoot_codes: u64,
    pub pages_128: u64,
    pub pages_256: u64,
    pub pages_512: u64,
    pub pages_1024: u64,
}

#[derive(Default, Clone, Debug)]
pub struct BlockCensus {
    pub m: usize,
    pub bits: u32,
    pub end: usize,
    pub num_codes: usize,
    pub stop: usize,
    pub long_bytes: usize,
    pub is_direct: bool,
    pub evac_codes: usize,
    pub down_edges: usize,
    pub up_edges: usize,
    pub fixed_edges: usize,
    pub lit_edges: usize,
    pub short_edges: usize,
    pub long_edges: usize,
    pub same_cl_edges: usize,
    // Lever 1 simulations (surviving visits out of m)
    pub l1_two_sweep_unbounded: usize,
    pub l1_two_sweep_64b: usize,
    pub l1_down_only_64b: usize,
    pub l1_down_only_unbounded: usize,
    pub l1_down_litpair_u32_removed: usize,
    pub l1_down_litpair_u32_distinct: usize,
    pub l1_down_shortpair_u32_removed: usize,
    pub l1_down_shortpair_u32_distinct: usize,
    pub l1_down_shortpair_capped_removed: usize,
    // Lever 2 simulations
    pub chase_sims: Vec<ChaseSim>,
    pub golden96_steps: u64,
    pub golden256_steps: u64,
}

static RECORDS: Mutex<Vec<BlockCensus>> = Mutex::new(Vec::new());

pub fn clear() {
    RECORDS.lock().unwrap().clear();
}

pub fn take() -> Vec<BlockCensus> {
    std::mem::take(&mut *RECORDS.lock().unwrap())
}

fn simulate_chase(
    links: &[u32],
    root: u32,
    bits: u32,
    n_anchors: usize,
    lanes: usize,
    quantum: usize,
    golden: bool,
) -> ChaseSim {
    let m = links.len();
    let mask = (1u32 << bits) - 1;
    let mut is_anchor = vec![false; m];
    let mut anchors = Vec::with_capacity(n_anchors);
    if !golden {
        for i in 0..n_anchors {
            let a = (root as usize + i * m / n_anchors) % m;
            if !is_anchor[a] {
                is_anchor[a] = true;
                anchors.push(a);
            }
        }
    } else {
        // Golden-ratio quasirandom anchor placement
        let mut x = root as usize;
        let step = ((m as f64) * 0.6180339887498949) as usize | 1;
        for _ in 0..n_anchors {
            while is_anchor[x] {
                x = (x + 1) % m;
            }
            is_anchor[x] = true;
            anchors.push(x);
            x = (x + step) % m;
        }
    }

    // Measure exact segment lengths from each anchor
    let na = anchors.len();
    let mut seg_lens = vec![0usize; na];
    for (idx, &a) in anchors.iter().enumerate() {
        let mut cur = (links[a] & mask) as usize;
        let mut len = 1usize;
        while !is_anchor[cur] && len <= m {
            cur = (links[cur] & mask) as usize;
            len += 1;
        }
        seg_lens[idx] = len;
    }

    let mut pages_128 = 0u64;
    let mut pages_256 = 0u64;
    let mut pages_512 = 0u64;
    let mut pages_1024 = 0u64;
    for &sl in &seg_lens {
        pages_128 += sl.div_ceil(128) as u64;
        pages_256 += sl.div_ceil(256) as u64;
        pages_512 += sl.div_ceil(512) as u64;
        pages_1024 += sl.div_ceil(1024) as u64;
    }

    // Simulate exact QUANTUM-batched lane execution
    let mut rem = vec![0usize; lanes];
    let mut active = vec![false; lanes];
    let mut next = 0usize;
    for l in 0..lanes {
        if next < na {
            rem[l] = seg_lens[next];
            active[l] = true;
            next += 1;
        }
    }
    let mut complete = 0usize;
    let mut total_steps = 0u64;
    let mut drain_steps = 0u64;
    let mut overshoot_codes = 0u64;
    while complete < na {
        let live_lanes = active.iter().filter(|&&a| a).count();
        total_steps += quantum as u64;
        if live_lanes < lanes {
            drain_steps += quantum as u64;
        }
        for l in 0..lanes {
            if !active[l] {
                continue;
            }
            if rem[l] <= quantum {
                overshoot_codes += (quantum - rem[l]) as u64;
                complete += 1;
                if next < na {
                    rem[l] = seg_lens[next];
                    next += 1;
                } else {
                    active[l] = false;
                    rem[l] = 0;
                }
            } else {
                rem[l] -= quantum;
            }
        }
    }

    ChaseSim {
        n_anchors: na,
        lanes,
        quantum,
        total_steps,
        ideal_steps: m as f64 / lanes as f64,
        drain_steps,
        overshoot_codes,
        pages_128,
        pages_256,
        pages_512,
        pages_1024,
    }
}

/// 64-bit packet capacity check (matching PR #4232 CONTRACT):
/// either up to 5 literals (0 non-literals), OR 1 non-literal + up to 3 literals.
#[inline]
fn can_merge_64b(a_lits: u8, a_nonlit: u8, b_lits: u8, b_nonlit: u8) -> bool {
    let nl = a_nonlit + b_nonlit;
    let lt = a_lits + b_lits;
    (nl == 0 && lt <= 5) || (nl == 1 && lt <= 3)
}

pub(crate) fn record_block(
    links: &[u32],
    root: u32,
    bits: u32,
    widths: &[u8],
    long_bytes: usize,
    end: usize,
    is_direct: bool,
    evac_codes: usize,
) {
    let m = links.len();
    let mask = (1u32 << bits) - 1;
    let stop = ((u32::MAX >> bits).min(u16::MAX as u32)) as usize;
    let num_codes = widths.len();

    let mut down_edges = 0usize;
    let mut up_edges = 0usize;
    let mut fixed_edges = 0usize;
    let mut lit_edges = 0usize;
    let mut short_edges = 0usize;
    let mut long_edges = 0usize;
    let mut same_cl_edges = 0usize;

    let mut protected = vec![false; m];
    for i in 0..96usize {
        protected[(root as usize + i * m / 96) % m] = true;
    }

    for (x, &e) in links.iter().enumerate() {
        let y = (e & mask) as usize;
        let c = (e >> bits) as usize;
        if y < x {
            down_edges += 1;
        } else if y > x {
            up_edges += 1;
        } else {
            fixed_edges += 1;
        }
        if (y >> 4) == (x >> 4) {
            same_cl_edges += 1;
        }
        if c < 256 {
            lit_edges += 1;
        } else if widths.get(c).copied().unwrap_or(0) == 255 {
            long_edges += 1;
        } else {
            short_edges += 1;
        }
    }

    // L1a: Two-sweep return to minima (PR #4232):
    // Sweep 1 (down edges ascending): x -> y with y < x.
    // Sweep 2 (up edges descending): x -> y with y > x.
    // A node x is absorbed iff it is NOT protected, NOT fixed, and NOT a local minimum (down->up)
    // and its predecessor can absorb it within the packet bound.
    // Exact bottom-up packet count matching PR #4232:
    // First determine packet shape (lits, nonlits) resolved from each node.
    let mut pkt_unb_roots = 0usize; // count of roots (= visits executed)
    let mut lits_64 = vec![0u8; m];
    let mut nl_64 = vec![0u8; m];
    let mut is_root_unb = vec![false; m];
    let mut is_root_64 = vec![false; m];

    // Init each node's own command
    for (x, &e) in links.iter().enumerate() {
        let c = (e >> bits) as usize;
        if c < 256 {
            lits_64[x] = 1;
        } else {
            nl_64[x] = 1;
        }
    }

    // Sweep 1: down edges (y < x) ascending x = 0..m
    for x in 0..m {
        let e = links[x];
        let y = (e & mask) as usize;
        if y == x {
            is_root_unb[x] = true;
            is_root_64[x] = true;
            continue;
        }
        if y < x {
            let y_next = (links[y] & mask) as usize;
            let y_is_up = y_next > y;
            let y_is_fixed = y_next == y;
            if protected[y] || y_is_up || y_is_fixed {
                // y is a root (local minimum / fixed / protected)
                is_root_unb[y] = true;
                is_root_64[y] = true;
            } else {
                // down -> down: y already resolved!
                if can_merge_64b(lits_64[x], nl_64[x], lits_64[y], nl_64[y]) {
                    lits_64[x] += lits_64[y];
                    nl_64[x] += nl_64[y];
                } else {
                    is_root_64[y] = true;
                }
            }
        }
    }
    // Count down-only roots (if we stopped after Sweep 1 and made all up edges roots!)
    let mut l1_down_only_unbounded = 0usize;
    let mut l1_down_only_64b = 0usize;
    for x in 0..m {
        let y = (links[x] & mask) as usize;
        let is_up_or_fixed = y >= x;
        if protected[x] || is_up_or_fixed || is_root_unb[x] {
            l1_down_only_unbounded += 1;
        }
        if protected[x] || is_up_or_fixed || is_root_64[x] {
            l1_down_only_64b += 1;
        }
    }

    // Sweep 2: up edges (y > x) descending x = m-1..=0
    for x in (0..m).rev() {
        let e = links[x];
        let y = (e & mask) as usize;
        if y > x {
            let y_next = (links[y] & mask) as usize;
            let y_is_fixed = y_next == y;
            if protected[y] || y_is_fixed {
                is_root_unb[y] = true;
                is_root_64[y] = true;
            } else {
                // y is either up (already resolved in Sweep 2) or down (resolved in Sweep 1)
                if can_merge_64b(lits_64[x], nl_64[x], lits_64[y], nl_64[y]) {
                    lits_64[x] += lits_64[y];
                    nl_64[x] += nl_64[y];
                } else {
                    is_root_64[y] = true;
                }
            }
        }
    }
    let mut l1_two_sweep_64b = 0usize;
    for x in 0..m {
        if protected[x] || is_root_unb[x] {
            pkt_unb_roots += 1;
        }
        if protected[x] || is_root_64[x] {
            l1_two_sweep_64b += 1;
        }
    }

    // L1c: Single-pass 1-hop down-only in 32-bit u32 links (no 64-bit expansion!)
    // Skip y when y < x, !protected[y], and (code_x, code_y) fits inline (<= 16 bytes)
    // Track both literal-only pairs and any short-inline pairs, and distinct pair counts vs free_codes.
    let mut lit_pairs: HashMap<u32, usize> = HashMap::new();
    let mut short_pairs: HashMap<u32, usize> = HashMap::new();
    let mut skipped_lit = vec![false; m];
    let mut skipped_short = vec![false; m];
    let mut l1_down_litpair_u32_removed = 0usize;
    let mut l1_down_shortpair_u32_removed = 0usize;
    for x in 0..m {
        let e = links[x];
        let y = (e & mask) as usize;
        if y < x && !protected[y] {
            let cx = (e >> bits) as usize;
            let cy = (links[y] >> bits) as usize;
            let lx = widths.get(cx).copied().unwrap_or(255);
            let ly = widths.get(cy).copied().unwrap_or(255);
            if cx < 256 && cy < 256 && !skipped_lit[y] && !skipped_lit[x] {
                let key = ((cx as u32) << 16) | (cy as u32);
                *lit_pairs.entry(key).or_insert(0) += 1;
                skipped_lit[y] = true;
                l1_down_litpair_u32_removed += 1;
            }
            if lx != 255 && ly != 255 && (lx as usize + ly as usize) <= 16 && !skipped_short[y] && !skipped_short[x] {
                let key = ((cx as u32) << 16) | (cy as u32);
                *short_pairs.entry(key).or_insert(0) += 1;
                skipped_short[y] = true;
                l1_down_shortpair_u32_removed += 1;
            }
        }
    }
    let free_codes = stop.saturating_sub(num_codes);
    let mut counts: Vec<usize> = short_pairs.values().copied().collect();
    counts.sort_unstable_by(|a, b| b.cmp(a));
    let l1_down_shortpair_capped_removed: usize = counts.iter().take(free_codes).sum();

    // Lever 2 simulations
    let configs = [
        (96, 12, 32),
        (96, 12, 16),
        (192, 12, 32),
        (192, 12, 16),
        (256, 12, 32),
        (256, 12, 16),
        (384, 12, 16),
        (512, 12, 16),
        (96, 8, 32),
        (192, 16, 16),
        (256, 16, 16),
    ];
    let mut chase_sims = Vec::with_capacity(configs.len());
    for &(na, l, q) in &configs {
        if m >= na {
            chase_sims.push(simulate_chase(links, root, bits, na, l, q, false));
        }
    }
    let golden96_steps = if m >= 96 {
        simulate_chase(links, root, bits, 96, 12, 32, true).total_steps
    } else {
        0
    };
    let golden256_steps = if m >= 256 {
        simulate_chase(links, root, bits, 256, 12, 16, true).total_steps
    } else {
        0
    };

    RECORDS.lock().unwrap().push(BlockCensus {
        m,
        bits,
        end,
        num_codes,
        stop,
        long_bytes,
        is_direct,
        evac_codes,
        down_edges,
        up_edges,
        fixed_edges,
        lit_edges,
        short_edges,
        long_edges,
        same_cl_edges,
        l1_two_sweep_unbounded: pkt_unb_roots,
        l1_two_sweep_64b,
        l1_down_only_64b,
        l1_down_only_unbounded,
        l1_down_litpair_u32_removed,
        l1_down_litpair_u32_distinct: lit_pairs.len(),
        l1_down_shortpair_u32_removed,
        l1_down_shortpair_u32_distinct: short_pairs.len(),
        l1_down_shortpair_capped_removed,
        chase_sims,
        golden96_steps,
        golden256_steps,
    });
}
