//! Checker E1 kernels for B2 (instruction and simulated-miss counts under Cachegrind; no timing claims).
//! sweep_tight: tightest scalar form I could write (raw pointers, one sub+cmp literal test, break at the
//!   suffix end, cmov compose, unconditional store on candidates, cold pair allocation).
//! sweep_bf: suffix located by the same scan, then a branch-free unconditional-gather loop over the suffix rows.
//! chase_plain / chase_cov: Open-shaped 12-lane chase (5-op hop) without / with an AVX2 covered count per
//!   lane-quantum (range compare on the 32 u16 codes, masked by len, popcount).
use std::fs;
use std::hint::black_box;

const LANES: usize = 12;
const Q: usize = 32;
const N: usize = 96;

fn rd(p: &str) -> Vec<u32> {
    let b = fs::read(p).expect(p);
    b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

#[inline(never)]
unsafe fn sweep_tight(links: &mut [u32], rs: &[u32], bits: u32, slots: &mut Vec<[u8; 16]>, lens: &mut Vec<u8>,
                      stop: u32) -> (u32, u32, u32) {
    let mask = (1u32 << bits) - 1;
    let lp = links.as_mut_ptr();
    let (mut cand, mut comp, mut pairs) = (0u32, 0u32, 0u32);
    let mut next = slots.len() as u32;
    let span = 1u32 << bits;
    let mut a = 256usize;
    'bytes: while a > 0 {
        a -= 1;
        let lo = *rs.get_unchecked(a) as usize;
        let hi = *rs.get_unchecked(a + 1);
        let lit_lo = (a as u32) << bits;
        let mut prev_b = u32::MAX;
        let mut code_sh = 0u32;
        let mut x = hi as usize;
        while x > lo {
            x -= 1;
            let e = *lp.add(x);
            if e.wrapping_sub(lit_lo) >= span {
                continue;
            }
            let y = e & mask;
            if y < hi {
                break;
            }
            cand += 1;
            let ey = *lp.add(y as usize);
            let cy = ey >> bits;
            let ok = cy < 256;
            if ok & (cy != prev_b) {
                if next + 1 >= stop {
                    break 'bytes;
                }
                let mut s = [0u8; 16];
                s[0] = a as u8;
                s[1] = cy as u8;
                slots.push(s);
                lens.push(2);
                code_sh = next << bits;
                next += 1;
                pairs += 1;
                prev_b = cy;
            }
            let v = code_sh | (ey & mask);
            *lp.add(x) = if ok { v } else { e };
            comp += ok as u32;
        }
    }
    (cand, comp, pairs)
}


#[inline(never)]
unsafe fn sweep_min(links: &mut [u32], rs: &[u32], bits: u32, slots: &mut Vec<[u8; 16]>, lens: &mut Vec<u8>,
                    stop: u32) -> u32 {
    let mask = (1u32 << bits) - 1;
    let lp = links.as_mut_ptr();
    let mut next = slots.len() as u32;
    let span = 1u32 << bits;
    let mut a = 256usize;
    'bytes: while a > 0 {
        a -= 1;
        let lo = *rs.get_unchecked(a) as usize;
        let hi = *rs.get_unchecked(a + 1);
        let lit_lo = (a as u32) << bits;
        let mut prev_b = u32::MAX;
        let mut code_sh = 0u32;
        let mut x = hi as usize;
        while x > lo {
            x -= 1;
            let e = *lp.add(x);
            if e.wrapping_sub(lit_lo) >= span {
                continue;
            }
            let y = e & mask;
            if y < hi {
                break;
            }
            let ey = *lp.add(y as usize);
            let cy = ey >> bits;
            if cy < 256 {
                if cy != prev_b {
                    if next + 1 >= stop {
                        break 'bytes;
                    }
                    let mut s = [0u8; 16];
                    s[0] = a as u8;
                    s[1] = cy as u8;
                    slots.push(s);
                    lens.push(2);
                    code_sh = next << bits;
                    next += 1;
                    prev_b = cy;
                }
                *lp.add(x) = code_sh | (ey & mask);
            }
        }
    }
    next
}


