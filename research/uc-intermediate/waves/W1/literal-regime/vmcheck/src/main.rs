//! Reject-only VM check for body B2 (chain-free descending literal skip sweep).
//! Times, on real Open-shaped link tables dumped from TRAIN captures:
//!   chase: Open-style 12-lane, 32-hop quanta, dependent u32 loads, u16 code batch store (ns/hop);
//!   sweep: the B2 sweep (descending bytes, suffix scan, gather, chain-free compose, sequential pair codes);
//!   chase2: the same chase over the composed table, with the covered-count bookkeeping.
//! Also checks covered == m on the composed table. VM timings may only REJECT (README rule 2).
use std::fs;
use std::hint::black_box;
use std::time::Instant;

const LANES: usize = 12;
const Q: usize = 32;

fn read_u32(p: &str) -> Vec<u32> {
    let b = fs::read(p).expect(p);
    b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

/// Open-shaped chase. Returns (hops, covered, sink).
#[inline(never)]
fn chase(links: &[u32], init: &[u32], bits: u32, stop: u32, c0: u32, c1: u32, count: bool) -> (u64, u64, u64) {
    let mask = (1u32 << bits) - 1;
    let n_seg = init.len();
    let mut state = [0u32; LANES];
    let mut live = [false; LANES];
    let mut next_seg = 0usize;
    for l in 0..LANES {
        if next_seg < n_seg {
            state[l] = init[next_seg];
            live[l] = true;
            next_seg += 1;
        }
    }
    let mut batch = [[0u16; Q]; LANES];
    let (mut hops, mut covered, mut sink) = (0u64, 0u64, 0u64);
    while live.iter().any(|&v| v) {
        for s in 0..Q {
            for l in 0..LANES {
                let x = state[l];
                batch[l][s] = (x >> bits) as u16;
                state[l] = unsafe { *links.get_unchecked((x & mask) as usize) };
            }
        }
        for l in 0..LANES {
            if !live[l] {
                continue;
            }
            let mut len = Q;
            for s in 0..Q {
                if batch[l][s] as u32 == stop {
                    len = s;
                    break;
                }
            }
            hops += len as u64;
            if count {
                let mut c = 0u64;
                for s in 0..len {
                    let v = batch[l][s] as u32;
                    c += (v.wrapping_sub(c0) < c1 - c0) as u64;
                }
                covered += len as u64 + c;
            }
            sink = sink.wrapping_add(batch[l][0] as u64);
            if len < Q {
                if next_seg < n_seg {
                    state[l] = init[next_seg];
                    next_seg += 1;
                } else {
                    live[l] = false;
                }
            }
        }
    }
    (hops, covered, sink)
}

/// B2 sweep. Returns (candidates, composites, pair codes).
#[inline(never)]
fn sweep(links: &mut [u32], rs: &[u32], bits: u32, slots: &mut Vec<[u8; 16]>, lens: &mut Vec<u8>, stop: u32)
    -> (u64, u64, u64) {
    let mask = (1u32 << bits) - 1;
    let (mut cand, mut comp, mut pairs) = (0u64, 0u64, 0u64);
    let base = slots.len() as u32;
    let mut next_code = base;
    for a in (0..256usize).rev() {
        let lo = rs[a] as usize;
        let hi = rs[a + 1] as usize;
        if hi <= lo {
            continue;
        }
        let bound = rs[a + 1];
        let mut prev_b = u32::MAX;
        let mut code = 0u32;
        let mut x = hi;
        while x > lo {
            x -= 1;
            let e = links[x];
            if (e >> bits) >= 256 {
                continue;
            }
            let y = e & mask;
            if y < bound {
                break;
            }
            cand += 1;
            let ey = unsafe { *links.get_unchecked(y as usize) };
            let cy = ey >> bits;
            if cy < 256 {
                if cy != prev_b {
                    if next_code + 1 >= stop {
                        break;
                    }
                    let mut s = [0u8; 16];
                    s[0] = a as u8;
                    s[1] = cy as u8;
                    slots.push(s);
                    lens.push(2);
                    code = next_code;
                    next_code += 1;
                    pairs += 1;
                    prev_b = cy;
                }
                links[x] = (code << bits) | (ey & mask);
                comp += 1;
            }
        }
    }
    (cand, comp, pairs)
}


/// B2 sweep, branch-minimised: the compose decision is a select (cmov) and the store is unconditional;
/// only the rare new-pair allocation branches on the gathered value. Returns (candidates, composites, pairs, touched).
#[inline(never)]
fn sweep_bm(links: &mut [u32], rs: &[u32], bits: u32, slots: &mut Vec<[u8; 16]>, lens: &mut Vec<u8>, stop: u32)
    -> (u64, u64, u64, u64) {
    let mask = (1u32 << bits) - 1;
    let (mut cand, mut comp, mut pairs, mut touched) = (0u64, 0u64, 0u64, 0u64);
    let mut next_code = slots.len() as u32;
    for a in (0..256usize).rev() {
        let lo = rs[a] as usize;
        let hi = rs[a + 1] as usize;
        if hi <= lo {
            continue;
        }
        let bound = rs[a + 1];
        let mut prev_b = u32::MAX;
        let mut code = 0u32;
        let mut x = hi;
        while x > lo {
            x -= 1;
            touched += 1;
            let e = links[x];
            if (e >> bits) >= 256 {
                continue;
            }
            let y = e & mask;
            if y < bound {
                break;
            }
            cand += 1;
            let ey = unsafe { *links.get_unchecked(y as usize) };
            let cy = ey >> bits;
            let ok = cy < 256;
            if ok & (cy != prev_b) {
                if next_code + 1 >= stop {
                    break;
                }
                let mut s = [0u8; 16];
                s[0] = a as u8;
                s[1] = cy as u8;
                slots.push(s);
                lens.push(2);
                code = next_code;
                next_code += 1;
                pairs += 1;
                prev_b = cy;
            }
            let v = (code << bits) | (ey & mask);
            links[x] = if ok { v } else { e };
            comp += ok as u64;
        }
    }
    (cand, comp, pairs, touched)
}

/// Sequential read baseline over the same touched rows (no gather): isolates the gather + compose share.
#[inline(never)]
fn scan_only(links: &[u32], rs: &[u32], bits: u32) -> (u64, u64) {
    let mask = (1u32 << bits) - 1;
    let (mut cand, mut acc) = (0u64, 0u64);
    for a in (0..256usize).rev() {
        let lo = rs[a] as usize;
        let hi = rs[a + 1] as usize;
        if hi <= lo {
            continue;
        }
        let bound = rs[a + 1];
        let mut x = hi;
        while x > lo {
            x -= 1;
            let e = links[x];
            if (e >> bits) >= 256 {
                continue;
            }
            let y = e & mask;
            if y < bound {
                break;
            }
            cand += 1;
            acc = acc.wrapping_add(y as u64);
        }
    }
    (cand, acc)
}


/// B2 sweep, decoupled: per byte, a sequential scan collects the candidate suffix (x, y) into a buffer, then a
/// gather loop with software prefetch 16 ahead composes with a select; the only data-dependent branch left is
/// the rare new-pair allocation. Returns (candidates, composites, pairs).
fn sweep_dc(links: &mut [u32], rs: &[u32], bits: u32, slots: &mut Vec<[u8; 16]>, lens: &mut Vec<u8>, stop: u32,
            buf: &mut Vec<(u32, u32)>) -> (u64, u64, u64) {
    use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};
    let mask = (1u32 << bits) - 1;
    let (mut cand, mut comp, mut pairs) = (0u64, 0u64, 0u64);
    let mut next_code = slots.len() as u32;
    for a in (0..256usize).rev() {
        let lo = rs[a] as usize;
        let hi = rs[a + 1] as usize;
        if hi <= lo {
            continue;
        }
        let bound = rs[a + 1];
        buf.clear();
        let mut x = hi;
        while x > lo {
            x -= 1;
            let e = links[x];
            if (e >> bits) >= 256 {
                continue;
            }
            let y = e & mask;
            if y < bound {
                break;
            }
            buf.push((x as u32, e));
        }
        cand += buf.len() as u64;
        let mut prev_b = u32::MAX;
        let mut code = 0u32;
        let nb = buf.len();
        for k in 0..nb {
            if k + 16 < nb {
                let yy = (buf[k + 16].1 & mask) as usize;
                unsafe { _mm_prefetch(links.as_ptr().add(yy) as *const i8, _MM_HINT_T0) };
            }
            let (xx, e) = buf[k];
            let y = e & mask;
            let ey = unsafe { *links.get_unchecked(y as usize) };
            let cy = ey >> bits;
            let ok = cy < 256;
            if ok & (cy != prev_b) {
                if next_code + 1 >= stop {
                    break;
                }
                let mut s = [0u8; 16];
                s[0] = a as u8;
                s[1] = cy as u8;
                slots.push(s);
                lens.push(2);
                code = next_code;
                next_code += 1;
                pairs += 1;
                prev_b = cy;
            }
            let v = (code << bits) | (ey & mask);
            unsafe { *links.get_unchecked_mut(xx as usize) = if ok { v } else { e } };
            comp += ok as u64;
        }
    }
    (cand, comp, pairs)
}


