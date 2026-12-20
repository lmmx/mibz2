//! Real-context falsifier `k_l05_r`: apples-to-apples AVX2 `FlatQ16 + Wire` (matching shipped
//! `src/open/flatq.rs`) vs packed-cursor AVX2 `L05-R` DirectBandScatter on all 233 Open Wikidata
//! blocks (`edges[0..m]` verified bit-for-bit identical BEFORE timing).

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::path::Path;
use std::time::Instant;

const LIMIT: u32 = 16;

#[derive(Clone, Copy)]
struct BandInfo {
    dst: u32,
    span: u32,
    code: u32,
}

#[derive(Clone)]
struct BlockL05 {
    m: usize,
    bits: u32,
    thin_cnt: [u32; 256],
    thin_runs: Vec<u16>,
    band_starts: [usize; 257],
    bands: Vec<BandInfo>,
}

fn load_open_ids(path: &Path) -> Vec<bool> {
    let txt = std::fs::read_to_string(path).expect("read block-costs.tsv");
    let mut out = vec![false; 431];
    for (i, line) in txt.lines().enumerate() {
        if i == 0 || line.trim().is_empty() {
            continue;
        }
        let c: Vec<&str> = line.split('\t').collect();
        if c[1] == "1" {
            out[c[0].parse::<usize>().unwrap()] = true;
        }
    }
    out
}

fn build_block_l05(l: &[u8], counts: &[u32; 256], p: u32) -> BlockL05 {
    let n = l.len();
    let mut first = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        first[c] = acc;
        acc += counts[c];
    }
    let mut thin_runs = Vec::new();
    let mut thin_cnt = [0u32; 256];
    let mut is_kept = vec![true; n];
    let mut i = 0usize;
    let mut m = 0usize;
    while i < n {
        let c = l[i];
        let mut j = i + 1;
        while j < n && l[j] == c {
            j += 1;
        }
        let w = (j - i) as u32;
        if w <= LIMIT {
            thin_runs.push(((c as u16) << 8) | (w as u16));
            thin_cnt[c as usize] += w;
            m += w as usize;
        } else if p >= i as u32 && p < j as u32 {
            for q in i..j {
                if q as u32 != p {
                    is_kept[q] = false;
                }
            }
            thin_runs.push(((c as u16) << 8) | 1);
            thin_cnt[c as usize] += 1;
            m += 1;
        } else {
            for q in i..j {
                is_kept[q] = false;
            }
        }
        i = j;
    }

    let mut next_occ = first;
    let mut psi = vec![0u32; n];
    for pos in 0..n {
        let c = l[pos] as usize;
        psi[next_occ[c] as usize] = pos as u32;
        next_occ[c] += 1;
    }
    let mut kept_rank = vec![u32::MAX; n];
    let mut kept_to_n = Vec::with_capacity(m);
    let mut rk = 0u32;
    for pos in 0..n {
        if is_kept[pos] {
            kept_rank[pos] = rk;
            kept_to_n.push(pos as u32);
            rk += 1;
        }
    }
    let bits = (32 - (m.max(2) - 1).leading_zeros()).max(1);
    let mut byte_bands: Vec<Vec<BandInfo>> = vec![Vec::new(); 256];
    let mut cur_word = Vec::with_capacity(128);
    for x in 0..m {
        cur_word.clear();
        let mut cur = psi[kept_to_n[x] as usize] as usize;
        while !is_kept[cur] {
            cur_word.push(l[cur]);
            cur = psi[cur] as usize;
        }
        let b = l[cur];
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for &ch in &cur_word {
            h ^= ch as u64;
            h = h.wrapping_mul(0x1000_0000_01b3);
        }
        byte_bands[b as usize].push(BandInfo {
            dst: x as u32,
            span: kept_rank[cur],
            code: (h as u32) & 0x3FF,
        });
    }
    let mut band_starts = [0usize; 257];
    let mut bands = Vec::new();
    for b in 0..256 {
        band_starts[b] = bands.len();
        let list = &mut byte_bands[b];
        if list.is_empty() {
            continue;
        }
        list.sort_unstable_by_key(|e| e.span);
        let mut cur_dst = list[0].dst;
        let mut cur_span = 1u32;
        let mut cur_code = list[0].code;
        for e in &list[1..] {
            if e.dst == cur_dst + cur_span && e.code == cur_code {
                cur_span += 1;
            } else {
                bands.push(BandInfo {
                    dst: cur_dst,
                    span: cur_span,
                    code: cur_code,
                });
                cur_dst = e.dst;
                cur_span = 1;
                cur_code = e.code;
            }
        }
        bands.push(BandInfo {
            dst: cur_dst,
            span: cur_span,
            code: cur_code,
        });
    }
    band_starts[256] = bands.len();
    BlockL05 {
        m,
        bits,
        thin_cnt,
        thin_runs,
        band_starts,
        bands,
    }
}