/// Lean scalar form: no statistics, branch-free compose select with an unconditional store, new pairs recorded
/// into a small fixed buffer (flushed to the dictionary after the byte), so the hot loop keeps its state in registers.
#[inline(never)]
unsafe fn sweep_lean(links: &mut [u32], rs: &[u32], bits: u32, pairbuf: &mut [u16; 4096], base: u32, stop: u32) -> u32 {
    let mask = (1u32 << bits) - 1;
    let lp = links.as_mut_ptr();
    let mut next = base;
    let span = 1u32 << bits;
    let limit = stop - 1;
    let mut a = 256usize;
    while a > 0 {
        a -= 1;
        let lo = *rs.get_unchecked(a) as usize;
        let hi = *rs.get_unchecked(a + 1);
        let lit_lo = (a as u32) << bits;
        let mut prev_b = u32::MAX;
        let mut code_sh = 0u32;
        let mut x = hi as usize;
        while x > lo {
            x -= 1;
            let e = *lp.add(x);
            if e.wrapping_sub(lit_lo) >= span {
                continue;
            }
            let y = e & mask;
            if y < hi {
                break;
            }
            let ey = *lp.add(y as usize);
            let cy = ey >> bits;
            let ok = cy < 256;
            if ok & (cy != prev_b) {
                if next >= limit {
                    return next;
                }
                *pairbuf.get_unchecked_mut(((next - base) & 4095) as usize) = ((a as u16) << 8) | cy as u16;
                code_sh = next << bits;
                next += 1;
                prev_b = cy;
            }
            let v = code_sh | (ey & mask);
            *lp.add(x) = if ok { v } else { e };
        }
    }
    next
}

#[inline(never)]
unsafe fn sweep_bf(links: &mut [u32], rs: &[u32], bits: u32, slots: &mut Vec<[u8; 16]>, lens: &mut Vec<u8>,
                   stop: u32) -> (u32, u32, u32) {
    let mask = (1u32 << bits) - 1;
    let lp = links.as_mut_ptr();
    let (mut rows, mut comp, mut pairs) = (0u32, 0u32, 0u32);
    let mut next = slots.len() as u32;
    let span = 1u32 << bits;
    let mut a = 256usize;
    'bytes: while a > 0 {
        a -= 1;
        let lo = *rs.get_unchecked(a) as usize;
        let hi = *rs.get_unchecked(a + 1);
        let lit_lo = (a as u32) << bits;
        // locate the suffix start: first plain literal (scanning down) whose target is below hi
        let mut s0 = hi as usize;
        while s0 > lo {
            let e = *lp.add(s0 - 1);
            if e.wrapping_sub(lit_lo) < span && (e & mask) < hi {
                break;
            }
            s0 -= 1;
        }
        let mut prev_b = u32::MAX;
        let mut code_sh = 0u32;
        let mut x = hi as usize;
        while x > s0 {
            x -= 1;
            let e = *lp.add(x);
            let litx = e.wrapping_sub(lit_lo) < span;
            let ey = *lp.add((e & mask) as usize);
            let cy = ey >> bits;
            let ok = litx & (cy < 256);
            if ok & (cy != prev_b) {
                if next + 1 >= stop {
                    break 'bytes;
                }
                let mut s = [0u8; 16];
                s[0] = a as u8;
                s[1] = cy as u8;
                slots.push(s);
                lens.push(2);
                code_sh = next << bits;
                next += 1;
                pairs += 1;
                prev_b = cy;
            }
            let v = code_sh | (ey & mask);
            *lp.add(x) = if ok { v } else { e };
            comp += ok as u32;
            rows += 1;
        }
    }
    (rows, comp, pairs)
}

