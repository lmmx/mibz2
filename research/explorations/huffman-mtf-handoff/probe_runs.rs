//! huffman-mtf-handoff probe (overlay only; see PLAN.md). Not a decoder.
use super::*;
use crate::bits::Bits;
use crate::block::{self, Census, CompactItem, CompactSymbols, Null, ScanScratch, SymBuf};
use std::hint::black_box;
use std::time::Instant;

#[cfg(target_arch = "x86_64")]
mod supplied;

/// The front's list moves, labels, counts and records with `(rank << 8 | width)` supplied a
/// literal; width 0 reads the next of `wide`.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn front_shape(b: &CompactSymbols, m: usize, sh: &Shape, f: &mut Runs) -> Option<usize> {
    use std::arch::x86_64::*;
    f.trusted = false;
    f.len = 0;
    f.injective = false;
    let s2u = &b.seq_to_unseq;
    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    #[repr(align(64))]
    struct Rows([u8; 224]);
    let mut rows = Rows([0; 224]);
    rows.0.copy_from_slice(&s2u[32..]);
    let tail = rows.0.as_mut_ptr();
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS.as_ptr();
    let mut slack = b.max_len / CAP as usize + 1;
    f.runs.clear();
    f.runs.reserve(m + slack + 2);
    let out0 = f.runs.as_mut_ptr();
    let mut out = out0;
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    macro_rules! long {
        ($c:expr, $t:expr) => {{
            let (c, total): (u64, u64) = ($c, $t);
            let more = total.div_ceil(CAP as u64).saturating_sub(1) as usize;
            big += total;
            if more > slack || big > b.max_len as u64 {
                return None;
            }
            slack -= more;
            cnt[c as usize] += total as u32;
            let mut left = total;
            while left > 0 {
                let len = left.min(CAP as u64);
                *out = ((c << 8) | len) as u16;
                out = out.add(1);
                left -= len;
            }
        }};
    }
    let mut wide = sh.wide.as_ptr();
    if sh.open > 0 {
        long!(s2u[0] as u64, sh.open as u64);
    }
    for &e in &sh.pairs {
        let s = (e >> 8) as usize;
        if s < 33 {
            let t = steps.add(s - 1);
            let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
            let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
            let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
            let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
            let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
            f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
            f0 = nf0;
        } else {
            let v = second(tail, s - 33, f1, idx);
            f1 = _mm_alignr_epi8::<15>(f1, f0);
            f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
        }
        let c = _mm_cvtsi128_si32(f0) as u8 as u64;
        let w = u64::from(e & 0xff);
        if w.wrapping_sub(1) < CAP as u64 {
            *(out as *mut u8) = w as u8;
            *(out as *mut u8).add(1) = c as u8;
            out = out.add(1);
            cnt[c as usize] += w as u32;
        } else if w != 0 {
            long!(c, w);
        } else {
            long!(c, u64::from(*wide));
            wide = wide.add(1);
        }
    }
    let n: u64 = cnt.iter().map(|&x| x as u64).sum();
    if n > b.max_len as u64 {
        return None;
    }
    f.runs.set_len(out.offset_from(out0) as usize);
    f.counts = cnt;
    let n = n as usize;
    f.trusted = n < (1 << 24);
    f.len = n;
    f.injective = seq_is_injective(&b.seq_to_unseq, b.eob);
    Some(n)
}

#[derive(Default, Clone)]
struct Shape {
    open: u32,
    pairs: Vec<u16>,
    wide: Vec<u32>,
}

fn shape(bytes: &[u8]) -> Shape {
    let mut sh = Shape::default();
    let (mut run, mut wt) = (0u32, 1u32);
    let mut cur: Option<u8> = None;
    let mut close = |cur: Option<u8>, run: u32| match cur {
        None => sh.open = run,
        Some(s) if run + 1 < 256 => sh.pairs.push(u16::from(s) << 8 | (run + 1) as u16),
        Some(s) => {
            sh.pairs.push(u16::from(s) << 8);
            sh.wide.push(run + 1);
        }
    };
    for &s in bytes {
        if s <= 1 {
            run += (u32::from(s) + 1) * wt;
            wt <<= 1;
        } else {
            close(cur, run);
            (cur, run, wt) = (Some(s), 0, 1);
        }
    }
    close(cur, run);
    sh
}