/// Pure gather cost over the candidate y list (prepared outside timing), and the same with a sequential y list
/// (sorted) for contrast. Returns sink.
#[inline(never)]
fn gather_only(links: &[u32], ys: &[u32]) -> u64 {
    let mut s = 0u64;
    for &y in ys {
        s = s.wrapping_add(unsafe { *links.get_unchecked(y as usize) } as u64);
    }
    s
}

fn collect_ys(links: &[u32], rs: &[u32], bits: u32) -> Vec<u32> {
    let mask = (1u32 << bits) - 1;
    let mut ys = Vec::new();
    for a in (0..256usize).rev() {
        let lo = rs[a] as usize;
        let hi = rs[a + 1] as usize;
        if hi <= lo {
            continue;
        }
        let bound = rs[a + 1];
        let mut x = hi;
        while x > lo {
            x -= 1;
            let e = links[x];
            if (e >> bits) >= 256 {
                continue;
            }
            let y = e & mask;
            if y < bound {
                break;
            }
            ys.push(y);
        }
    }
    ys
}


/// Full ascending pass over all rows, branch-free candidate test (contrast for the scan loop form). Returns
/// (rows, candidates).
fn scan_all(links: &[u32], rs: &[u32], bits: u32) -> (u64, u64) {
    let mask = (1u32 << bits) - 1;
    let mut cand = 0u64;
    for a in 0..256usize {
        let lo = rs[a] as usize;
        let hi = rs[a + 1] as usize;
        let bound = rs[a + 1];
        for &e in &links[lo..hi] {
            let lit = (e >> bits) < 256;
            let c = lit & ((e & mask) >= bound);
            cand += c as u64;
        }
    }
    (links.len() as u64, cand)
}