#[inline(never)]
unsafe fn chase(links: &[u32], init: &[u32], bits: u32, stop: u32, c0: u32, c1: u32, count: bool) -> (u64, u64) {
    use std::arch::x86_64::*;
    let mask = (1u32 << bits) - 1;
    let lp = links.as_ptr();
    let mut state = [0u32; LANES];
    let mut owner = [N; LANES];
    let mut next = 0usize;
    for l in 0..LANES {
        state[l] = init[next];
        owner[l] = next;
        next += 1;
    }
    let mut batch = [[0u16; Q]; LANES];
    let (mut taken, mut covered) = (0u64, 0u64);
    let mut complete = 0;
    let lo = _mm256_set1_epi16(c0 as i16);
    let width = _mm256_set1_epi16((c1 - c0 - 1) as i16);
    while complete < N {
        for s in 0..Q {
            for l in 0..LANES {
                let x = state[l];
                batch[l][s] = (x >> bits) as u16;
                state[l] = *lp.add((x & mask) as usize);
            }
        }
        for l in 0..LANES {
            if owner[l] == N {
                continue;
            }
            // stop position: SIMD compare (as the shipped kernel finds the stop code)
            let p = batch[l].as_ptr() as *const __m256i;
            let v0 = _mm256_loadu_si256(p);
            let v1 = _mm256_loadu_si256(p.add(1));
            let st = _mm256_set1_epi16(stop as i16);
            let m0 = _mm256_movemask_epi8(_mm256_cmpeq_epi16(v0, st)) as u32 as u64;
            let m1 = _mm256_movemask_epi8(_mm256_cmpeq_epi16(v1, st)) as u32 as u64;
            let mm = m0 | (m1 << 32);
            let len = if mm == 0 { Q } else { (mm.trailing_zeros() / 2) as usize };
            taken += len as u64;
            if count {
                // codes in [c0, c1): (v - c0) <=u (c1 - c0 - 1)  via min_epu16
                let d0 = _mm256_sub_epi16(v0, lo);
                let d1 = _mm256_sub_epi16(v1, lo);
                let k0 = _mm256_cmpeq_epi16(_mm256_min_epu16(d0, width), d0);
                let k1 = _mm256_cmpeq_epi16(_mm256_min_epu16(d1, width), d1);
                let b0 = _mm256_movemask_epi8(k0) as u32 as u64;
                let b1 = _mm256_movemask_epi8(k1) as u32 as u64;
                let bb = (b0 | (b1 << 32)) & (if len == Q { u64::MAX } else { (1u64 << (2 * len)) - 1 });
                covered += len as u64 + (bb.count_ones() / 2) as u64;
            }
            if len < Q {
                complete += 1;
                if next < N {
                    state[l] = init[next];
                    owner[l] = next;
                    next += 1;
                } else {
                    owner[l] = N;
                }
            }
        }
    }
    (taken, covered)
}