struct Blk {
    bit: u64,
    end: u64,
    b: CompactSymbols,
    lit: Vec<u64>,
    one: Vec<u64>,
    sh: Shape,
    open: bool,
}

fn same(a: &Runs, b: &Runs) -> bool {
    a.runs == b.runs && a.counts == b.counts && a.len == b.len && a.injective == b.injective
        && a.trusted == b.trusted
}

fn load(data: &[u8], k: Kernels) -> (Vec<Blk>, [u64; 4]) {
    let level = u32::from(data[3] - b'0');
    let (mut v, mut skipped) = (Vec::new(), [0u64; 4]);
    let mut sc = ScanScratch::default();
    for bit in crate::pooled::par_fused::candidates(data, 1).unwrap() {
        let mut br = Bits::at(data, bit);
        let Ok((CompactItem::Block(b), _)) =
            block::read_item_compact_with_scratch(&mut br, level, SymBuf::default(), &mut sc)
        else {
            continue;
        };
        if !takes_runs_compact(&b) || !b.syms.pos256.is_empty() {
            skipped[0] += 1;
            skipped[1] += b.syms.bytes.len() as u64;
            skipped[2] += b.syms.bytes.iter().filter(|&&s| s <= 1).count() as u64;
            continue;
        }
        let mut r = Runs::default();
        let n = front_compact(&b, &mut r, k).unwrap();
        // OpenCells::cap's outright band, the shared census's `open_outright`
        let open = r.runs.len() * 64 >= n
            && r.runs.len() * 100 < n * 21
            && crate::open::sym_open_compact(&b);
        let sh = shape(&b.syms.bytes);
        v.push(Blk { bit, end: br.bit_pos(), lit: r.lit.clone(), one: r.one.clone(), sh, open, b });
    }
    (v, skipped)
}

const ARMS: [&str; 8] = ["A", "S1", "S2", "S3", "H", "N", "HD", "W"];

