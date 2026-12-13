//! Exact Rust reproduction of Persistent III's Full-Lap Weighted Relocation (`4adb502c`:
//! `research/inverse-floor/weighted.hpp` and `weighted.cpp`) on `corpora/wikidata.bz2`.
//!
//! Produces Workload W3:
//!   - All 24,643,809 Priority-N priority pieces across 431 blocks (mean 8.51 bytes/piece!)
//!   - Exact sparse RLE1 conflict-chain vertex weighting (11,985 accepted count vertices,
//!     344 counts at piece start, 463 zero-net-size edits)
//!   - Physical storage in descending root order, logical traversal by unpaid `psi(last)` links.

use mibz2::{block::Symbols, Kernels};

const INF: u32 = u32::MAX;

#[derive(Debug, Default)]
pub struct WeightedStats {
    pub blocks: usize,
    pub total_pieces: usize,
    pub total_expanded: usize,
    pub accepted_counts: usize,
    pub counts_at_front: usize,
    pub pieces_with_counts: usize,
    pub zero_delta_edited_pieces: usize,
    pub short_under_128: usize,
    pub short_bytes: usize,
    pub tiny_le_16: usize,
    pub tiny_bytes: usize,
    pub shipped_table_lookups: usize,
}

/// One block's materialized W3 weighted-relocation workload (ready for fair arm benchmarking).
pub struct WeightedBlock {
    pub crc: u32,
    pub total_len: usize,
    /// Physical storage buffer (descending root order) + 32-byte trailing red zone.
    pub phys_buf: Vec<u8>,
    /// Physical piece boundaries `offsets[0..M+1]` (u32, length M+1).
    pub offsets: Vec<u32>,
    /// Logical permutation `order[0..M]` mapping logical index -> physical piece index.
    pub order: Vec<u32>,
}

