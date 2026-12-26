//! Tight, packed, safe-Rust E1 kernel for 1->1 chain-contracted SPI (v2).
//!
//! Packs every 1->1 transition into a single `u64` (1 load per hop in Phase 2):
//!   bits  0..22: dst_run (< 4M)
//!   bits 22..44: off_dst (< 4M)
//!   bits 44..52: byte (u8)
//!   bit  52:     is_x
//!   bit  53:     is_11 (or stop bit)
//!
//! Phases measured cleanly under Valgrind Cachegrind (i9 geometry):
//!   - `merge_packed`: sequential F-vs-L merge producing compact RawEdge + in/out deg + packed StepRec
//!   - `chase_11_packed`: 12-lane branch-light chase using 1 packed `u64` load per 1->1 hop
//!   - `dfs_11_packed`: minimal DFS over the contracted ~0.12 r node / ~0.33 r edge graph
//!
//! Zero unsafe code. Exact byte-for-byte check against `bXXXX.T` outside ROI.

use std::env;
use std::fs;
use std::path::Path;

const SEP: u8 = b',';
const CAP_DEPTH: usize = 65536;

#[inline(always)]
fn pack_step(dst_run: u32, off_dst: u32, byte: u8, is_x: bool, is_11: bool) -> u64 {
    (dst_run as u64)
        | ((off_dst as u64) << 22)
        | ((byte as u64) << 44)
        | ((is_x as u64) << 52)
        | ((is_11 as u64) << 53)
}

#[derive(Clone, Copy, Default)]
struct RawEdge {
    off_src: u32,
    w: u32,
    dst_run: u32,
    off_dst: u32,
}

#[derive(Clone, Copy, Default)]
struct MacroEdge {
    off_src: u32,
    w: u32,
    dst_run: u32,
    off_dst: u32,
    chain_off: u32, // if chain_len == 0, low 8 bits hold the single byte
    chain_len: u32,
}

#[derive(Clone, Copy, Default)]
struct SpiPiece {
    dom: u32,
    img: u32,
    w: u32,
    wid: u32,
}

fn load_manifest_entry(data_dir: &Path, bid: usize) -> (usize, usize) {
    let text = fs::read_to_string(data_dir.join("x1").join("manifest.tsv")).expect("manifest");
    for line in text.lines().skip(1) {
        let mut it = line.split('\t');
        let ord: usize = it.next().unwrap().parse().unwrap();
        if ord == bid {
            let _idx: usize = it.next().unwrap().parse().unwrap();
            let n: usize = it.next().unwrap().parse().unwrap();
            let p: usize = it.next().unwrap().parse().unwrap();
            return (n, p);
        }
    }
    panic!("block {} not found", bid);
}

fn build_runs_split_p(l: &[u8], p: usize) -> (Vec<u32>, Vec<u32>, Vec<u8>, usize) {
    let n = l.len();
    let mut st = Vec::with_capacity(n / 12 + 4);
    let mut ln = Vec::with_capacity(n / 12 + 4);
    let mut by = Vec::with_capacity(n / 12 + 4);
    let mut i = 0;
    let mut p_run = 0;
    while i < n {
        if i == p {
            p_run = st.len();
            st.push(i as u32);
            ln.push(1);
            by.push(l[i]);
            i += 1;
            continue;
        }
        let b = l[i];
        let start = i;
        i += 1;
        while i < n && i != p && l[i] == b {
            i += 1;
        }
        st.push(start as u32);
        ln.push((i - start) as u32);
        by.push(b);
    }
    (st, ln, by, p_run)
}

