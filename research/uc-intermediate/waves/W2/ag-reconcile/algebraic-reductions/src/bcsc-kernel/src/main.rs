//! Isolated Byte-Class Schur Complement (BCSC) constructor for SPI (E0/E1 measurement).
//! Zero unsafe code. Safe on arbitrary bytes, non-JSON blocks, absent separators, and
//! malformed/multi-cycle inputs (exact raw_n == n and trace_cycle == V guards).

use std::env;
use std::fs;
use std::path::Path;

const NONE_BK: u16 = 0xFFFF;
const LUT_SHIFT: u32 = 8;

#[derive(Clone, Copy, Debug)]
struct Run {
    st: u32,
    len: u32,
    byte: u8,
}

#[derive(Clone, Copy, Debug)]
struct Piece {
    dom: u32,
    img: u32,
    w: u32,    // width in [1, n] (bits 0..20); bits 20..32 store dom_bk+1 (0 => in Y)
    wid: u32,  // rope id (<256 literal byte; >=256 index into rope)
}

#[inline(always)]
fn pack_w(w: u32, dom_bk: u16) -> u32 {
    let tag = if dom_bk == NONE_BK { 0 } else { (dom_bk as u32) + 1 };
    w | (tag << 20)
}

#[inline(always)]
fn unpack_w(pw: u32) -> u32 {
    pw & 0xFFFFF
}

#[inline(always)]
fn unpack_dbk(pw: u32) -> u16 {
    let tag = pw >> 20;
    if tag == 0 { NONE_BK } else { (tag - 1) as u16 }
}

#[derive(Clone, Copy)]
struct OutPc {
    dom: u32,
    img: u32,
    w: u32,
    wid: u32,
}

#[derive(Clone, Copy)]
struct QPc {
    pid: u32,
    dom: u32,
    img: u32,
    w: u32,
    wid: u32,
    dom_bk: u16,
}

struct FinalPc {
    dom: u32,
    img: u32,
    w: u32,
    wid: u32,
}

struct BcscResult {
    ok: bool,
    reason: &'static str,
    v: usize,
    final_pieces: usize,
    total_out: usize,
    total_other: usize,
    total_self: usize,
    total_splits: usize,
    rope_nodes: usize,
    flat_bytes: usize,
    distinct_words: usize,
    exact_t: bool,
}

#[inline(always)]
fn get_bk(x: u32, lut: &[u16], b_ends: &[u32], b_starts: &[u32]) -> u16 {
    let mut i = lut[(x >> LUT_SHIFT) as usize];
    let nb = b_ends.len();
    if i == NONE_BK {
        return NONE_BK;
    }
    while (i as usize) < nb && b_ends[i as usize] <= x {
        i += 1;
    }
    if (i as usize) < nb && b_starts[i as usize] <= x {
        i
    } else {
        NONE_BK
    }
}