fn median(v: &mut Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let mut ids: Vec<String> = std::env::args().skip(1).collect();
    if ids.first().map(|s| s == "cg").unwrap_or(false) {
        // one pass of each kernel on one block, for Cachegrind (E1): chase, sweep, sweep_bm, scan_only
        let id = &ids[1];
        let base = format!("data/b{id}");
        let txt = fs::read_to_string(format!("{base}.txt")).unwrap();
        let mut it = txt.split_whitespace().map(|s| s.parse::<u32>().unwrap());
        let (m, bits, stop) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
        let links0 = read_u32(&format!("{base}.links"));
        let rs = read_u32(&format!("{base}.rs"));
        let init = read_u32(&format!("{base}.init"));
        let r = chase(&links0, &init, bits, stop, 0, 1, false);
        let mut l1 = links0.clone();
        let mut slots: Vec<[u8; 16]> = vec![[0u8; 16]; 1856];
        let mut lens: Vec<u8> = vec![1u8; 1856];
        slots.reserve(4096);
        lens.reserve(4096);
        let s1 = sweep(&mut l1, &rs, bits, &mut slots, &mut lens, stop);
        let mut l2 = links0.clone();
        let mut slots2: Vec<[u8; 16]> = vec![[0u8; 16]; 1856];
        let mut lens2: Vec<u8> = vec![1u8; 1856];
        slots2.reserve(4096);
        lens2.reserve(4096);
        let s2 = sweep_bm(&mut l2, &rs, bits, &mut slots2, &mut lens2, stop);
        let q = scan_only(&links0, &rs, bits);
        let c0 = 1856u32;
        let r2 = chase(&l1, &init, bits, stop, c0, c0 + s1.2 as u32, true);
        println!("m {m} hops {} cand {} comp {} pairs {} touched {} scan {} hops2 {} covered {}", r.0, s1.0, s1.1, s1.2, s2.3, q.0, r2.0, r2.1);
        black_box((r, s2, q));
        return;
    }
    ids.retain(|_| true);
    let reps = 41;
    println!("block m bits chase_ns_hop sweep_ns_cand sweepbm_ns_cand sweepdc_ns_cand scan_ns_cand chase2_ns_hop cand comp pairs touched covered_ok");
    for id in ids {
        let base = format!("data/b{id}");
        let txt = fs::read_to_string(format!("{base}.txt")).unwrap();
        let mut it = txt.split_whitespace().map(|s| s.parse::<u32>().unwrap());
        let (m, bits, stop) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
        let links0 = read_u32(&format!("{base}.links"));
        let rs = read_u32(&format!("{base}.rs"));
        let init = read_u32(&format!("{base}.init"));
        let (mut tc, mut ts, mut tb, mut tq, mut tc2, mut tdc) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut last = (0u64, 0u64, 0u64, 0u64, 0u64);
        for _ in 0..reps {
            let t = Instant::now();
            let r = chase(&links0, &init, bits, stop, 0, 1, false);
            tc.push(t.elapsed().as_nanos() as f64 / r.0 as f64);
            black_box(r);
            let mut links = links0.clone();
            let mut slots: Vec<[u8; 16]> = vec![[0u8; 16]; 1856];
            let mut lens: Vec<u8> = vec![1u8; 1856];
            slots.reserve(4096);
            lens.reserve(4096);
            let t = Instant::now();
            let (cand, _comp, _pairs) = sweep(&mut links, &rs, bits, &mut slots, &mut lens, stop);
            ts.push(t.elapsed().as_nanos() as f64 / cand as f64);
            let mut links = links0.clone();
            let mut slots: Vec<[u8; 16]> = vec![[0u8; 16]; 1856];
            let mut lens: Vec<u8> = vec![1u8; 1856];
            slots.reserve(4096);
            lens.reserve(4096);
            let t = Instant::now();
            let (cand, comp, pairs, touched) = sweep_bm(&mut links, &rs, bits, &mut slots, &mut lens, stop);
            tb.push(t.elapsed().as_nanos() as f64 / cand as f64);
            let mut links = links0.clone();
            let mut slots: Vec<[u8; 16]> = vec![[0u8; 16]; 1856];
            let mut lens: Vec<u8> = vec![1u8; 1856];
            slots.reserve(4096);
            lens.reserve(4096);
            let mut buf: Vec<(u32, u32)> = Vec::with_capacity(1 << 16);
            let t = Instant::now();
            let (cd, cm, _) = sweep_dc(&mut links, &rs, bits, &mut slots, &mut lens, stop, &mut buf);
            tdc.push(t.elapsed().as_nanos() as f64 / cd as f64);
            assert_eq!(cm, comp);
            let t = Instant::now();
            let q = scan_only(&links0, &rs, bits);
            tq.push(t.elapsed().as_nanos() as f64 / q.0 as f64);
            black_box(q);
            let c0 = 1856u32;
            let c1 = c0 + pairs as u32;
            let t = Instant::now();
            let r2 = chase(&links, &init, bits, stop, c0, c1, true);
            tc2.push(t.elapsed().as_nanos() as f64 / r2.0 as f64);
            black_box(&r2);
            last = (cand, comp, pairs, touched, r2.1);
        }
        let (cand, comp, pairs, touched, covered) = last;
        let ys = collect_ys(&links0, &rs, bits);
        let mut ysr = ys.clone();
        // a random permutation of the same y multiset (destroys the monotone sweep locality)
        let mut st = 0x9E3779B97F4A7C15u64;
        for i in (1..ysr.len()).rev() {
            st ^= st << 13; st ^= st >> 7; st ^= st << 17;
            let j = (st % (i as u64 + 1)) as usize;
            ysr.swap(i, j);
        }
        let (mut g1, mut g2) = (Vec::new(), Vec::new());
        for _ in 0..reps {
            let t = Instant::now();
            black_box(gather_only(&links0, &ys));
            g1.push(t.elapsed().as_nanos() as f64 / ys.len() as f64);
            let t = Instant::now();
            black_box(gather_only(&links0, &ysr));
            g2.push(t.elapsed().as_nanos() as f64 / ys.len() as f64);
        }
        let mut g3 = Vec::new();
        let mut cc = 0;
        for _ in 0..reps {
            let t = Instant::now();
            let (rows, c) = scan_all(&links0, &rs, bits);
            g3.push(t.elapsed().as_nanos() as f64 / rows as f64);
            cc = c;
        }
        println!("  gather-only ns: sweep order {:.3}  random order {:.3}; full ascending branch-free scan {:.3} ns/row (cand {cc})",
                 median(&mut g1), median(&mut g2), median(&mut g3));
        println!("{id} {m} {bits} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {cand} {comp} {pairs} {touched} {}",
                 median(&mut tc), median(&mut ts), median(&mut tb), median(&mut tdc), median(&mut tq), median(&mut tc2),
                 covered == m as u64);
    }
}