pub fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[2]).unwrap();
    let level = u32::from(data[3] - b'0');
    let k = Kernels::detect();
    let (blks, skipped) = load(&data, k);
    let opens = blks.iter().filter(|b| b.open).count();
    println!("# {}: {} records-route blocks ({opens} Open); column route {} blocks, {} symbols, {} run digits",
        a[2].rsplit('/').next().unwrap(), blks.len(), skipped[0], skipped[1], skipped[2]);
    if a[1] == "census" {
        for open in [true, false] {
            let mut c = Census::default();
            let (mut syms, mut lits) = (0u64, 0u64);
            for b in blks.iter().filter(|b| b.open == open) {
                let mut sc = ScanScratch::default();
                block::probe_census(&mut Bits::at(&data, b.bit), level, &mut sc, &mut c);
                syms += b.b.syms.bytes.len() as u64;
                lits += b.sh.pairs.len() as u64;
            }
            println!("open={open} symbols={syms} literals={lits} run_digits={} run_tokens={} selector_runs={} lookups={} slow={}",
                syms - lits, c.tokens, c.sel_runs, c.lookups, c.slow);
            println!("  tokens within one lookup={} closed by both literals in it={} lookups holding a run digit={} gshare misses on that={}",
                c.one_lookup, c.closed, c.has_run, c.gshare_miss);
            println!("  {:?}", c.pat);
        }
        return;
    }
    let rounds: usize = a[3].parse().unwrap();
    let (mut sc, mut syms, mut r, mut r2) =
        (ScanScratch::default(), SymBuf::default(), Runs::default(), Runs::default());
    // exactness of every ceiling against the shipped pair, before timing
    for b in &blks {
        front_compact(&b.b, &mut r, k).unwrap();
        r2.lit = b.lit.clone();
        r2.one = b.one.clone();
        unsafe { supplied::front_bitmaps_supplied(&b.b, &b.b.syms.bytes, &mut r2) }.unwrap();
        assert!(same(&r, &r2), "S2");
        unsafe { front_shape(&b.b, b.b.syms.bytes.len(), &b.sh, &mut r2) }.unwrap();
        assert!(same(&r, &r2), "S3");
        let mut br = Bits::at(&data, b.bit);
        let mut s = Null::<false>(0);
        block::probe_read(&mut br, level, &mut s, &mut sc).unwrap();
        assert_eq!((br.bit_pos(), s.0), (b.end, b.b.syms.bytes.len()), "N");
    }
    println!("# ceilings exact on {} blocks", blks.len());
    let mut hot = Shape::default();
    let mut hot_syms: Vec<u8> = Vec::new();
    let mut worker: crate::Scratch<crate::open::OpenCells> = Default::default();
    let mut outbuf: Vec<u8> = Vec::new();
    // [arm][open][round]
    let mut t = vec![[vec![0f64; rounds + 1], vec![0f64; rounds + 1]]; ARMS.len()];
    for round in 0..=rounds {
        for j in 0..ARMS.len() {
            let ai = (j + round) % ARMS.len();
            for b in &blks {
                match ARMS[ai] {
                    "S1" | "S2" => {
                        hot_syms.clear();
                        hot_syms.extend_from_slice(&b.b.syms.bytes);
                        if ARMS[ai] == "S2" {
                            r.lit.clone_from(&b.lit);
                            r.one.clone_from(&b.one);
                        }
                    }
                    "S3" => hot.clone_from(&b.sh),
                    _ => {}
                }
                let mut br = Bits::at(&data, b.bit);
                let t0 = Instant::now();
                match ARMS[ai] {
                    "A" | "H" => {
                        let Ok((CompactItem::Block(x), _)) = block::read_item_compact_with_scratch(
                            &mut br, level, std::mem::take(&mut syms), &mut sc) else { panic!() };
                        if ARMS[ai] == "A" {
                            black_box(front_compact(&x, &mut r, k).unwrap());
                        }
                        syms = x.syms;
                    }
                    "S1" | "S2" => {
                        let mut s = Null::<true>(0);
                        block::probe_read(&mut br, level, &mut s, &mut sc).unwrap();
                        let bytes = black_box(&hot_syms[..]);
                        let n = if ARMS[ai] == "S1" {
                            unsafe { front_avx2_u8(&b.b, bytes, &mut r) }
                        } else {
                            unsafe { supplied::front_bitmaps_supplied(&b.b, bytes, &mut r) }
                        };
                        black_box(n.unwrap());
                    }
                    "S3" => {
                        let mut s = Null::<false>(0);
                        block::probe_read(&mut br, level, &mut s, &mut sc).unwrap();
                        let n = unsafe { front_shape(&b.b, b.b.syms.bytes.len(), black_box(&hot), &mut r) };
                        black_box(n.unwrap());
                    }
                    "N" => {
                        let mut s = Null::<false>(0);
                        block::probe_read(&mut br, level, &mut s, &mut sc).unwrap();
                    }
                    "HD" => {
                        black_box(block::probe_header(&mut br, level, &mut sc));
                    }
                    _ => {
                        let Ok((CompactItem::Block(mut x), _)) = block::read_item_compact_with_scratch(
                            &mut br, level, std::mem::take(&mut syms), &mut sc) else { panic!() };
                        let give = std::mem::take(&mut outbuf);
                        outbuf = crate::decode_owned(&mut x, k, &mut worker, |_, s| {
                            syms = s;
                            give
                        }).unwrap();
                    }
                }
                t[ai][usize::from(b.open)][round] += t0.elapsed().as_nanos() as f64 / 1e6;
                black_box(br.bit_pos());
            }
        }
    }
    let med = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    println!("route\tarm\tmedian_ms\tpaired_vs_A\tmin\tmax\tsaving_vs_A_as_%_of_W");
    for o in [1usize, 0] {
        for ai in 0..ARMS.len() {
            let v = &t[ai][o][1..];
            let q: Vec<f64> = v.iter().zip(&t[0][o][1..]).map(|(x, y)| x / y).collect();
            let s: Vec<f64> = (1..=rounds).map(|i| 100. * (t[0][o][i] - t[ai][o][i]) / t[7][o][i]).collect();
            println!("{}\t{}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{:.2}",
                ["nonopen", "open"][o], ARMS[ai], med(v.to_vec()), med(q.clone()),
                q.iter().cloned().fold(f64::MAX, f64::min), q.iter().cloned().fold(0., f64::max), med(s));
        }
    }
}