/// Build one block's exact Persistent III weighted-relocation pieces and verify every invariant.
pub fn build_weighted_block(
    b: &Symbols,
    active: &[bool],
    stats: &mut WeightedStats,
) -> WeightedBlock {
    let mut l = Vec::new();
    let mut counts = [0u32; 256];
    mibz2::mtf::mtf(b, &mut l, &mut counts, Kernels::detect()).unwrap();
    let n = l.len();
    let primary = b.orig_ptr as usize;

    // Build F bucket starts `c` and F byte array, plus `psi` and `lf`.
    let mut c = [0u32; 256];
    let mut sum = 0u32;
    for a in 0..256 {
        c[a] = sum;
        sum += counts[a];
    }
    assert_eq!(sum as usize, n);

    let mut f_byte = vec![0u8; n];
    for a in 0..256 {
        let lo = c[a] as usize;
        let hi = lo + counts[a] as usize;
        f_byte[lo..hi].fill(a as u8);
    }

    let mut next_c = c;
    let mut psi = vec![0u32; n];
    let mut lf = vec![0u32; n];
    for (x, &a) in l.iter().enumerate() {
        let y = next_c[a as usize] as usize;
        next_c[a as usize] += 1;
        psi[y] = x as u32;
        lf[x] = y as u32;
    }

    // 1. Sparse RLE1 candidate set D = Psi^4(I(aaaa)):
    //    y is in D iff L[y] == L[LF(y)] == L[LF^2(y)] == L[LF^3(y)].
    struct Node {
        y: u32,
        next: u32,
        gap: u32,
        label: u8,
        count: u8,
        root: bool,
        accept: bool,
        skip: bool,
    }
    let mut nodes: Vec<Node> = Vec::new();
    let mut node_at = vec![INF; n];
    for y in 0..n {
        let a = l[y];
        let y1 = lf[y] as usize;
        if l[y1] != a {
            continue;
        }
        let y2 = lf[y1] as usize;
        if l[y2] != a {
            continue;
        }
        let y3 = lf[y2] as usize;
        if l[y3] != a {
            continue;
        }
        let skip = n < 5 || y == primary || y1 == primary || y2 == primary || y3 == primary;
        let idx = nodes.len() as u32;
        node_at[y] = idx;
        nodes.push(Node {
            y: y as u32,
            next: INF,
            gap: 0,
            label: a,
            count: f_byte[y],
            root: true,
            accept: false,
            skip,
        });
    }

    // Link disjoint conflict chains (up to 4 LF steps back, stopping at primary).
    let alarm = if primary < n && node_at[primary] != INF && n >= 4 {
        node_at[primary]
    } else {
        INF
    };
    for i in 0..nodes.len() {
        if nodes[i].skip && i as u32 != alarm {
            continue;
        }
        let mut cur = nodes[i].y as usize;
        for j in 1..=4u32 {
            cur = lf[cur] as usize;
            if cur == primary {
                break;
            }
            let k = node_at[cur];
            if k != INF && !nodes[k as usize].skip {
                assert_eq!(nodes[k as usize].next, INF);
                nodes[k as usize].next = i as u32;
                nodes[i].gap = j;
                nodes[i].root = false;
                break;
            }
        }
    }

    // Accept vertices along each chain (distance >= 5).
    let mut accepted_at = vec![INF; n];
    let mut expected_expanded = n;
    for i in 0..nodes.len() {
        if nodes[i].root && (!nodes[i].skip || i as u32 == alarm) {
            let mut dist = 5u32;
            let mut k = i as u32;
            while k != INF {
                dist += nodes[k as usize].gap;
                if dist >= 5 {
                    assert_ne!(k, alarm, "invalid trailing missing count");
                    nodes[k as usize].accept = true;
                    let cnt = nodes[k as usize].count as usize;
                    expected_expanded = expected_expanded - 1 + cnt;
                    accepted_at[nodes[k as usize].y as usize] = k;
                    stats.accepted_counts += 1;
                    dist = 0;
                }
                k = nodes[k as usize].next;
            }
        }
    }

    // 2. Priority-N disclosed non-primary incidence edges (matching `weighted.cpp` lines 25-33).
    let mut next_edge = vec![INF; n];
    let mut pred = vec![false; n];
    let mut c_cur = c;
    let mut x_pos = 0usize;
    let mut factor = 1usize;
    let mut chosen = 0usize;
    for (j, &s) in b.syms[..b.syms.len() - 1].iter().enumerate() {
        let width = if s < 2 { (s as usize + 1) * factor } else { 1 };
        factor = if s < 2 { factor * 2 } else { 1 };
        let a = l[x_pos];
        let y_start = c_cur[a as usize] as usize;
        c_cur[a as usize] += width as u32;
        if active[j / 50] {
            for k in 0..width {
                let target = x_pos + k;
                if target != primary {
                    let src = y_start + k;
                    assert_eq!(next_edge[src], INF);
                    next_edge[src] = target as u32;
                    pred[target] = true;
                    chosen += 1;
                }
            }
        }
        x_pos += width;
    }
    assert_eq!(x_pos, n);

    // 3. Emit pieces in descending root order (`for i in (0..n).rev() if !pred[i]`).
    let roots = n - chosen;
    let mut phys_buf = Vec::with_capacity(expected_expanded + 32);
    let mut offsets = Vec::with_capacity(roots + 1);
    offsets.push(0u32);
    let mut piece_last = Vec::with_capacity(roots);
    let mut root_to_piece = vec![INF; n];

    for i in (0..n).rev() {
        if pred[i] {
            continue;
        }
        let piece_id = piece_last.len() as u32;
        root_to_piece[i] = piece_id;
        let mut x = i;
        let mut raw_len = 0usize;
        let mut exp_len = 0usize;
        let mut events = 0usize;
        loop {
            let k = accepted_at[x];
            if k != INF {
                let v = &nodes[k as usize];
                if events == 0 && raw_len == 0 {
                    stats.counts_at_front += 1;
                }
                events += 1;
                raw_len += 1;
                exp_len += v.count as usize;
                phys_buf.resize(phys_buf.len() + v.count as usize, v.label);
            } else {
                raw_len += 1;
                exp_len += 1;
                phys_buf.push(f_byte[x]);
            }
            let nxt = next_edge[x];
            if nxt == INF {
                break;
            }
            x = nxt as usize;
        }
        if events > 0 {
            stats.pieces_with_counts += 1;
            if exp_len == raw_len {
                stats.zero_delta_edited_pieces += 1;
            }
        }
        if exp_len < 128 {
            stats.short_under_128 += 1;
            stats.short_bytes += exp_len;
        }
        if exp_len <= 16 {
            stats.tiny_le_16 += 1;
            stats.tiny_bytes += exp_len;
        }
        stats.shipped_table_lookups += if exp_len < 64 {
            exp_len
        } else {
            64 + (exp_len % 64)
        };
        piece_last.push(x as u32);
        offsets.push(phys_buf.len() as u32);
    }
    assert_eq!(piece_last.len(), roots);
    assert_eq!(phys_buf.len(), expected_expanded);

    // 4. Relocate pieces in logical cycle order via unpaid `psi(last)`.
    let mut order = Vec::with_capacity(roots);
    let mut cur = primary;
    for _ in 0..roots {
        assert!(!pred[cur]);
        let pid = root_to_piece[cur];
        assert_ne!(pid, INF);
        order.push(pid);
        cur = psi[piece_last[pid as usize] as usize] as usize;
    }
    assert_eq!(cur, primary);

    stats.blocks += 1;
    stats.total_pieces += roots;
    stats.total_expanded += expected_expanded;

    // Append 32-byte red zone for safe unaligned 16-byte SIMD loads.
    phys_buf.resize(expected_expanded + 32, 0);

    WeightedBlock {
        crc: b.crc,
        total_len: expected_expanded,
        phys_buf,
        offsets,
        order,
    }
}