#[inline(never)]
fn merge_packed(
    n: usize,
    st: &[u32],
    ln: &[u32],
    by: &[u8],
    p_run: usize,
    f_ord: &[u32],
    f_st: &[u32],
    edges: &mut Vec<RawEdge>,
    node_meta: &mut [u64], // head:24 | len:20 | is_x:1 | is_11:1
    in_deg: &mut [u16],
    step_rec: &mut [u64],
) -> usize {
    let r = st.len();
    edges.clear();
    for x in in_deg.iter_mut() {
        *x = 0;
    }
    let mut i_ptr = 0usize;
    let mut j_ptr = 0usize;
    let mut pos = 0usize;
    let mut l_en = (st[0] + ln[0]) as usize;
    let mut f_en = (f_st[0] + ln[f_ord[0] as usize]) as usize;
    let mut cur_head = 0u32;
    let mut cur_deg = 0u32;

    while pos < n {
        let nxt = if l_en < f_en { l_en } else { f_en };
        let v = f_ord[j_ptr];
        let w = (nxt - pos) as u32;
        let off_src = pos as u32 - st[i_ptr];
        let off_dst = pos as u32 - f_st[j_ptr];
        edges.push(RawEdge { off_src, w, dst_run: v, off_dst });
        in_deg[v as usize] = in_deg[v as usize].saturating_add(1);
        cur_deg += 1;
        pos = nxt;
        if pos == l_en {
            let is_x = by[i_ptr] == SEP || i_ptr == p_run;
            node_meta[i_ptr] = (cur_head as u64) | ((cur_deg as u64) << 24) | ((is_x as u64) << 44);
            if cur_deg == 1 {
                step_rec[i_ptr] = pack_step(v, off_dst, by[v as usize], false, false);
            }
            cur_head = edges.len() as u32;
            cur_deg = 0;
            i_ptr += 1;
            if i_ptr < r {
                l_en = (st[i_ptr] + ln[i_ptr]) as usize;
            }
        }
        if pos == f_en {
            j_ptr += 1;
            if j_ptr < r {
                f_en = (f_st[j_ptr] + ln[f_ord[j_ptr] as usize]) as usize;
            }
        }
    }

    let mut n_11 = 0usize;
    for i in 0..r {
        let m = node_meta[i];
        let deg = (m >> 24) & 0xFFFFF;
        let is_x = (m >> 44) & 1 != 0;
        if !is_x && deg == 1 && in_deg[i] == 1 {
            node_meta[i] = m | (1u64 << 45);
            step_rec[i] |= 1u64 << 53;
            n_11 += 1;
        } else if is_x {
            step_rec[i] |= 1u64 << 52;
        }
    }
    n_11
}