#[inline(never)]
fn bcsc_construct(
    n: u32,
    p: u32,
    runs: &[Run],
    sep: u8,
    dir_psi: bool,
    dec_freq: bool,
    flatten_words: bool,
    check_t: Option<&[u8]>,
) -> BcscResult {
    if n == 0 || p >= n || n >= (1 << 20) || runs.is_empty() {
        return BcscResult {
            ok: false, reason: "bad_dims", v: 0, final_pieces: 0,
            total_out: 0, total_other: 0, total_self: 0, total_splits: 0,
            rope_nodes: 0, flat_bytes: 0, distinct_words: 0, exact_t: false,
        };
    }

    // 1. Histogram C[257], lfst per run, and lf_p
    let mut counts = [0u32; 256];
    let mut total_len = 0u32;
    let mut p_byte = 0u8;
    let mut p_eq_before = 0u32;
    let mut seen_p = false;
    for r in runs {
        if r.len == 0 {
            return BcscResult {
                ok: false, reason: "zero_run", v: 0, final_pieces: 0,
                total_out: 0, total_other: 0, total_self: 0, total_splits: 0,
                rope_nodes: 0, flat_bytes: 0, distinct_words: 0, exact_t: false,
            };
        }
        let b = r.byte as usize;
        if !seen_p && p >= r.st && p < r.st + r.len {
            p_byte = r.byte;
            p_eq_before = counts[b] + (p - r.st);
            seen_p = true;
        }
        counts[b] += r.len;
        total_len = total_len.saturating_add(r.len);
    }
    if total_len != n || !seen_p {
        return BcscResult {
            ok: false, reason: "bad_runs", v: 0, final_pieces: 0,
            total_out: 0, total_other: 0, total_self: 0, total_splits: 0,
            rope_nodes: 0, flat_bytes: 0, distinct_words: 0, exact_t: false,
        };
    }

    let mut c_off = [0u32; 257];
    for b in 0..256 {
        c_off[b + 1] = c_off[b] + counts[b];
    }
    let lf_p = c_off[p_byte as usize] + p_eq_before;

    // 2. Build eliminable buckets: every non-sep F-bucket split at lf_p
    let mut b_starts: Vec<u32> = Vec::with_capacity(257);
    let mut b_ends: Vec<u32> = Vec::with_capacity(257);
    for b in 0..256usize {
        let lo = c_off[b];
        let hi = c_off[b + 1];
        if lo == hi || b as u8 == sep {
            continue;
        }
        if lo <= lf_p && lf_p < hi {
            if lo < lf_p {
                b_starts.push(lo);
                b_ends.push(lf_p);
            }
            if lf_p + 1 < hi {
                b_starts.push(lf_p + 1);
                b_ends.push(hi);
            }
        } else {
            b_starts.push(lo);
            b_ends.push(hi);
        }
    }
    let nb = b_starts.len();

    // Coarse 256-row LUT for O(1) get_bk
    let lut_len = ((n as usize) >> LUT_SHIFT) + 2;
    let mut lut = vec![NONE_BK; lut_len];
    let mut bi = 0usize;
    for k in 0..lut_len {
        let row = (k as u32) << LUT_SHIFT;
        while bi < nb && b_ends[bi] <= row {
            bi += 1;
        }
        if bi < nb {
            lut[k] = bi as u16;
        }
    }

    // 3. Initial pieces split by dom_bk then img_bk
    let r_len = runs.len();
    let mut live: Vec<Piece> = Vec::with_capacity(r_len + r_len / 2 + 16);
    let mut out_q: Vec<Vec<u32>> = (0..nb).map(|_| Vec::new()).collect();
    let mut in_q: Vec<Vec<u32>> = (0..nb).map(|_| Vec::new()).collect();
    let mut final_pcs: Vec<FinalPc> = Vec::with_capacity(r_len / 4 + 16);

    let mut occ = [0u32; 256];
    occ.copy_from_slice(&c_off[..256]);

    // Helper closure via macro-like loop to avoid borrow issues
    for r in runs {
        let b = r.byte as usize;
        let lfst = occ[b];
        occ[b] += r.len;
        let (d0, im0) = if dir_psi { (lfst, r.st) } else { (r.st, lfst) };
        let w0 = r.len;
        let wid0 = r.byte as u32;

        // Split dom axis
        let mut cur_d = d0;
        let end_d = d0 + w0;
        let mut di = b_ends.partition_point(|&e| e <= cur_d) as u16;
        while cur_d < end_d {
            let (dom_bk, seg_end_d) = if di != NONE_BK && (di as usize) < nb && b_starts[di as usize] < end_d {
                if cur_d < b_starts[di as usize] {
                    (NONE_BK, b_starts[di as usize])
                } else {
                    let e = end_d.min(b_ends[di as usize]);
                    let bk = di;
                    if e == b_ends[di as usize] { di += 1; }
                    (bk, e)
                }
            } else {
                (NONE_BK, end_d)
            };
            let seg_w1 = seg_end_d - cur_d;
            let seg_im1 = im0 + (cur_d - d0);

            // Split img axis
            let mut cur_i = seg_im1;
            let end_i = seg_im1 + seg_w1;
            let mut ii = b_ends.partition_point(|&e| e <= cur_i) as u16;
            while cur_i < end_i {
                let (img_bk, seg_end_i) = if ii != NONE_BK && (ii as usize) < nb && b_starts[ii as usize] < end_i {
                    if cur_i < b_starts[ii as usize] {
                        (NONE_BK, b_starts[ii as usize])
                    } else {
                        let e = end_i.min(b_ends[ii as usize]);
                        let bk = ii;
                        if e == b_ends[ii as usize] { ii += 1; }
                        (bk, e)
                    }
                } else {
                    (NONE_BK, end_i)
                };
                let sw = seg_end_i - cur_i;
                let sd = cur_d + (cur_i - seg_im1);
                if dom_bk == NONE_BK && img_bk == NONE_BK {
                    final_pcs.push(FinalPc { dom: sd, img: cur_i, w: sw, wid: wid0 });
                } else {
                    let pid = live.len() as u32;
                    live.push(Piece { dom: sd, img: cur_i, w: pack_w(sw, dom_bk), wid: wid0 });
                    if dom_bk != NONE_BK {
                        out_q[dom_bk as usize].push(pid);
                    }
                    if img_bk != NONE_BK && img_bk != dom_bk {
                        in_q[img_bk as usize].push(pid);
                    }
                }
                cur_i = seg_end_i;
            }
            cur_d = seg_end_d;
        }
    }

    // 4. Elimination order
    let mut order: Vec<usize> = (0..nb).collect();
    if dec_freq {
        order.sort_unstable_by_key(|&k| std::cmp::Reverse(b_ends[k] - b_starts[k]));
    } else {
        order.sort_unstable_by_key(|&k| b_ends[k] - b_starts[k]);
    }

    // 5. Scratch buffers reused across all buckets
    let mut out_pcs: Vec<OutPc> = Vec::with_capacity(8192);
    let mut queue: Vec<QPc> = Vec::with_capacity(8192);
    let mut next_q: Vec<QPc> = Vec::with_capacity(4096);
    let mut rope: Vec<(u32, u32)> = Vec::with_capacity(r_len + r_len / 2);

    let mut total_out = 0usize;
    let mut total_other = 0usize;
    let mut total_self = 0usize;
    let mut total_splits = 0usize; 

    for bk in order {
        let lo = b_starts[bk];
        let hi = b_ends[bk];

        let q_pids = std::mem::take(&mut in_q[bk]);
        if q_pids.is_empty() {
            out_q[bk].clear();
            continue;
        }

        // Gather outgoing pieces of bk (sorted by dom) and mark them consumed (w = 0)
        // so any stale reference in another bucket's in_q is skipped in O(1).
        let o_pids = std::mem::take(&mut out_q[bk]);
        out_pcs.clear();
        for pid in o_pids {
            let pc = live[pid as usize];
            live[pid as usize].w = 0;
            out_pcs.push(OutPc { dom: pc.dom, img: pc.img, w: unpack_w(pc.w), wid: pc.wid });
        }
        out_pcs.sort_unstable_by_key(|x| x.dom);

        // Gather live incoming pieces of bk (skipping consumed outgoing pieces)
        queue.clear();
        for pid in q_pids {
            let pc = live[pid as usize];
            if pc.w == 0 {
                continue;
            }
            queue.push(QPc {
                pid,
                dom: pc.dom,
                img: pc.img,
                w: unpack_w(pc.w),
                wid: pc.wid,
                dom_bk: unpack_dbk(pc.w),
            });
        }
        if queue.is_empty() {
            continue;
        }

        let nout = out_pcs.len();
        
        let mut iters = 0u32;
        let width = hi - lo;
        while !queue.is_empty() {
            iters += 1;
            if iters > width + 1 {
                return BcscResult {
                    ok: false, reason: "self_loop_cycle", v: 0, final_pieces: 0,
                    total_out, total_other, total_self, total_splits,
                    rope_nodes: rope.len(), flat_bytes: 0, distinct_words: 0, exact_t: false,
                };
            }
            queue.sort_unstable_by_key(|x| x.img);
            next_q.clear();
            let mut j = 0usize;

            for idx in 0..queue.len() {
                let inc = queue[idx];
                let mut cur = inc.img;
                let hi_in = inc.img + inc.w;
                let mut d_cur = inc.dom;
                while j < nout && out_pcs[j].dom + out_pcs[j].w <= cur {
                    j += 1;
                }
                let mut k = j;
                let mut first = true;
                while cur < hi_in {
                    let ob = out_pcs[k];
                    let ob_end = ob.dom + ob.w;
                    let seg_hi = hi_in.min(ob_end);
                    let seg_w = seg_hi - cur;
                    let new_im = ob.img + (cur - ob.dom);

                    #[cfg(not(feature = "no-rope"))]
                    let new_wid = {
                        let nid = 256 + rope.len() as u32;
                        rope.push((inc.wid, ob.wid));
                        nid
                    };
                    #[cfg(feature = "no-rope")]
                    let new_wid = ob.wid;

                    total_out += 1;
                    let is_self = new_im >= lo && new_im < hi;

                    if is_self {
                        let pid = if first {
                            first = false;
                            inc.pid
                        } else {
                            total_splits += 1;
                            let npid = live.len() as u32;
                            live.push(Piece { dom: d_cur, img: new_im, w: pack_w(seg_w, inc.dom_bk), wid: new_wid });
                            if inc.dom_bk != NONE_BK {
                                out_q[inc.dom_bk as usize].push(npid);
                            }
                            npid
                        };
                        next_q.push(QPc {
                            pid,
                            dom: d_cur,
                            img: new_im,
                            w: seg_w,
                            wid: new_wid,
                            dom_bk: inc.dom_bk,
                        });
                        total_self += 1;
                    } else {
                        let img_bk = get_bk(new_im, &lut, &b_ends, &b_starts);
                        if inc.dom_bk == NONE_BK && img_bk == NONE_BK {
                            final_pcs.push(FinalPc { dom: d_cur, img: new_im, w: seg_w, wid: new_wid });
                            if !first {
                                total_splits += 1;
                            } else {
                                first = false;
                            }
                        } else {
                            let pid = if first {
                                first = false;
                                live[inc.pid as usize] = Piece {
                                    dom: d_cur, img: new_im, w: pack_w(seg_w, inc.dom_bk), wid: new_wid,
                                };
                                inc.pid
                            } else {
                                total_splits += 1;
                                let npid = live.len() as u32;
                                live.push(Piece {
                                    dom: d_cur, img: new_im, w: pack_w(seg_w, inc.dom_bk), wid: new_wid,
                                });
                                if inc.dom_bk != NONE_BK {
                                    out_q[inc.dom_bk as usize].push(npid);
                                }
                                npid
                            };
                            if img_bk != NONE_BK && img_bk != inc.dom_bk {
                                in_q[img_bk as usize].push(pid);
                            }
                            total_other += 1;
                        }
                    }
                    d_cur += seg_w;
                    cur = seg_hi;
                    if seg_hi == ob_end {
                        k += 1;
                    }
                }
            }
            std::mem::swap(&mut queue, &mut next_q);
        }
    }

    // 6. Verify single cycle & exactness
    let sep_lo = c_off[sep as usize];
    let sep_hi = c_off[sep as usize + 1];
    let has_extra_p = !(sep_lo <= lf_p && lf_p < sep_hi);
    let v = (sep_hi - sep_lo) as usize + usize::from(has_extra_p);

    let y_rank = |y: u32| -> usize {
        if y == lf_p && has_extra_p {
            return (sep_hi - sep_lo) as usize;
        }
        (y - sep_lo) as usize
    };

    let mut next_y = vec![u32::MAX; v];
    let mut fp_idx = vec![u32::MAX; v];
    for (pi, fp) in final_pcs.iter().enumerate() {
        for off in 0..fp.w {
            let r = y_rank(fp.dom + off);
            let t = y_rank(fp.img + off);
            next_y[r] = t as u32;
            fp_idx[r] = pi as u32;
        }
    }

    let mut flat_bytes = 0usize;
    let mut distinct_words = 0usize;
    let mut exact_t = false;
    let mut raw_sum = 0u64;

    if flatten_words || check_t.is_some() {
        let mut stack: Vec<u32> = Vec::with_capacity(256);
        let mut words_bytes: Vec<Vec<u8>> = Vec::with_capacity(final_pcs.len());
        let mut seen: std::collections::HashSet<u64> = std::collections::HashSet::new();
        for fp in &final_pcs {
            let mut buf = Vec::new();
            stack.clear();
            stack.push(fp.wid);
            while let Some(nid) = stack.pop() {
                if nid < 256 {
                    buf.push(nid as u8);
                } else {
                    let (l, r) = rope[(nid - 256) as usize];
                    stack.push(r);
                    stack.push(l);
                }
            }
            raw_sum += (buf.len() as u64) * (fp.w as u64);
            flat_bytes += buf.len();
            let mut h = 0xcbf29ce484222325u64;
            for &b in &buf {
                h ^= b as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
            h ^= buf.len() as u64;
            if seen.insert(h) {
                distinct_words += 1;
            }
            words_bytes.push(buf);
        }
        if raw_sum != n as u64 {
            return BcscResult {
                ok: false, reason: "raw_n_mismatch", v, final_pieces: final_pcs.len(),
                total_out, total_other, total_self, total_splits,
                rope_nodes: rope.len(), flat_bytes, distinct_words, exact_t: false,
            };
        }

        // Cycle check from lf_p
        let pr = y_rank(lf_p);
        let mut cur = pr;
        let mut vis = 0usize;
        for _ in 0..v {
            let nx = next_y[cur];
            if nx == u32::MAX {
                break;
            }
            cur = nx as usize;
            vis += 1;
            if cur == pr {
                break;
            }
        }
        if vis != v || cur != pr {
            return BcscResult {
                ok: false, reason: "multi_cycle", v, final_pieces: final_pcs.len(),
                total_out, total_other, total_self, total_splits,
                rope_nodes: rope.len(), flat_bytes, distinct_words, exact_t: false,
            };
        }

        if let Some(t_exp) = check_t {
            let mut rec = Vec::with_capacity(n as usize);
            let mut cur = pr;
            for _ in 0..v {
                let w = &words_bytes[fp_idx[cur] as usize];
                rec.extend_from_slice(w);
                cur = next_y[cur] as usize;
            }
            if dir_psi {
                exact_t = rec.len() == t_exp.len()
                    && rec[0] == t_exp[t_exp.len() - 1]
                    && rec[1..] == t_exp[..t_exp.len() - 1];
            } else {
                rec.reverse();
                // Check rotation shift
                let mut ok = false;
                for sh in [0usize, 1, 2, t_exp.len().saturating_sub(1), t_exp.len().saturating_sub(2)] {
                    if rec[..t_exp.len() - sh] == t_exp[sh..] && rec[t_exp.len() - sh..] == t_exp[..sh] {
                        ok = true;
                        break;
                    }
                }
                exact_t = ok;
            }
        }
    }

    BcscResult {
        ok: true,
        reason: "ok",
        v,
        final_pieces: final_pcs.len(),
        total_out,
        total_other,
        total_self,
        total_splits,
        rope_nodes: rope.len(),
        flat_bytes,
        distinct_words,
        exact_t,
    }
}

fn load_runs(path: &Path) -> (Vec<Run>, u32) {
    let l = fs::read(path).expect("read .L");
    let n = l.len() as u32;
    let mut runs = Vec::new();
    if l.is_empty() {
        return (runs, 0);
    }
    let mut st = 0u32;
    let mut b = l[0];
    for (i, &c) in l.iter().enumerate().skip(1) {
        if c != b {
            runs.push(Run { st, len: i as u32 - st, byte: b });
            st = i as u32;
            b = c;
        }
    }
    runs.push(Run { st, len: n - st, byte: b });
    (runs, n)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: bcsc-kernel <data_dir> <sset> <dir:psi|lf> <ord:dec|inc> <mode:check|bench|bench-noflat> <ids...>");
        std::process::exit(2);
    }
    let data_dir = Path::new(&args[1]);
    let sset = &args[2];
    let dir_psi = args[3] == "psi";
    let dec_freq = args[4] == "dec";
    let mode = &args[5];
    let ids: Vec<usize> = args[6..].iter().map(|s| s.parse().unwrap()).collect();

    let sep = b',';
    let mpath = data_dir.join(sset).join("manifest.tsv");
    let mtext = fs::read_to_string(mpath).expect("manifest");
    let mut map = std::collections::HashMap::new();
    for line in mtext.lines().skip(1) {
        let cols: Vec<&str> = line.split('\t').collect();
        let ord: usize = cols[0].parse().unwrap();
        let n: u32 = cols[2].parse().unwrap();
        let p: u32 = cols[3].parse().unwrap();
        map.insert(ord, (n, p));
    }

    let mut tot_r = 0usize;
    let mut tot_out = 0usize;
    let mut tot_other = 0usize;
    let mut tot_self = 0usize;
    let mut tot_splits = 0usize;
    let mut tot_final = 0usize;
    let mut bad = 0usize;

    for bid in ids {
        let (n, p) = *map.get(&bid).expect("bid in manifest");
        let lpath = data_dir.join(sset).join(format!("b{:04}.L", bid));
        let (runs, rn) = load_runs(&lpath);
        assert_eq!(n, rn);
        let t_buf = if mode == "check" {
            Some(fs::read(data_dir.join(sset).join(format!("b{:04}.T", bid))).expect("read .T"))
        } else {
            None
        };
        let flatten = mode != "bench-noflat";
        let res = bcsc_construct(n, p, &runs, sep, dir_psi, dec_freq, flatten, t_buf.as_deref());
        tot_r += runs.len();
        tot_out += res.total_out;
        tot_other += res.total_other;
        tot_self += res.total_self;
        tot_splits += res.total_splits;
        tot_final += res.final_pieces;
        if !res.ok || (mode == "check" && !res.exact_t) {
            bad += 1;
            eprintln!("FAIL {}:{} ok={} reason={} exact_t={}", sset, bid, res.ok, res.reason, res.exact_t);
        }
        if mode == "check" {
            println!("{}:{} r={} V={} final={} out={:.3}r other={:.3}r ok={} exact_t={}",
                sset, bid, runs.len(), res.v, res.final_pieces,
                res.total_out as f64 / runs.len() as f64,
                res.total_other as f64 / runs.len() as f64,
                res.ok, res.exact_t);
        }
    }
    println!("SUMMARY blocks={} r={} final={} out={:.4}r other={:.4}r self={:.4}r splits={:.4}r bad={}",
        args.len() - 6, tot_r, tot_final,
        tot_out as f64 / tot_r as f64,
        tot_other as f64 / tot_r as f64,
        tot_self as f64 / tot_r as f64,
        tot_splits as f64 / tot_r as f64,
        bad);
    if bad > 0 {
        std::process::exit(1);
    }
}
