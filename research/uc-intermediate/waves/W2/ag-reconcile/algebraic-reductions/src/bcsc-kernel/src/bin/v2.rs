//! Lean zero-indirection Byte-Class Schur Complement (BCSC-v2) for SPI (E1 floor test).
//! - Eliminates global random-order `live[]`: stores `OutPc` directly in per-dom-bucket
//!   `out_q[dom_bk]` and `QPc` directly in per-img-bucket `in_q[img_bk]`.
//! - Uses a 257-byte L1-resident `eliminated[]` array to skip stale `in_q` entries in O(1)
//!   with ZERO random memory reads.
//! - Replaces `quicksort` with insertion sort (<= 32) + 2-pass 10-bit LSD radix sort (> 32).
//! - Direct `dom_bk = byte_bk[b]` in init. Zero unsafe code.

use std::env;
use std::fs;
use std::path::Path;

const NONE_BK: u16 = 0xFFFF;
const LUT_SHIFT: u32 = 8;

#[derive(Clone, Copy)]
struct Run {
    st: u32,
    len: u32,
    byte: u8,
}

#[derive(Clone, Copy, Default)]
struct OutPc {
    dom: u32,
    img: u32,
    w: u32,
    wid: u32,
}

#[derive(Clone, Copy, Default)]
struct QPc {
    img: u32,
    dom: u32,
    w: u32,
    wid: u32,
    dom_bk: u16,
    _pad: u16,
    out_idx: u32,
}