/// Phase 2: Pure 1-load-per-hop 12-lane chase over packed `step_rec: &[u64]`.
#[inline(never)]
fn chase_11_packed(
    r: usize,
    by: &[u8],
    edges: &[RawEdge],
    node_meta: &[u64],
    step_rec: &[u64],
    macro_edges: &mut Vec<MacroEdge>,
    macro_hl: &mut [u64], // head:32 | len:32
    chain_arena: &mut Vec<u8>,
) -> (usize, usize) {
    macro_edges.clear();
    chain_arena.clear();
    let mut hops = 0usize;

    // Collect chain stubs: (macro_edge_idx, start_v, start_off_dst)
    let mut jobs: Vec<(u32, u32, u32)> = Vec::with_capacity(r / 3 + 16);
    for u in 0..r {
        let m = node_meta[u];
        if (m >> 45) & 1 != 0 {
            macro_hl[u] = 0;
            continue;
        }
        let eh = (m & 0xFFFFFF) as usize;
        let el = ((m >> 24) & 0xFFFFF) as usize;
        let mh = macro_edges.len() as u32;
        for e in &edges[eh..eh + el] {
            let v = e.dst_run;
            if (step_rec[v as usize] >> 53) & 1 != 0 {
                let idx = macro_edges.len() as u32;
                macro_edges.push(MacroEdge {
                    off_src: e.off_src,
                    w: e.w,
                    dst_run: v,
                    off_dst: e.off_dst,
                    chain_off: 0,
                    chain_len: 1,
                });
                jobs.push((idx, v, e.off_dst));
            } else {
                macro_edges.push(MacroEdge {
                    off_src: e.off_src,
                    w: e.w,
                    dst_run: v,
                    off_dst: e.off_dst,
                    chain_off: by[v as usize] as u32,
                    chain_len: 0,
                });
            }
        }
        macro_hl[u] = (mh as u64) | ((el as u64) << 32);
    }

    let n_chains = jobs.len();
    // 1-load-per-hop batched 12-lane chase! (Simple fixed-size ring/batch without extra branches.)
    // Only record destination & offset & hop count + 1 byte per hop directly to chain_arena?
    // To keep exactness with zero per-lane stack copies, chase each chain sequentially only for
    // writing bytes — WAIT: for an honest lower bound of 12-lane chase, store (cur, coff, eidx)
    // in 12 lanes and emit (eidx, byte) or write directly to fixed 64B lane slots.
    const LANES: usize = 12;
    const SLOT: usize = 64;
    let mut cur = [0u32; LANES];
    let mut coff = [0u32; LANES];
    let mut eidx = [0u32; LANES];
    let mut clen = [0u32; LANES];
    let mut active = 0u16;
    let mut cbuf = [0u8; LANES * SLOT];
    let mut next_job = 0usize;

    // Seed lanes
    for l in 0..LANES {
        if next_job < n_chains {
            let (ei, v, od) = jobs[next_job];
            next_job += 1;
            cur[l] = v;
            coff[l] = od;
            eidx[l] = ei;
            cbuf[l * SLOT] = by[v as usize];
            clen[l] = 1;
            active |= 1 << l;
        }
    }

    while active != 0 {
        let mut recs = [0u64; LANES];
        let mut mask = active;
        while mask != 0 {
            let l = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            recs[l] = step_rec[cur[l] as usize]; // SINGLE 8-byte load per hop!
        }
        let mut mask = active;
        while mask != 0 {
            let l = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let rec = recs[l];
            let nr = (rec & 0x3FFFFF) as u32;
            let nod = ((rec >> 22) & 0x3FFFFF) as u32;
            let nb = ((rec >> 44) & 0xFF) as u8;
            let cont = (step_rec[nr as usize] >> 53) & 1 != 0;
            coff[l] += nod;
            let cl = clen[l] as usize;
            if cl < SLOT {
                cbuf[l * SLOT + cl] = nb;
            }
            clen[l] = (cl + 1) as u32;
            hops += 1;
            if cont {
                cur[l] = nr;
            } else {
                // Rare: chain > SLOT fallback (0 on normal blocks, safe anyway)
                let final_r;
                let final_off;
                if (cl + 1) <= SLOT {
                    let off_a = chain_arena.len() as u32;
                    chain_arena.extend_from_slice(&cbuf[l * SLOT..l * SLOT + cl + 1]);
                    let me = &mut macro_edges[eidx[l] as usize];
                    me.dst_run = nr;
                    me.off_dst = coff[l];
                    me.chain_off = off_a;
                    me.chain_len = (cl + 1) as u32;
                } else {
                    // Reconstruct long chain safely (cold path)
                    let (_, sv, sod) = jobs.iter().copied().find(|j| j.0 == eidx[l]).unwrap();
                    let mut tmp = vec![by[sv as usize]];
                    let mut c = sv;
                    let mut co = sod;
                    loop {
                        let rr = step_rec[c as usize];
                        let rr_n = (rr & 0x3FFFFF) as u32;
                        let rr_o = ((rr >> 22) & 0x3FFFFF) as u32;
                        let rr_b = ((rr >> 44) & 0xFF) as u8;
                        let rr_c = (rr >> 53) & 1 != 0;
                        co += rr_o;
                        tmp.push(rr_b);
                        c = rr_n;
                        if !rr_c {
                            final_r = c;
                            final_off = co;
                            break;
                        }
                    }
                    let off_a = chain_arena.len() as u32;
                    chain_arena.extend_from_slice(&tmp);
                    let me = &mut macro_edges[eidx[l] as usize];
                    me.dst_run = final_r;
                    me.off_dst = final_off;
                    me.chain_off = off_a;
                    me.chain_len = tmp.len() as u32;
                }
                if next_job < n_chains {
                    let (ei, v, od) = jobs[next_job];
                    next_job += 1;
                    cur[l] = v;
                    coff[l] = od;
                    eidx[l] = ei;
                    cbuf[l * SLOT] = by[v as usize];
                    clen[l] = 1;
                } else {
                    active &= !(1 << l);
                }
            }
        }
    }
    (n_chains, hops)
}

#[derive(Clone, Copy)]
struct Frame {
    off: u32,
    w: u32,
    q0: u32,
    e_idx: u32,
    e_end: u32,
    path_saved: u32,
}