/// Arm 0: Shipped-style AVX2 `FlatQ16 + Wire` (`_mm256_storeu_si256` zero-branch Pass 1 +
/// `fill_fwd_u16_avx2` contiguous wiring matching `src/open/flatq.rs`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn arm0_flatq16_avx2(blk: &BlockL05, qbuf: &mut [u16], edges: &mut [u32]) {
    use std::arch::x86_64::*;
    let mut bases = [0u32; 256];
    let mut cur = [0u32; 256];
    let mut acc = 0u32;
    for a in 0..256 {
        bases[a] = acc;
        cur[a] = acc;
        if blk.thin_cnt[a] > 0 {
            acc += blk.thin_cnt[a] + 16;
        }
    }
    let iota = _mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let mut ep_pos = [[u32::MAX; 16]; 256];
    let mut ep_count = 0usize;
    let mut next_ep = 65536u32;
    let mut m = 0u32;
    let qp = qbuf.as_mut_ptr();
    let recs = &blk.thin_runs;
    let total = recs.len();
    let mut i = 0usize;
    while i < total {
        let safe = ((next_ep - m) / LIMIT) as usize;
        if safe >= 16 {
            let end = (i + safe).min(total);
            while i < end {
                let rec = *recs.get_unchecked(i);
                let w = u32::from(rec & 0xFF);
                let a = usize::from(rec >> 8);
                let c = *cur.get_unchecked(a);
                let v = _mm256_add_epi16(_mm256_set1_epi16(m as i16), iota);
                _mm256_storeu_si256(qp.add(c as usize) as *mut __m256i, v);
                *cur.get_unchecked_mut(a) = c + w;
                m += w;
                i += 1;
            }
        } else {
            let rec = *recs.get_unchecked(i);
            let w = u32::from(rec & 0xFF);
            let a = usize::from(rec >> 8);
            let c = *cur.get_unchecked(a);
            if m + w < next_ep {
                let v = _mm256_add_epi16(_mm256_set1_epi16(m as i16), iota);
                _mm256_storeu_si256(qp.add(c as usize) as *mut __m256i, v);
                *cur.get_unchecked_mut(a) = c + w;
                m += w;
            } else {
                for d in 0..w {
                    if m == next_ep {
                        for b in 0..256 {
                            ep_pos[b][ep_count] = cur[b];
                        }
                        ep_count += 1;
                        next_ep += 65536;
                    }
                    *qp.add((c + d) as usize) = m as u16;
                    *cur.get_unchecked_mut(a) += 1;
                    m += 1;
                }
            }
            i += 1;
        }
    }

    // Contiguous AVX2 wiring (`fill_fwd_u16_avx2`)
    let bits = blk.bits;
    let ep = edges.as_mut_ptr();
    for a in 0..256 {
        let st = blk.band_starts[a];
        let en = blk.band_starts[a + 1];
        if st == en {
            continue;
        }
        let mut q = bases[a] as usize;
        let mut ep_i = 0usize;
        let mut ep_hi = 0u32;
        let mut next_a_ep = if ep_i < ep_count {
            ep_pos[a][ep_i] as usize
        } else {
            usize::MAX
        };
        for bi in st..en {
            let bd = *blk.bands.get_unchecked(bi);
            let pack = (bd.code << bits) | ep_hi;
            let dst = bd.dst as usize;
            let span = bd.span as usize;
            if q + span <= next_a_ep {
                fill_fwd_avx2(ep.add(dst), qp.add(q), span, pack);
                q += span;
            } else {
                let mut rem = span;
                let mut d = dst;
                while rem > 0 {
                    while q >= next_a_ep {
                        ep_i += 1;
                        ep_hi = (ep_i as u32) << 16;
                        next_a_ep = if ep_i < ep_count {
                            ep_pos[a][ep_i] as usize
                        } else {
                            usize::MAX
                        };
                    }
                    let take = rem.min(next_a_ep - q);
                    fill_fwd_avx2(ep.add(d), qp.add(q), take, (bd.code << bits) | ep_hi);
                    q += take;
                    d += take;
                    rem -= take;
                }
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn fill_fwd_avx2(dp: *mut u32, sp: *const u16, n: usize, hi: u32) {
    use std::arch::x86_64::*;
    if n >= 8 {
        let vhi = _mm256_set1_epi32(hi as i32);
        let mut i = 0usize;
        let lim = n - 8;
        while i < lim {
            let v16 = _mm_loadu_si128(sp.add(i) as *const __m128i);
            let v32 = _mm256_or_si256(_mm256_cvtepu16_epi32(v16), vhi);
            _mm256_storeu_si256(dp.add(i) as *mut __m256i, v32);
            i += 8;
        }
        let v16 = _mm_loadu_si128(sp.add(lim) as *const __m128i);
        let v32 = _mm256_or_si256(_mm256_cvtepu16_epi32(v16), vhi);
        _mm256_storeu_si256(dp.add(lim) as *mut __m256i, v32);
    } else if n >= 4 {
        let vhi = _mm_set1_epi32(hi as i32);
        let v0 = _mm_or_si128(_mm_cvtepu16_epi32(_mm_loadl_epi64(sp as *const __m128i)), vhi);
        _mm_storeu_si128(dp as *mut __m128i, v0);
        let tail = n - 4;
        let v1 = _mm_or_si128(_mm_cvtepu16_epi32(_mm_loadl_epi64(sp.add(tail) as *const __m128i)), vhi);
        _mm_storeu_si128(dp.add(tail) as *mut __m128i, v1);
    } else {
        for i in 0..n {
            *dp.add(i) = hi | u32::from(*sp.add(i));
        }
    }
}

/// Arm 1: `L05-R` packed 16-byte cursor (4 KiB table) + unchecked `edges` + AVX2/u64/u32 exact stores
/// (NO queue writes/reads, NO ep_pos table, NO Wire pass!).
#[repr(C)]
#[derive(Clone, Copy)]
struct PackedCursor {
    /// dst in bits 0..19, remaining band span in bits 20..39, next_band idx in bits 40..63
    meta: u64,
    pack: u32,
    _pad: u32,
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn arm1_l05r_avx2(blk: &BlockL05, cursors: &mut [PackedCursor; 256], edges: &mut [u32]) {
    use std::arch::x86_64::*;
    let bits = blk.bits;
    let bands = &blk.bands;
    let bp = bands.as_ptr();
    for a in 0..256 {
        let st = blk.band_starts[a];
        if st < blk.band_starts[a + 1] {
            let b0 = *bp.add(st);
            cursors[a] = PackedCursor {
                meta: (b0.dst as u64) | ((b0.span as u64) << 20) | (((st + 1) as u64) << 40),
                pack: b0.code << bits,
                _pad: 0,
            };
        }
    }
    let iota4 = _mm_setr_epi32(0, 1, 2, 3);
    let iota8 = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
    let ep = edges.as_mut_ptr();
    let mut m = 0u32;
    for &rec in &blk.thin_runs {
        let a = usize::from(rec >> 8);
        let w = u32::from(rec & 0xFF);
        let cur = cursors.get_unchecked_mut(a);
        let meta = cur.meta;
        let dst = (meta & 0xF_FFFF) as usize;
        let rem = ((meta >> 20) & 0xF_FFFF) as u32;
        let pack = cur.pack;
        if w <= rem {
            let p = ep.add(dst);
            match w {
                1 => *p = pack | m,
                2 => {
                    let lo = u64::from(pack | m);
                    let hi = u64::from(pack | (m + 1));
                    (p as *mut u64).write_unaligned(lo | (hi << 32));
                }
                3..=4 => {
                    let base = _mm_set1_epi32((pack | m) as i32);
                    let v = _mm_add_epi32(base, iota4);
                    if w == 4 {
                        _mm_storeu_si128(p as *mut __m128i, v);
                    } else {
                        _mm_storel_epi64(p as *mut __m128i, v);
                        *p.add(2) = pack | (m + 2);
                    }
                }
                5..=8 => {
                    let base = _mm256_set1_epi32((pack | m) as i32);
                    let v = _mm256_add_epi32(base, iota8);
                    if w == 8 {
                        _mm256_storeu_si256(p as *mut __m256i, v);
                    } else {
                        let v0 = _mm256_castsi256_si128(v);
                        _mm_storeu_si128(p as *mut __m128i, v0);
                        let tail = w - 4;
                        let base_t = _mm_set1_epi32((pack | (m + tail)) as i32);
                        let vt = _mm_add_epi32(base_t, iota4);
                        _mm_storeu_si128(p.add(tail as usize) as *mut __m128i, vt);
                    }
                }
                _ => {
                    // w in 9..=16: two overlapping 8-lane AVX2 stores strictly inside [dst, dst+w)!
                    let v0 = _mm256_add_epi32(_mm256_set1_epi32((pack | m) as i32), iota8);
                    _mm256_storeu_si256(p as *mut __m256i, v0);
                    let tail = (w - 8) as usize;
                    let v1 = _mm256_add_epi32(_mm256_set1_epi32((pack | (m + tail as u32)) as i32), iota8);
                    _mm256_storeu_si256(p.add(tail) as *mut __m256i, v1);
                }
            }
            let nrem = rem - w;
            if nrem != 0 {
                cur.meta = (dst as u64 + w as u64) | ((nrem as u64) << 20) | (meta & !0xFF_FFFF_FFFFu64);
            } else {
                let nb = (meta >> 40) as usize;
                if nb < *blk.band_starts.get_unchecked(a + 1) {
                    let bn = *bp.add(nb);
                    cur.meta = (bn.dst as u64) | ((bn.span as u64) << 20) | (((nb + 1) as u64) << 40);
                    cur.pack = bn.code << bits;
                } else {
                    cur.meta = meta & !0xFF_FFFF_FFFFu64;
                }
            }
        } else {
            let mut left = w;
            let mut off = 0u32;
            let mut cmeta = meta;
            let mut cpack = pack;
            let bend = *blk.band_starts.get_unchecked(a + 1);
            while left > 0 {
                let cdst = (cmeta & 0xF_FFFF) as usize;
                let crem = ((cmeta >> 20) & 0xF_FFFF) as u32;
                let take = left.min(crem);
                let p = ep.add(cdst);
                for d in 0..take {
                    *p.add(d as usize) = cpack | (m + off + d);
                }
                let nrem = crem - take;
                off += take;
                left -= take;
                if nrem != 0 {
                    cmeta = (cdst as u64 + take as u64) | ((nrem as u64) << 20) | (cmeta & !0xFF_FFFF_FFFFu64);
                } else {
                    let nb = (cmeta >> 40) as usize;
                    if nb < bend {
                        let bn = *bp.add(nb);
                        cmeta = (bn.dst as u64) | ((bn.span as u64) << 20) | (((nb + 1) as u64) << 40);
                        cpack = bn.code << bits;
                    }
                }
            }
            cur.meta = cmeta;
            cur.pack = cpack;
        }
        m += w;
    }
}

fn main() {
    #[cfg(not(target_arch = "x86_64"))]
    { println!("x86_64 only"); return; }
    #[cfg(target_arch = "x86_64")]
    {
        let data = std::fs::read("corpora/wikidata.bz2").expect("read wikidata.bz2");
        let is_open = load_open_ids(Path::new("research/cost-map/results/block-costs.tsv"));
        let k = Kernels::detect();
        assert!(k.avx2(), "requires AVX2");
        let mut sc = Scanner::new(SliceSource(&data));
        let mut syms = Vec::new();
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let mut idx = 0usize;
        let mut blocks = Vec::with_capacity(233);
        while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
            let is_o = idx < is_open.len() && is_open[idx];
            mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            syms = b.syms;
            if is_o {
                blocks.push(build_block_l05(&ll, &counts, b.orig_ptr));
            }
            idx += 1;
        }
        let max_m = blocks.iter().map(|b| b.m).max().unwrap();
        let mut qbuf = vec![0u16; 1024 * 1024];
        let mut e0 = vec![0u32; max_m];
        let mut e1 = vec![0u32; max_m];
        let mut cursors = [PackedCursor { meta: 0, pack: 0, _pad: 0 }; 256];

        for (bi, blk) in blocks.iter().enumerate() {
            unsafe {
                arm0_flatq16_avx2(blk, &mut qbuf, &mut e0[..blk.m]);
                arm1_l05r_avx2(blk, &mut cursors, &mut e1[..blk.m]);
            }
            assert_eq!(&e0[..blk.m], &e1[..blk.m], "mismatch on block {bi}");
        }
        println!("EXACTNESS OK: 233/233 blocks bit-for-bit identical edges[0..m]");

        let mut t0_v = Vec::new();
        let mut t1_v = Vec::new();
        for r in 0..15 {
            let order = if r % 2 == 0 { [0, 1] } else { [1, 0] };
            for arm in order {
                let ts = Instant::now();
                let mut chk = 0u64;
                for blk in &blocks {
                    unsafe {
                        if arm == 0 {
                            arm0_flatq16_avx2(blk, &mut qbuf, &mut e0[..blk.m]);
                            chk = chk.wrapping_add(e0[0] as u64);
                        } else {
                            arm1_l05r_avx2(blk, &mut cursors, &mut e1[..blk.m]);
                            chk = chk.wrapping_add(e1[0] as u64);
                        }
                    }
                }
                std::hint::black_box(chk);
                let ms = ts.elapsed().as_secs_f64() * 1000.0;
                if arm == 0 { t0_v.push(ms); } else { t1_v.push(ms); }
            }
        }
        t0_v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        t1_v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let runs: f64 = blocks.iter().map(|b| b.thin_runs.len() as f64).sum();
        let m_tot: f64 = blocks.iter().map(|b| b.m as f64).sum();
        println!("k_l05_r Arm 0 FlatQ16+Wire AVX2 : med={:.2} ms [min={:.2}, max={:.2}] ({:.3} ns/run, {:.3} ns/row)",
            t0_v[7], t0_v[0], t0_v[14], t0_v[7] * 1e6 / runs, t0_v[7] * 1e6 / m_tot);
        println!("k_l05_r Arm 1 L05-R Direct AVX2 : med={:.2} ms [min={:.2}, max={:.2}] ({:.3} ns/run, {:.3} ns/row) ({:.3}x vs FlatQ16 AVX2)",
            t1_v[7], t1_v[0], t1_v[14], t1_v[7] * 1e6 / runs, t1_v[7] * 1e6 / m_tot, t1_v[7] / t0_v[7]);
    }
}