fn med(v: &mut Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

/// E2 (reject-only) timing on this VM: medians over 31 reps of lean sweep (ns/candidate), plain chase (ns/hop),
/// composed chase with covered count (ns per ORIGINAL hop, so the difference is the chase saving).
fn time_mode(id: &str) {
    use std::time::Instant;
    let base = format!("data/b{id}");
    let t = fs::read_to_string(format!("{base}.txt")).unwrap();
    let v: Vec<u32> = t.split_whitespace().map(|s| s.parse().unwrap()).collect();
    let (m, bits, stop, ncode) = (v[0], v[1], v[2], v[3]);
    let links0 = rd(&format!("{base}.links"));
    let rs = rd(&format!("{base}.rs"));
    let init = rd(&format!("{base}.init"));
    let (mut ts, mut tc, mut tc2) = (Vec::new(), Vec::new(), Vec::new());
    let mut cand = 0u32;
    let mut comp = 0u32;
    let mut lc = links0.clone();
    let mut pairs = 0u32;
    for _ in 0..31 {
        unsafe {
            let mut l = links0.clone();
            let mut pb = [0u16; 4096];
            let t0 = Instant::now();
            let r = sweep_lean(&mut l, &rs, bits, &mut pb, ncode, stop);
            let dt = t0.elapsed().as_nanos() as f64;
            black_box(&pb);
            if cand == 0 {
                let mut l1 = links0.clone();
                let mut s1: Vec<[u8; 16]> = vec![[0u8; 16]; ncode as usize];
                let mut n1: Vec<u8> = vec![1u8; ncode as usize];
                let rr = sweep_tight(&mut l1, &rs, bits, &mut s1, &mut n1, stop);
                cand = rr.0;
                comp = rr.1;
                pairs = rr.2;
                assert!(l1 == l);
                assert_eq!(r - ncode, pairs);
                lc = l.clone();
            }
            ts.push(dt / cand as f64);
            let t0 = Instant::now();
            let p = chase(&links0, &init, bits, stop, 0, 1, false);
            tc.push(t0.elapsed().as_nanos() as f64 / m as f64);
            black_box(p);
            let t0 = Instant::now();
            let q = chase(&lc, &init, bits, stop, ncode, ncode + pairs.max(1), true);
            tc2.push(t0.elapsed().as_nanos() as f64 / m as f64);
            assert_eq!(q.1, m as u64);
        }
    }
    let (s, c, c2) = (med(&mut ts), med(&mut tc), med(&mut tc2));
    println!("{id} m {m} cand {cand} comp {comp} | sweep_lean {s:.3} ns/cand | chase {c:.3} ns/hop | composed {c2:.3} ns/orig-hop | saving per removed hop {:.3} ns = {:.2} hop | sweep/chase-hop {:.2}",
             (c - c2) * m as f64 / comp as f64, (c - c2) * m as f64 / comp as f64 / c, s / c);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let id = &args[0];
    let which = args.get(1).map(|s| s.as_str()).unwrap_or("all");
    if which == "time" {
        time_mode(id);
        return;
    }
    let base = format!("data/b{id}");
    let t = fs::read_to_string(format!("{base}.txt")).unwrap();
    let v: Vec<u32> = t.split_whitespace().map(|s| s.parse().unwrap()).collect();
    let (m, bits, stop, ncode) = (v[0], v[1], v[2], v[3]);
    let links0 = rd(&format!("{base}.links"));
    let rs = rd(&format!("{base}.rs"));
    let init = rd(&format!("{base}.init"));
    let mk = || {
        let mut s: Vec<[u8; 16]> = vec![[0u8; 16]; ncode as usize];
        let mut l: Vec<u8> = vec![1u8; ncode as usize];
        s.reserve(4096);
        l.reserve(4096);
        (s, l)
    };
    unsafe {
        let mut l1 = links0.clone();
        let (mut s1, mut n1) = mk();
        let r1 = if which == "all" || which == "tight" { sweep_tight(&mut l1, &rs, bits, &mut s1, &mut n1, stop) } else { (0, 0, 0) };
        let mut l3 = links0.clone();
        let (mut s3, mut n3) = mk();
        let r3 = if which == "all" || which == "min" { sweep_min(&mut l3, &rs, bits, &mut s3, &mut n3, stop) } else { 0 };
        if which == "all" { assert!(l3 == l1, "sweep_min differs"); }
        black_box((&l3, &s3, &n3, r3));
        let mut l4 = links0.clone();
        let mut pb = [0u16; 4096];
        let r4 = if which == "all" || which == "lean" { sweep_lean(&mut l4, &rs, bits, &mut pb, ncode, stop) } else { 0 };
        if which == "all" { assert!(l4 == l1, "sweep_lean differs"); }
        black_box((&l4, &pb, r4));
        let mut l2 = links0.clone();
        let (mut s2, mut n2) = mk();
        let r2 = if which == "all" || which == "bf" { sweep_bf(&mut l2, &rs, bits, &mut s2, &mut n2, stop) } else { (0, 0, 0) };
        let c0 = ncode;
        let c1 = ncode + r1.2.max(1);
        let p = if which == "all" || which == "chase" { chase(&links0, &init, bits, stop, 0, 1, false) } else { (0, 0) };
        let q = if which == "all" || which == "chasecov" { chase(&l1, &init, bits, stop, c0, c1, true) } else { (0, 0) };
        println!("m {m} bits {bits} tight cand {} comp {} pairs {} | bf rows {} comp {} | chase taken {} | cov taken {} covered {}",
                 r1.0, r1.1, r1.2, r2.0, r2.1, p.0, q.0, q.1);
        black_box((l1, l2, s1, s2, n1, n2));
    }
}