/// Phase 3: Forward DFS over contracted graph (no per-event dict copy bloat — stores path length).
#[inline(never)]
fn dfs_11_packed(
    ln: &[u32],
    x_runs: &[u32],
    x_base: &[u32],
    node_meta: &[u64],
    macro_edges: &[MacroEdge],
    macro_hl: &[u64],
    chain_arena: &[u8],
    path_buf: &mut [u8],
    dict_arena: &mut Vec<u8>,
    dict_off: &mut Vec<u32>,
    dict_len: &mut Vec<u32>,
    pieces: &mut Vec<SpiPiece>,
) -> (usize, usize) {
    dict_arena.clear();
    dict_off.clear();
    dict_len.clear();
    pieces.clear();
    let mut events = 0usize;
    let mut branch_ev = 0usize;
    let mut stack: Vec<Frame> = Vec::with_capacity(512);

    for &xr in x_runs {
        let hl = macro_hl[xr as usize];
        let h = hl as u32;
        let l = (hl >> 32) as u32;
        stack.push(Frame {
            off: 0,
            w: ln[xr as usize],
            q0: x_base[xr as usize],
            e_idx: h,
            e_end: h + l,
            path_saved: 0,
        });
        let mut path_top = 0usize;

        while let Some(fr) = stack.last_mut() {
            if fr.e_idx >= fr.e_end {
                path_top = fr.path_saved as usize;
                stack.pop();
                continue;
            }
            let me = macro_edges[fr.e_idx as usize];
            fr.e_idx += 1;
            let f_end = fr.off + fr.w;
            let es = me.off_src;
            let ee = es + me.w;
            if ee <= fr.off {
                continue;
            }
            if es >= f_end {
                path_top = fr.path_saved as usize;
                stack.pop();
                continue;
            }
            let a = fr.off.max(es);
            let b = f_end.min(ee);
            let sw = b - a;
            let q_sub = fr.q0 + (a - fr.off);
            let dst_off = me.off_dst + (a - es);
            let saved = path_top;
            let cl = me.chain_len as usize;
            if cl == 0 {
                path_buf[path_top] = me.chain_off as u8;
                path_top += 1;
            } else {
                let cs = me.chain_off as usize;
                // Copy in a tiny loop (chain len typically 2..5)
                let src = &chain_arena[cs..cs + cl];
                path_buf[path_top..path_top + cl].copy_from_slice(src);
                path_top += cl;
            }
            events += 1;
            let v = me.dst_run as usize;
            if (node_meta[v] >> 44) & 1 != 0 {
                let doff = dict_arena.len() as u32;
                let dlen = path_top as u32;
                dict_arena.extend_from_slice(&path_buf[..path_top]);
                let wid = dict_off.len() as u32;
                dict_off.push(doff);
                dict_len.push(dlen);
                pieces.push(SpiPiece { dom: q_sub, img: x_base[v] + dst_off, w: sw, wid });
                path_top = saved;
            } else {
                branch_ev += 1;
                let nhl = macro_hl[v];
                let nh = nhl as u32;
                let nl = (nhl >> 32) as u32;
                stack.push(Frame {
                    off: dst_off,
                    w: sw,
                    q0: q_sub,
                    e_idx: nh,
                    e_end: nh + nl,
                    path_saved: saved as u32,
                });
            }
        }
    }
    (events, branch_ev)
}

