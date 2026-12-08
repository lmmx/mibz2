#![forbid(unsafe_code)]
//! Exact `#![forbid(unsafe_code)]` Open-edge oracle (`LIMIT = 16`) matching `mibz2::open::Kernel`.
//!
//! For any column `(L, n, orig_ptr)`, computes:
//! - exact retained set `V = { x : max_L_run_width(x) <= 16 } U { orig_ptr }`,
//! - exact forward BWT walk `out[0..n)` verified against `mibz2::bwt::OpenCells`,
//! - exact sequence of Open edges `(start_row, out_offset, len)` along the marked walk.

pub const OPEN_LIMIT: u32 = 16;

#[derive(Clone, Copy, Debug)]
pub struct OpenEdge {
    /// Original BWT row index in `[0, n)` where this retained Open edge begins.
    pub start_row: u32,
    /// Starting byte offset in the decoded BWT output `out[0..n)`.
    pub out_offset: u32,
    /// Number of bytes emitted by this Open edge (last edge truncated to exact `n`).
    pub len: u32,
}

#[derive(Clone, Debug)]
pub struct OpenWalkTrace {
    pub n: usize,
    pub retained_rows: usize,
    pub total_runs: usize,
    pub out: Vec<u8>,
    pub edges: Vec<OpenEdge>,
}

/// Trace the exact `OpenCells` (`LIMIT = 16`) first-return walk on column `l` from `orig_ptr`.
pub fn trace_open_walk(l: &[u8], orig_ptr: u32) -> OpenWalkTrace {
    let n = l.len();
    assert!(n > 0 && (orig_ptr as usize) < n);

    // 1. Classify retained rows by maximal L-runs (width <= OPEN_LIMIT) plus orig_ptr.
    let mut retained = vec![false; n];
    let mut retained_rows = 0usize;
    let mut total_runs = 0usize;
    let mut i = 0usize;
    while i < n {
        let c = l[i];
        let start = i;
        i += 1;
        while i < n && l[i] == c {
            i += 1;
        }
        total_runs += 1;
        let width = (i - start) as u32;
        if width <= OPEN_LIMIT {
            for r in &mut retained[start..i] {
                *r = true;
            }
            retained_rows += i - start;
        }
    }
    if !retained[orig_ptr as usize] {
        retained[orig_ptr as usize] = true;
        retained_rows += 1;
    }

    // 2. Build FL (inverse of LF) in O(n): lf[row] = c_off[L[row]] + occ => fl[lf[row]] = row.
    let mut counts = [0u32; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut next_pos = [0u32; 256];
    let mut acc = 0u32;
    for b in 0..256usize {
        next_pos[b] = acc;
        acc += counts[b];
    }
    let mut fl = vec![0u32; n];
    for (row, &b) in l.iter().enumerate() {
        let dst = next_pos[usize::from(b)] as usize;
        next_pos[usize::from(b)] = (dst + 1) as u32;
        fl[dst] = row as u32;
    }

    // 3. Walk forward matching `mibz2::bwt::walk`:
    //    `cur = fl[orig_ptr]`; at step `t`, `cur = fl[cur]`, emit `l[cur]`.
    // Wait: let's track the exact row index BEFORE each emitted byte!
    // In `bwt::walk`:
    //   p = t[orig_ptr]  => row_0 = fl[orig_ptr], first emitted byte is l[fl[fl[orig_ptr]]] = F[fl[orig_ptr]]?
    // Wait: check exact definition of `t[row]` in `src/bwt.rs`!
    // In `bwt::build`, `t[lf[row]] = (row << 8) | L[lf[row]]` so `t[x] = (fl[x] << 8) | L[x]`.
    // Then:
    //   p0 = t[orig_ptr]          => next_row = fl[orig_ptr]
    //   t=0: p1 = t[fl[orig_ptr]] => emits L[fl[orig_ptr]] = F[orig_ptr], next_row = fl[fl[orig_ptr]]
    //   t=1: p2 = t[fl^2[orig_ptr]] => emits L[fl^2[orig_ptr]] = F[fl[orig_ptr]]!
    // So step `t` is at row `r_t = fl^t[orig_ptr]`, emits `L[fl[r_t]] = F[r_t]`, and moves to `r_{t+1} = fl[r_t]`!
    // And an Open edge starts whenever `retained[r_t]` is true!
    let mut out = Vec::with_capacity(n);
    let mut edges: Vec<OpenEdge> = Vec::with_capacity(retained_rows.min(n));
    let mut r = orig_ptr;
    let mut cur_edge_start_row = r;
    let mut cur_edge_offset = 0u32;
    let mut cur_edge_len = 0u32;

    for t in 0..n {
        if t > 0 && retained[r as usize] {
            edges.push(OpenEdge {
                start_row: cur_edge_start_row,
                out_offset: cur_edge_offset,
                len: cur_edge_len,
            });
            cur_edge_start_row = r;
            cur_edge_offset = t as u32;
            cur_edge_len = 0;
        }
        let next_r = fl[r as usize];
        out.push(l[next_r as usize]);
        cur_edge_len += 1;
        r = next_r;
    }
    if cur_edge_len > 0 {
        edges.push(OpenEdge {
            start_row: cur_edge_start_row,
            out_offset: cur_edge_offset,
            len: cur_edge_len,
        });
    }

    OpenWalkTrace {
        n,
        retained_rows,
        total_runs,
        out,
        edges,
    }
}

/// Partition an `OpenWalkTrace` into consecutive non-overlapping Open-edge-aligned windows
/// of target byte length `target_bytes`. Every window consists of whole Open edges (zero
/// mid-word splits). The trailing tail window is dropped only if `< target_bytes`.
pub struct EdgeWindow {
    pub out_start: usize,
    pub out_end: usize,
    pub edge_count: usize,
}

pub fn partition_edge_windows(trace: &OpenWalkTrace, target_bytes: usize) -> Vec<EdgeWindow> {
    let mut windows = Vec::new();
    let mut e_idx = 0usize;
    let total_edges = trace.edges.len();
    while e_idx < total_edges {
        let out_start = trace.edges[e_idx].out_offset as usize;
        let mut acc_bytes = 0usize;
        let start_e = e_idx;
        while e_idx < total_edges && acc_bytes < target_bytes {
            acc_bytes += trace.edges[e_idx].len as usize;
            e_idx += 1;
        }
        if acc_bytes >= target_bytes {
            windows.push(EdgeWindow {
                out_start,
                out_end: out_start + acc_bytes,
                edge_count: e_idx - start_e,
            });
        }
    }
    windows
}