#[derive(Clone, Copy)]
struct FinalPc {
    dom: u32,
    img: u32,
    w: u32,
    wid: u32,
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

#[inline(always)]
fn sort_out_by_dom(v: &mut [OutPc], tmp: &mut Vec<OutPc>, counts: &mut [u32; 1024]) {
    let n = v.len();
    if n <= 32 {
        for i in 1..n {
            let x = v[i];
            let mut j = i;
            while j > 0 && v[j - 1].dom > x.dom {
                v[j] = v[j - 1];
                j -= 1;
            }
            v[j] = x;
        }
        return;
    }
    tmp.resize(n, OutPc::default());
    counts.fill(0);
    for x in v.iter() { counts[(x.dom & 0x3FF) as usize] += 1; }
    let mut s = 0u32;
    for c in counts.iter_mut() { let t = *c; *c = s; s += t; }
    for &x in v.iter() { let b = (x.dom & 0x3FF) as usize; let p = counts[b] as usize; tmp[p] = x; counts[b] += 1; }
    counts.fill(0);
    for x in tmp.iter() { counts[((x.dom >> 10) & 0x3FF) as usize] += 1; }
    s = 0;
    for c in counts.iter_mut() { let t = *c; *c = s; s += t; }
    for &x in tmp.iter() { let b = ((x.dom >> 10) & 0x3FF) as usize; let p = counts[b] as usize; v[p] = x; counts[b] += 1; }
}

#[inline(always)]
fn sort_q_by_img(v: &mut [QPc], tmp: &mut Vec<QPc>, counts: &mut [u32; 1024]) {
    let n = v.len();
    if n <= 32 {
        for i in 1..n {
            let x = v[i];
            let mut j = i;
            while j > 0 && v[j - 1].img > x.img {
                v[j] = v[j - 1];
                j -= 1;
            }
            v[j] = x;
        }
        return;
    }
    tmp.resize(n, QPc::default());
    counts.fill(0);
    for x in v.iter() { counts[(x.img & 0x3FF) as usize] += 1; }
    let mut s = 0u32;
    for c in counts.iter_mut() { let t = *c; *c = s; s += t; }
    for &x in v.iter() { let b = (x.img & 0x3FF) as usize; let p = counts[b] as usize; tmp[p] = x; counts[b] += 1; }
    counts.fill(0);
    for x in tmp.iter() { counts[((x.img >> 10) & 0x3FF) as usize] += 1; }
    s = 0;
    for c in counts.iter_mut() { let t = *c; *c = s; s += t; }
    for &x in tmp.iter() { let b = ((x.img >> 10) & 0x3FF) as usize; let p = counts[b] as usize; v[p] = x; counts[b] += 1; }
}

#[inline(never)]
fn bcsc_v2(
    n: u32,
    p: u32,
    runs: &[Run],
    sep: u8,
    dec_freq: bool,
    no_rope: bool,
    check_t: Option<&[u8]>,
) -> (bool, usize, usize, usize, usize, bool) {
    let mut counts = [0u32; 256];
    let mut p_byte = 0u8;
    let mut p_eq_before = 0u32;
    let mut seen_p = false;
    let mut total_len = 0u32;
    for r in runs {
        let b = r.byte as usize;
        if !seen_p && p >= r.st && p < r.st + r.len {
            p_byte = r.byte;
            p_eq_before = counts[b] + (p - r.st);
            seen_p = true;
        }
        counts[b] += r.len;
        total_len = total_len.saturating_add(r.len);
    }
    if n == 0 || p >= n || n >= (1 << 20) || total_len != n || !seen_p {
        return (false, 0, 0, 0, 0, false);
    }

    let mut c_off = [0u32; 257];
    for b in 0..256 {
        c_off[b + 1] = c_off[b] + counts[b];
    }
    let lf_p = c_off[p_byte as usize] + p_eq_before;

    let mut b_starts: Vec<u32> = Vec::with_capacity(257);
    let mut b_ends: Vec<u32> = Vec::with_capacity(257);
    let mut byte_bk = [NONE_BK; 256];
    for b in 0..256usize {
        let lo = c_off[b];
        let hi = c_off[b + 1];
        if lo == hi || b as u8 == sep {
            continue;
        }
        byte_bk[b] = b_starts.len() as u16;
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

    let r_len = runs.len();
    let mut out_q: Vec<Vec<OutPc>> = (0..nb).map(|_| Vec::new()).collect();
    let mut in_q: Vec<Vec<QPc>> = (0..nb).map(|_| Vec::new()).collect();
    let mut final_pcs: Vec<FinalPc> = Vec::with_capacity(r_len / 4 + 16);
    let mut occ = [0u32; 256];
    occ.copy_from_slice(&c_off[..256]);

    // Init: dir = psi (dom = lfst, img = r.st). Use coarse LUT for fast img lookup!
    for r in runs {
        let b = r.byte as usize;
        let lfst = occ[b];
        occ[b] += r.len;
        let d0 = lfst;
        let im0 = r.st;
        let w0 = r.len;
        let wid0 = r.byte as u32;

        let di0 = byte_bk[b];
        if di0 == NONE_BK {
            let mut cur_i = im0;
            let end_i = im0 + w0;
            let mut ii = lut[(cur_i >> LUT_SHIFT) as usize] as usize;
            while cur_i < end_i {
                while ii < nb && b_ends[ii] <= cur_i { ii += 1; }
                let (img_bk, seg_end_i) = if ii < nb && b_starts[ii] < end_i {
                    if cur_i < b_starts[ii] {
                        (NONE_BK, b_starts[ii])
                    } else {
                        let e = end_i.min(b_ends[ii]);
                        let bk = ii as u16;
                        if e == b_ends[ii] { ii += 1; }
                        (bk, e)
                    }
                } else {
                    (NONE_BK, end_i)
                };
                let sw = seg_end_i - cur_i;
                let sd = d0 + (cur_i - im0);
                if img_bk == NONE_BK {
                    final_pcs.push(FinalPc { dom: sd, img: cur_i, w: sw, wid: wid0 });
                } else {
                    in_q[img_bk as usize].push(QPc {
                        img: cur_i, dom: sd, w: sw, wid: wid0, dom_bk: NONE_BK, _pad: 0, out_idx: 0,
                    });
                }
                cur_i = seg_end_i;
            }
            continue;
        }

        let mut cur_d = d0;
        let end_d = d0 + w0;
        let mut di = di0 as usize;
        while cur_d < end_d {
            while di < nb && b_ends[di] <= cur_d { di += 1; }
            let (dom_bk, seg_end_d) = if di < nb && b_starts[di] < end_d {
                if cur_d < b_starts[di] {
                    (NONE_BK, b_starts[di])
                } else {
                    let e = end_d.min(b_ends[di]);
                    let bk = di as u16;
                    if e == b_ends[di] { di += 1; }
                    (bk, e)
                }
            } else {
                (NONE_BK, end_d)
            };
            let seg_w1 = seg_end_d - cur_d;
            let seg_im1 = im0 + (cur_d - d0);

            let mut cur_i = seg_im1;
            let end_i = seg_im1 + seg_w1;
            let mut ii = lut[(cur_i >> LUT_SHIFT) as usize] as usize;
            while cur_i < end_i {
                while ii < nb && b_ends[ii] <= cur_i { ii += 1; }
                let (img_bk, seg_end_i) = if ii < nb && b_starts[ii] < end_i {
                    if cur_i < b_starts[ii] {
                        (NONE_BK, b_starts[ii])
                    } else {
                        let e = end_i.min(b_ends[ii]);
                        let bk = ii as u16;
                        if e == b_ends[ii] { ii += 1; }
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
                    let oidx = if dom_bk != NONE_BK {
                        let oi = out_q[dom_bk as usize].len() as u32;
                        out_q[dom_bk as usize].push(OutPc { dom: sd, img: cur_i, w: sw, wid: wid0 });
                        oi
                    } else {
                        0
                    };
                    if img_bk != NONE_BK && img_bk != dom_bk {
                        in_q[img_bk as usize].push(QPc {
                            img: cur_i, dom: sd, w: sw, wid: wid0, dom_bk, _pad: 0, out_idx: oidx,
                        });
                    }
                }
                cur_i = seg_end_i;
            }
            cur_d = seg_end_d;
        }
    }

    let mut order: Vec<usize> = (0..nb).collect();
    if dec_freq {
        order.sort_unstable_by_key(|&k| std::cmp::Reverse(b_ends[k] - b_starts[k]));
    } else {
        order.sort_unstable_by_key(|&k| b_ends[k] - b_starts[k]);
    }

    let mut eliminated = vec![false; nb];
    let mut rope: Vec<(u32, u32)> = if no_rope { Vec::new() } else { Vec::with_capacity(r_len + r_len / 2) };
    let mut tmp_out: Vec<OutPc> = Vec::with_capacity(8192);
    let mut queue: Vec<QPc> = Vec::with_capacity(8192);
    let mut next_q: Vec<QPc> = Vec::with_capacity(4096);
    let mut tmp_q: Vec<QPc> = Vec::with_capacity(8192);
    let mut rcounts = [0u32; 1024];

    let mut total_out = 0usize;
    let mut total_other = 0usize;
    let mut total_self = 0usize;

    for bk in order {
        let lo = b_starts[bk];
        let hi = b_ends[bk];

        let raw_q = std::mem::take(&mut in_q[bk]);
        queue.clear();
        for q in raw_q {
            if q.dom_bk != NONE_BK && eliminated[q.dom_bk as usize] {
                continue;
            }
            queue.push(q);
        }
        eliminated[bk] = true;

        if queue.is_empty() {
            out_q[bk].clear();
            continue;
        }

        let mut out_pcs = std::mem::take(&mut out_q[bk]);
        sort_out_by_dom(&mut out_pcs, &mut tmp_out, &mut rcounts);
        let nout = out_pcs.len();

        let mut iters = 0u32;
        let width = hi - lo;
        while !queue.is_empty() {
            iters += 1;
            if iters > width + 1 {
                return (false, 0, total_out, total_other, total_self, false);
            }
            sort_q_by_img(&mut queue, &mut tmp_q, &mut rcounts);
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
                    let new_wid = if no_rope {
                        ob.wid
                    } else {
                        let nid = 256 + rope.len() as u32;
                        rope.push((inc.wid, ob.wid));
                        nid
                    };

                    total_out += 1;
                    let is_self = new_im >= lo && new_im < hi;

                    if is_self {
                        let oidx = if first {
                            first = false;
                            inc.out_idx
                        } else if inc.dom_bk != NONE_BK {
                            let oi = out_q[inc.dom_bk as usize].len() as u32;
                            out_q[inc.dom_bk as usize].push(OutPc { dom: d_cur, img: new_im, w: seg_w, wid: new_wid });
                            oi
                        } else {
                            0
                        };
                        next_q.push(QPc {
                            img: new_im, dom: d_cur, w: seg_w, wid: new_wid,
                            dom_bk: inc.dom_bk, _pad: 0, out_idx: oidx,
                        });
                        total_self += 1;
                    } else {
                        let img_bk = get_bk(new_im, &lut, &b_ends, &b_starts);
                        if inc.dom_bk == NONE_BK && img_bk == NONE_BK {
                            final_pcs.push(FinalPc { dom: d_cur, img: new_im, w: seg_w, wid: new_wid });
                            first = false;
                        } else {
                            let oidx = if inc.dom_bk != NONE_BK {
                                if first {
                                    first = false;
                                    out_q[inc.dom_bk as usize][inc.out_idx as usize] = OutPc {
                                        dom: d_cur, img: new_im, w: seg_w, wid: new_wid,
                                    };
                                    inc.out_idx
                                } else {
                                    let oi = out_q[inc.dom_bk as usize].len() as u32;
                                    out_q[inc.dom_bk as usize].push(OutPc {
                                        dom: d_cur, img: new_im, w: seg_w, wid: new_wid,
                                    });
                                    oi
                                }
                            } else {
                                first = false;
                                0
                            };
                            if img_bk != NONE_BK && img_bk != inc.dom_bk {
                                in_q[img_bk as usize].push(QPc {
                                    img: new_im, dom: d_cur, w: seg_w, wid: new_wid,
                                    dom_bk: inc.dom_bk, _pad: 0, out_idx: oidx,
                                });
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
        // Return out_pcs Vec capacity to next bucket? (Dropped here; small.)
    }

    let sep_lo = c_off[sep as usize];
    let sep_hi = c_off[sep as usize + 1];
    let has_extra_p = !(sep_lo <= lf_p && lf_p < sep_hi);
    let v = (sep_hi - sep_lo) as usize + usize::from(has_extra_p);

    let mut exact_t = false;
    if let Some(t_exp) = check_t {
        let y_rank = |y: u32| -> usize {
            if y == lf_p && has_extra_p { (sep_hi - sep_lo) as usize } else { (y - sep_lo) as usize }
        };
        let mut next_y = vec![u32::MAX; v];
        let mut fp_idx = vec![u32::MAX; v];
        for (pi, fp) in final_pcs.iter().enumerate() {
            for off in 0..fp.w {
                let r = y_rank(fp.dom + off);
                next_y[r] = y_rank(fp.img + off) as u32;
                fp_idx[r] = pi as u32;
            }
        }
        let mut stack: Vec<u32> = Vec::with_capacity(256);
        let mut words: Vec<Vec<u8>> = Vec::with_capacity(final_pcs.len());
        let mut raw_sum = 0u64;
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
            words.push(buf);
        }
        let pr = y_rank(lf_p);
        let mut cur = pr;
        let mut vis = 0usize;
        let mut rec = Vec::with_capacity(n as usize);
        for _ in 0..v {
            rec.extend_from_slice(&words[fp_idx[cur] as usize]);
            cur = next_y[cur] as usize;
            vis += 1;
            if cur == pr { break; }
        }
        exact_t = raw_sum == n as u64
            && vis == v
            && cur == pr
            && rec.len() == t_exp.len()
            && rec[0] == t_exp[t_exp.len() - 1]
            && rec[1..] == t_exp[..t_exp.len() - 1];
    }

    (true, final_pcs.len(), total_out, total_other, total_self, exact_t)
}

fn load_runs(path: &Path) -> (Vec<Run>, u32) {
    let l = fs::read(path).expect("read .L");
    let n = l.len() as u32;
    let mut runs = Vec::new();
    if l.is_empty() { return (runs, 0); }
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
    let data_dir = Path::new(&args[1]);
    let sset = &args[2];
    let dec_freq = args[3] == "dec";
    let mode = &args[4];
    let no_rope = mode == "norope";
    let do_check = mode == "check";
    let ids: Vec<usize> = args[5..].iter().map(|s| s.parse().unwrap()).collect();

    let mtext = fs::read_to_string(data_dir.join(sset).join("manifest.tsv")).expect("manifest");
    let mut map = std::collections::HashMap::new();
    for line in mtext.lines().skip(1) {
        let cols: Vec<&str> = line.split('\t').collect();
        map.insert(cols[0].parse::<usize>().unwrap(), (cols[2].parse::<u32>().unwrap(), cols[3].parse::<u32>().unwrap()));
    }

    let mut tot_r = 0usize;
    let mut tot_out = 0usize;
    let mut tot_other = 0usize;
    let mut tot_self = 0usize;
    let mut tot_final = 0usize;
    let mut bad = 0usize;

    for bid in ids {
        let (n, p) = *map.get(&bid).unwrap();
        let (runs, _) = load_runs(&data_dir.join(sset).join(format!("b{:04}.L", bid)));
        let t_buf = if do_check {
            Some(fs::read(data_dir.join(sset).join(format!("b{:04}.T", bid))).unwrap())
        } else { None };
        let (ok, fp, out, other, self_e, exact_t) = bcsc_v2(n, p, &runs, b',', dec_freq, no_rope, t_buf.as_deref());
        tot_r += runs.len();
        tot_final += fp;
        tot_out += out;
        tot_other += other;
        tot_self += self_e;
        if !ok || (do_check && !exact_t) {
            bad += 1;
            eprintln!("FAIL {}:{} ok={} exact_t={}", sset, bid, ok, exact_t);
        }
    }
    println!("V2 blocks={} r={} final={} out={:.4}r other={:.4}r self={:.4}r bad={}",
        args.len() - 5, tot_r, tot_final,
        tot_out as f64 / tot_r as f64,
        tot_other as f64 / tot_r as f64,
        tot_self as f64 / tot_r as f64,
        bad);
    if bad > 0 { std::process::exit(1); }
}