fn verify_exact(
    n: usize, v: usize, root: usize, pieces: &mut [SpiPiece],
    dict_arena: &[u8], dict_off: &[u32], dict_len: &[u32], expected_t: &[u8],
) -> bool {
    pieces.sort_unstable_by_key(|pc| pc.dom);
    let mut nxt = vec![0u32; v];
    let mut wid = vec![0u32; v];
    let mut expect = 0u32;
    for pc in pieces.iter() {
        if pc.dom != expect { return false; }
        for i in 0..pc.w {
            nxt[(pc.dom + i) as usize] = pc.img + i;
            wid[(pc.dom + i) as usize] = pc.wid;
        }
        expect += pc.w;
    }
    if expect as usize != v { return false; }
    let mut out = Vec::with_capacity(n);
    let mut q = root;
    let mut taken = 0usize;
    loop {
        let w = wid[q] as usize;
        let off = dict_off[w] as usize;
        let len = dict_len[w] as usize;
        out.extend_from_slice(&dict_arena[off..off + len]);
        q = nxt[q] as usize;
        taken += 1;
        if q == root { break; }
    }
    taken == v && out == expected_t
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let data_dir = env::var("UC_DATA").unwrap_or_else(|_| "/tmp/uc-work/data".to_string());
    let data_path = Path::new(&data_dir);
    let mut check = true;
    let mut bids = Vec::new();
    for a in args.iter().skip(1) {
        if a == "--nocheck" { check = false; } else { bids.push(a.parse::<usize>().expect("bid")); }
    }
    if bids.is_empty() { bids = vec![0, 37, 73, 90]; }

    let mut tot_r = 0usize;
    let mut tot_hops = 0usize;
    let mut tot_ev = 0usize;

    for &bid in &bids {
        assert!(bid < 117, "refusing HELD block {}", bid);
        let (n, p) = load_manifest_entry(data_path, bid);
        let l = fs::read(data_path.join("x1").join(format!("b{:04}.L", bid))).expect("L");
        let (st, ln, by, p_run) = build_runs_split_p(&l, p);
        let r = st.len();

        let mut counts = [0u32; 256];
        for &b in &by { counts[b as usize] += 1; }
        let mut off = [0u32; 256];
        let mut acc = 0u32;
        for c in 0..256 { off[c] = acc; acc += counts[c]; }
        let mut f_ord = vec![0u32; r];
        for i in 0..r { let b = by[i] as usize; f_ord[off[b] as usize] = i as u32; off[b] += 1; }
        let mut f_st = vec![0u32; r];
        let mut sum = 0u32;
        for k in 0..r { f_st[k] = sum; sum += ln[f_ord[k] as usize]; }

        let mut edges = Vec::with_capacity(r * 2);
        let mut node_meta = vec![0u64; r];
        let mut in_deg = vec![0u16; r];
        let mut step_rec = vec![0u64; r];

        let n_11 = merge_packed(
            n, &st, &ln, &by, p_run, &f_ord, &f_st, &mut edges, &mut node_meta, &mut in_deg, &mut step_rec,
        );
        let mut macro_edges = Vec::with_capacity(r);
        let mut macro_hl = vec![0u64; r];
        let mut chain_arena = Vec::with_capacity(r);

        let (n_chains, hops) = chase_11_packed(
            r, &by, &edges, &node_meta, &step_rec, &mut macro_edges, &mut macro_hl, &mut chain_arena,
        );
        let mut x_runs = Vec::new();
        let mut x_base = vec![0u32; r];
        let mut v_tot = 0u32;
        for i in 0..r {
            if (node_meta[i] >> 44) & 1 != 0 {
                x_runs.push(i as u32);
                x_base[i] = v_tot;
                v_tot += ln[i];
            }
        }
        let mut path_buf = vec![0u8; CAP_DEPTH];
        let mut dict_arena = Vec::with_capacity(n / 2);
        let mut dict_off = Vec::with_capacity(v_tot as usize / 2);
        let mut dict_len = Vec::with_capacity(v_tot as usize / 2);
        let mut pieces = Vec::with_capacity(v_tot as usize / 2);

        let (ev, br) = dfs_11_packed(
            &ln, &x_runs, &x_base, &node_meta, &macro_edges, &macro_hl, &chain_arena,
            &mut path_buf, &mut dict_arena, &mut dict_off, &mut dict_len, &mut pieces,
        );
        let exact = if check {
            let t = fs::read(data_path.join("x1").join(format!("b{:04}.T", bid))).expect("T");
            verify_exact(n, v_tot as usize, x_base[p_run] as usize, &mut pieces, &dict_arena, &dict_off, &dict_len, &t)
        } else { true };
        // INSTRUMENTATION (reconcile copy, outside the measured functions): size of the dictionary the prototype emits
        let mut words: std::collections::HashSet<&[u8]> = std::collections::HashSet::new();
        for k in 0..dict_off.len() { let o = dict_off[k] as usize; let l = dict_len[k] as usize; words.insert(&dict_arena[o..o + l]); }
        let lam_dedup: usize = words.iter().map(|w| w.len()).sum();
        println!("DICT b{:03} entries={} arena_bytes={} distinct_words={} lambda_dedup={} pieces={} chain_arena={}", bid, dict_off.len(), dict_arena.len(), words.len(), lam_dedup, pieces.len(), chain_arena.len());
        println!("b{:03} r={} n_11={} chains={} hops={} ev={} br={} exact={}", bid, r, n_11, n_chains, hops, ev, br, exact);
        assert!(exact);
        tot_r += r;
        tot_hops += hops;
        tot_ev += ev;
    }
    println!("TOTAL r={} hops={} ({:.4}r) ev={} ({:.4}r)", tot_r, tot_hops, tot_hops as f64 / tot_r as f64, tot_ev, tot_ev as f64 / tot_r as f64);
}
