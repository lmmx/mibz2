//! Attempt 2 (claim `big-leap`): Cross-stage two-block overlap on one core.
//!
//! Overlaps Block A's `chase_or_walk` (8 scalar lanes, 55-60% Backend Bound on i9, IPC 1.21-1.27)
//! with Block B's `spell` (T5 2x in-loop LONG + AVX2 32B/64B copy) inside the same inner step loop,
//! plus 10-lane and 12-lane scalar chase controls across all 233 Open Wikidata blocks (L2-cold cycling).

use std::env;
use std::fs::File;
use std::io::{BufReader, Read};
use std::time::Instant;

const N: usize = 96;
const QUANTUM: usize = 32;
const PAGE_CODES: usize = 256;
const U16_PAGE_BYTES: usize = PAGE_CODES * 2;
const NONE_PAGE: u16 = u16::MAX;
const INLINE: usize = 16;
const LONG: u8 = 0xFF;

struct OpenBlock {
    links: Vec<u32>,
    root: u32,
    bits: u32,
    stop: u32,
    n: usize,
    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
}

struct ChasedPages {
    path: [usize; N],
    seg_head: [u16; N],
    seg_tail: [u16; N],
    seg_tail_len: [u16; N],
    next_page: Vec<u16>,
    page_buf: Vec<u8>, // flat pages indexed by page_id * U16_PAGE_BYTES
    num_pages: usize,
}

fn read_u64(r: &mut impl Read) -> Option<u64> {
    let mut b = [0u8; 8];
    match r.read_exact(&mut b) {
        Ok(()) => Some(u64::from_le_bytes(b)),
        Err(_) => None,
    }
}

fn read_u32(r: &mut impl Read) -> u32 {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).unwrap();
    u32::from_le_bytes(b)
}

fn load_blocks(path: &str) -> Vec<OpenBlock> {
    let f = File::open(path).expect("open capture file");
    let mut r = BufReader::new(f);
    let mut blocks = Vec::new();
    while let Some(links_len) = read_u64(&mut r) {
        let root = read_u32(&mut r);
        let bits = read_u32(&mut r);
        let stop = read_u32(&mut r);
        let n = read_u64(&mut r).unwrap() as usize;
        let slots_len = read_u64(&mut r).unwrap() as usize;
        let widths_len = read_u64(&mut r).unwrap() as usize;
        let long_len = read_u64(&mut r).unwrap() as usize;

        let mut links = vec![0u32; links_len as usize];
        let mut raw_links = vec![0u8; links_len as usize * 4];
        r.read_exact(&mut raw_links).unwrap();
        for (dst, ch) in links.iter_mut().zip(raw_links.chunks_exact(4)) {
            *dst = u32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]);
        }

        let mut slots = vec![[0u8; INLINE]; slots_len];
        let mut raw_slots = vec![0u8; slots_len * INLINE];
        r.read_exact(&mut raw_slots).unwrap();
        for (dst, ch) in slots.iter_mut().zip(raw_slots.chunks_exact(INLINE)) {
            dst.copy_from_slice(ch);
        }

        let mut widths = vec![0u8; widths_len];
        r.read_exact(&mut widths).unwrap();
        let mut long = vec![0u8; long_len];
        r.read_exact(&mut long).unwrap();

        blocks.push(OpenBlock {
            links,
            root,
            bits,
            stop,
            n,
            slots,
            widths,
            long,
        });
    }
    blocks
}

#[inline(always)]
fn trace_cycle(follower: &[usize; N]) -> Option<[usize; N]> {
    let mut path = [0usize; N];
    let mut visited = [false; N];
    let mut part = 0usize;
    for x in &mut path {
        if *visited.get(part)? {
            return None;
        }
        visited[part] = true;
        *x = part;
        part = follower[part];
    }
    (part == 0).then_some(path)
}

#[inline(always)]
unsafe fn long_word_unchecked(slot: *const [u8; INLINE], long: *const u8) -> (*const u8, usize) {
    let p = slot as *const u32;
    let start = u32::from_le(p.read_unaligned()) as usize;
    let end = u32::from_le(p.add(1).read_unaligned()) as usize;
    (long.add(start), end - start)
}

#[cold]
#[inline(never)]
unsafe fn copy_small_cold(dst: *mut u8, src: *const u8, len: usize) {
    std::ptr::copy_nonoverlapping(src, dst, len);
}

#[target_feature(enable = "avx2")]
#[inline]
unsafe fn copy_long_avx2_inline(dst: *mut u8, src: *const u8, len: usize) {
    use std::arch::x86_64::*;
    if len >= 32 {
        let mut i = 0usize;
        while i + 64 <= len {
            let v0 = _mm256_loadu_si256(src.add(i) as *const __m256i);
            let v1 = _mm256_loadu_si256(src.add(i + 32) as *const __m256i);
            _mm256_storeu_si256(dst.add(i) as *mut __m256i, v0);
            _mm256_storeu_si256(dst.add(i + 32) as *mut __m256i, v1);
            i += 64;
        }
        if i + 32 <= len {
            let v0 = _mm256_loadu_si256(src.add(i) as *const __m256i);
            _mm256_storeu_si256(dst.add(i) as *mut __m256i, v0);
        }
        let vtail = _mm256_loadu_si256(src.add(len - 32) as *const __m256i);
        _mm256_storeu_si256(dst.add(len - 32) as *mut __m256i, vtail);
    } else if len >= 16 {
        let v0 = _mm_loadu_si128(src as *const __m128i);
        let v1 = _mm_loadu_si128(src.add(len - 16) as *const __m128i);
        _mm_storeu_si128(dst as *mut __m128i, v0);
        _mm_storeu_si128(dst.add(len - 16) as *mut __m128i, v1);
    } else {
        copy_small_cold(dst, src, len);
    }
}

/// Flatten chased pages into a contiguous u16 code stream for Block B spelling.
fn flatten_pages(cp: &ChasedPages) -> Vec<u8> {
    let mut flat = Vec::with_capacity(cp.num_pages * U16_PAGE_BYTES);
    for &seg in &cp.path {
        let mut p = cp.seg_head[seg];
        while p != NONE_PAGE {
            let cnt = if p == cp.seg_tail[seg] {
                usize::from(cp.seg_tail_len[seg])
            } else {
                PAGE_CODES
            };
            let base = usize::from(p) * U16_PAGE_BYTES;
            flat.extend_from_slice(&cp.page_buf[base..base + cnt * 2]);
            p = cp.next_page[usize::from(p)];
        }
    }
    flat
}

#[inline(never)]
unsafe fn chase_scalar<const LANES: usize>(
    links: &mut [u32],
    root: u32,
    bits: u32,
    stop: u32,
    page_buf: &mut Vec<u8>,
    next_page: &mut Vec<u16>,
) -> ChasedPages {
    let m = links.len();
    let mask = (1u32 << bits) - 1;
    let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
    let initial: [u32; N] = std::array::from_fn(|i| {
        let a = at[i];
        std::mem::replace(&mut links[a], (stop << bits) | a as u32)
    });

    let max_pages = m / PAGE_CODES + N + 2;
    if page_buf.len() < max_pages * U16_PAGE_BYTES {
        page_buf.resize(max_pages * U16_PAGE_BYTES, 0);
    }
    next_page.clear();
    let mut seg_head = [NONE_PAGE; N];
    let mut seg_tail = [NONE_PAGE; N];
    let mut seg_tail_len = [0u16; N];
    let mut follower = [N; N];
    let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
    let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
    let mut batch = [[0u16; QUANTUM]; LANES];
    let mut next = LANES;
    let mut complete = 0;
    let mut num_pages = 0usize;
    let links_ptr = links.as_ptr();

    while complete < N {
        #[allow(clippy::needless_range_loop)]
        for step in 0..QUANTUM {
            for lane in 0..LANES {
                let x = state[lane];
                batch[lane][step] = (x >> bits) as u16;
                let idx = (x & mask) as usize;
                state[lane] = *links_ptr.add(idx);
            }
        }
        for lane in 0..LANES {
            let part = owner[lane];
            if part == N {
                continue;
            }
            let done = (state[lane] >> bits) == stop;
            let len = if done {
                batch[lane]
                    .iter()
                    .position(|&x| x == stop as u16)
                    .unwrap_or(QUANTUM)
            } else {
                QUANTUM
            };
            let mut tpage = seg_tail[part];
            let mut tlen = usize::from(seg_tail_len[part]);
            if tpage == NONE_PAGE || tlen == PAGE_CODES {
                let p = num_pages as u16;
                num_pages += 1;
                next_page.push(NONE_PAGE);
                if tpage == NONE_PAGE {
                    seg_head[part] = p;
                } else {
                    next_page[usize::from(tpage)] = p;
                }
                seg_tail[part] = p;
                tpage = p;
                tlen = 0;
            }
            let base = usize::from(tpage) * U16_PAGE_BYTES + tlen * 2;
            std::ptr::copy_nonoverlapping(
                batch[lane].as_ptr() as *const u8,
                page_buf.as_mut_ptr().add(base),
                len * 2,
            );
            seg_tail_len[part] = (tlen + len) as u16;

            if done {
                let x = (state[lane] & mask) as usize;
                let offset = (x + m - root as usize) % m;
                let id = (offset * N).div_ceil(m);
                follower[part] = id;
                complete += 1;
                if next < N {
                    owner[lane] = next;
                    state[lane] = initial[next];
                    next += 1;
                } else {
                    owner[lane] = N;
                }
            }
        }
    }

    for (a, e) in at.into_iter().zip(initial) {
        links[a] = e;
    }
    let path = trace_cycle(&follower).expect("valid cycle");
    ChasedPages {
        path,
        seg_head,
        seg_tail,
        seg_tail_len,
        next_page: next_page.clone(),
        page_buf: Vec::new(), // not cloned in timed path
        num_pages,
    }
}

#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn spell_t5_avx2(
    codes: &[u8],
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    out: &mut [u8],
    n: usize,
) -> usize {
    let mut p_cur = codes.as_ptr();
    let p_end = p_cur.add(codes.len());
    let pair_end = p_cur.add(codes.len().saturating_sub(3));
    let out_base = out.as_mut_ptr();
    let mut dst = out_base;
    let s_ptr = slots.as_ptr();
    let w_ptr = widths.as_ptr();
    let l_ptr = long.as_ptr();

    while p_cur < pair_end {
        let pair = u32::from_le((p_cur as *const u32).read_unaligned());
        let w0 = (pair & 0xFFFF) as usize;
        let w1 = (pair >> 16) as usize;
        let l0 = *w_ptr.add(w0);
        let l1 = *w_ptr.add(w1);
        if ((l0 | l1) & 0x80) == 0 {
            std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
            dst = dst.add(usize::from(l0));
            std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst, INLINE);
            dst = dst.add(usize::from(l1));
            p_cur = p_cur.add(4);
            continue;
        }
        let w = if l0 != LONG {
            std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
            dst = dst.add(usize::from(l0));
            p_cur = p_cur.add(2);
            w1
        } else {
            w0
        };
        let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
        let ld = dst.offset_from(out_base) as usize;
        let end = (ld + blen).min(n);
        copy_long_avx2_inline(dst, src, end - ld);
        dst = out_base.add(end);
        p_cur = p_cur.add(2);
        if end >= n {
            return n;
        }
    }
    if p_cur < p_end {
        let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
        let len = *w_ptr.add(w);
        if len == LONG {
            let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
            let ld = dst.offset_from(out_base) as usize;
            let end = (ld + blen).min(n);
            copy_long_avx2_inline(dst, src, end - ld);
            dst = out_base.add(end);
        } else {
            std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
            dst = dst.add(usize::from(len));
        }
    }
    (dst.offset_from(out_base) as usize).min(n)
}

/// Interleaved `chase(Block A)` + `spell(Block B)` inside the same step loop.
/// `PAIRS_PER_STEP` pairs of Block B codes are spelled after each chase step's `LANES` loads.
#[target_feature(enable = "avx2")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn overlap_chase_spell_avx2<const LANES: usize, const PAIRS_PER_STEP: usize>(
    links: &mut [u32],
    root: u32,
    bits: u32,
    stop: u32,
    page_buf: &mut Vec<u8>,
    next_page: &mut Vec<u16>,
    b_codes: &[u8],
    b_slots: &[[u8; INLINE]],
    b_widths: &[u8],
    b_long: &[u8],
    b_out: &mut [u8],
    b_n: usize,
) -> (usize, usize) {
    let m = links.len();
    let mask = (1u32 << bits) - 1;
    let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
    let initial: [u32; N] = std::array::from_fn(|i| {
        let a = at[i];
        std::mem::replace(&mut links[a], (stop << bits) | a as u32)
    });

    let max_pages = m / PAGE_CODES + N + 2;
    if page_buf.len() < max_pages * U16_PAGE_BYTES {
        page_buf.resize(max_pages * U16_PAGE_BYTES, 0);
    }
    next_page.clear();
    let mut seg_head = [NONE_PAGE; N];
    let mut seg_tail = [NONE_PAGE; N];
    let mut seg_tail_len = [0u16; N];
    let mut follower = [N; N];
    let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
    let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
    let mut batch = [[0u16; QUANTUM]; LANES];
    let mut next = LANES;
    let mut complete = 0;
    let mut num_pages = 0usize;
    let links_ptr = links.as_ptr();

    // Block B spell state
    let mut p_cur = b_codes.as_ptr();
    let p_end = p_cur.add(b_codes.len());
    let pair_end = p_cur.add(b_codes.len().saturating_sub(3));
    let out_base = b_out.as_mut_ptr();
    let mut dst = out_base;
    let s_ptr = b_slots.as_ptr();
    let w_ptr = b_widths.as_ptr();
    let l_ptr = b_long.as_ptr();
    let mut b_done = false;

    while complete < N {
        #[allow(clippy::needless_range_loop)]
        for step in 0..QUANTUM {
            // Issue LANES independent pointer-chase loads for Block A
            for lane in 0..LANES {
                let x = state[lane];
                batch[lane][step] = (x >> bits) as u16;
                let idx = (x & mask) as usize;
                state[lane] = *links_ptr.add(idx);
            }
            // In the latency shadow of Block A's loads, spell PAIRS_PER_STEP pairs of Block B
            if !b_done {
                for _ in 0..PAIRS_PER_STEP {
                    if p_cur >= pair_end {
                        break;
                    }
                    let pair = u32::from_le((p_cur as *const u32).read_unaligned());
                    let w0 = (pair & 0xFFFF) as usize;
                    let w1 = (pair >> 16) as usize;
                    let l0 = *w_ptr.add(w0);
                    let l1 = *w_ptr.add(w1);
                    if ((l0 | l1) & 0x80) == 0 {
                        std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
                        dst = dst.add(usize::from(l0));
                        std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst, INLINE);
                        dst = dst.add(usize::from(l1));
                        p_cur = p_cur.add(4);
                    } else {
                        let w = if l0 != LONG {
                            std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
                            dst = dst.add(usize::from(l0));
                            p_cur = p_cur.add(2);
                            w1
                        } else {
                            w0
                        };
                        let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                        let ld = dst.offset_from(out_base) as usize;
                        let end = (ld + blen).min(b_n);
                        copy_long_avx2_inline(dst, src, end - ld);
                        dst = out_base.add(end);
                        p_cur = p_cur.add(2);
                        if end >= b_n {
                            b_done = true;
                            break;
                        }
                    }
                }
            }
        }
        for lane in 0..LANES {
            let part = owner[lane];
            if part == N {
                continue;
            }
            let done = (state[lane] >> bits) == stop;
            let len = if done {
                batch[lane]
                    .iter()
                    .position(|&x| x == stop as u16)
                    .unwrap_or(QUANTUM)
            } else {
                QUANTUM
            };
            let mut tpage = seg_tail[part];
            let mut tlen = usize::from(seg_tail_len[part]);
            if tpage == NONE_PAGE || tlen == PAGE_CODES {
                let p = num_pages as u16;
                num_pages += 1;
                next_page.push(NONE_PAGE);
                if tpage == NONE_PAGE {
                    seg_head[part] = p;
                } else {
                    next_page[usize::from(tpage)] = p;
                }
                seg_tail[part] = p;
                tpage = p;
                tlen = 0;
            }
            let base = usize::from(tpage) * U16_PAGE_BYTES + tlen * 2;
            std::ptr::copy_nonoverlapping(
                batch[lane].as_ptr() as *const u8,
                page_buf.as_mut_ptr().add(base),
                len * 2,
            );
            seg_tail_len[part] = (tlen + len) as u16;

            if done {
                let x = (state[lane] & mask) as usize;
                let offset = (x + m - root as usize) % m;
                let id = (offset * N).div_ceil(m);
                follower[part] = id;
                complete += 1;
                if next < N {
                    owner[lane] = next;
                    state[lane] = initial[next];
                    next += 1;
                } else {
                    owner[lane] = N;
                }
            }
        }
    }

    for (a, e) in at.into_iter().zip(initial) {
        links[a] = e;
    }
    let _path = trace_cycle(&follower).expect("valid cycle");

    // Drain any remaining Block B codes
    if !b_done {
        while p_cur < pair_end {
            let pair = u32::from_le((p_cur as *const u32).read_unaligned());
            let w0 = (pair & 0xFFFF) as usize;
            let w1 = (pair >> 16) as usize;
            let l0 = *w_ptr.add(w0);
            let l1 = *w_ptr.add(w1);
            if ((l0 | l1) & 0x80) == 0 {
                std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l0));
                std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l1));
                p_cur = p_cur.add(4);
                continue;
            }
            let w = if l0 != LONG {
                std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l0));
                p_cur = p_cur.add(2);
                w1
            } else {
                w0
            };
            let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
            let ld = dst.offset_from(out_base) as usize;
            let end = (ld + blen).min(b_n);
            copy_long_avx2_inline(dst, src, end - ld);
            dst = out_base.add(end);
            p_cur = p_cur.add(2);
            if end >= b_n {
                return (num_pages, b_n);
            }
        }
        if p_cur < p_end {
            let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
            let len = *w_ptr.add(w);
            if len == LONG {
                let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                let ld = dst.offset_from(out_base) as usize;
                let end = (ld + blen).min(b_n);
                copy_long_avx2_inline(dst, src, end - ld);
                dst = out_base.add(end);
            } else {
                std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(len));
            }
        }
    }
    let out_len = (dst.offset_from(out_base) as usize).min(b_n);
    (num_pages, out_len)
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn main() {
    let path = env::args()
        .nth(1)
        .unwrap_or_else(|| "/tmp/big-leap-blocks.bin".to_string());
    let rounds: usize = env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(15);

    let mut blocks = load_blocks(&path);
    let nb = blocks.len();
    println!("Loaded {nb} Open blocks from {path}");
    assert!(nb >= 2);

    // Pre-chase each block once to get its flattened code stream for Block B spelling,
    // and compute reference hashes.
    let mut flat_codes: Vec<Vec<u8>> = Vec::with_capacity(nb);
    let mut ref_hashes: Vec<u64> = Vec::with_capacity(nb);
    let mut ref_pages: Vec<usize> = Vec::with_capacity(nb);
    let mut page_buf = vec![0u8; 2 * 1024 * 1024];
    let mut next_page = Vec::with_capacity(2048);
    let mut out_buf = vec![0u8; 1024 * 1024];

    let mut total_codes = 0usize;
    let mut total_out = 0usize;
    for b in &mut blocks {
        let mut cp = unsafe {
            chase_scalar::<8>(&mut b.links, b.root, b.bits, b.stop, &mut page_buf, &mut next_page)
        };
        cp.page_buf = page_buf[..cp.num_pages * U16_PAGE_BYTES].to_vec();
        let flat = flatten_pages(&cp);
        total_codes += flat.len() / 2;
        if out_buf.len() < b.n + 64 {
            out_buf.resize(b.n + 64, 0);
        }
        let d = unsafe { spell_t5_avx2(&flat, &b.slots, &b.widths, &b.long, &mut out_buf, b.n) };
        assert_eq!(d, b.n);
        total_out += d;
        ref_hashes.push(fnv1a(&out_buf[..d]));
        ref_pages.push(cp.num_pages);
        flat_codes.push(flat);
    }
    println!(
        "Verified baseline: {nb} blocks, {total_codes} codes, {total_out} output bytes (pairs: {})",
        nb - 1
    );

    let arm_names = [
        "A0_seq_8_t5",
        "V1_ovl_8_1p",
        "V2_ovl_8_2p",
        "V3_ovl_6_2p",
        "V4_seq_10_t5",
        "V5_seq_12_t5",
    ];
    let n_arms = arm_names.len();

    let run_arm = |arm: usize,
                   blocks: &mut [OpenBlock],
                   flat_codes: &[Vec<u8>],
                   page_buf: &mut Vec<u8>,
                   next_page: &mut Vec<u16>,
                   out_buf: &mut Vec<u8>,
                   check: bool|
     -> f64 {
        let t0 = Instant::now();
        for i in 1..blocks.len() {
            let (left, right) = blocks.split_at_mut(i);
            let bb = &left[i - 1];
            let ba = &mut right[0];
            let b_codes = &flat_codes[i - 1];
            let (np, d) = unsafe {
                match arm {
                    0 => {
                        let cp = chase_scalar::<8>(
                            &mut ba.links,
                            ba.root,
                            ba.bits,
                            ba.stop,
                            page_buf,
                            next_page,
                        );
                        let d = spell_t5_avx2(
                            b_codes,
                            &bb.slots,
                            &bb.widths,
                            &bb.long,
                            out_buf,
                            bb.n,
                        );
                        (cp.num_pages, d)
                    }
                    1 => overlap_chase_spell_avx2::<8, 1>(
                        &mut ba.links,
                        ba.root,
                        ba.bits,
                        ba.stop,
                        page_buf,
                        next_page,
                        b_codes,
                        &bb.slots,
                        &bb.widths,
                        &bb.long,
                        out_buf,
                        bb.n,
                    ),
                    2 => overlap_chase_spell_avx2::<8, 2>(
                        &mut ba.links,
                        ba.root,
                        ba.bits,
                        ba.stop,
                        page_buf,
                        next_page,
                        b_codes,
                        &bb.slots,
                        &bb.widths,
                        &bb.long,
                        out_buf,
                        bb.n,
                    ),
                    3 => overlap_chase_spell_avx2::<6, 2>(
                        &mut ba.links,
                        ba.root,
                        ba.bits,
                        ba.stop,
                        page_buf,
                        next_page,
                        b_codes,
                        &bb.slots,
                        &bb.widths,
                        &bb.long,
                        out_buf,
                        bb.n,
                    ),
                    4 => {
                        let cp = chase_scalar::<10>(
                            &mut ba.links,
                            ba.root,
                            ba.bits,
                            ba.stop,
                            page_buf,
                            next_page,
                        );
                        let d = spell_t5_avx2(
                            b_codes,
                            &bb.slots,
                            &bb.widths,
                            &bb.long,
                            out_buf,
                            bb.n,
                        );
                        (cp.num_pages, d)
                    }
                    5 => {
                        let cp = chase_scalar::<12>(
                            &mut ba.links,
                            ba.root,
                            ba.bits,
                            ba.stop,
                            page_buf,
                            next_page,
                        );
                        let d = spell_t5_avx2(
                            b_codes,
                            &bb.slots,
                            &bb.widths,
                            &bb.long,
                            out_buf,
                            bb.n,
                        );
                        (cp.num_pages, d)
                    }
                    _ => unreachable!(),
                }
            };
            if check {
                assert_eq!(np, ref_pages[i], "arm {arm} block {i} num_pages mismatch");
                assert_eq!(d, bb.n, "arm {arm} block {} len mismatch", i - 1);
                assert_eq!(
                    fnv1a(&out_buf[..d]),
                    ref_hashes[i - 1],
                    "arm {arm} block {} hash mismatch",
                    i - 1
                );
            }
        }
        t0.elapsed().as_secs_f64() * 1000.0
    };

    // Exactness pass on all 232 pairs
    for arm in 0..n_arms {
        let _ = run_arm(
            arm,
            &mut blocks,
            &flat_codes,
            &mut page_buf,
            &mut next_page,
            &mut out_buf,
            true,
        );
    }
    println!("EXACTNESS PASS: all {n_arms} arms 100% byte-exact on all {} block pairs!", nb - 1);

    // Timed interleaved rotated rounds
    let mut times = vec![vec![0.0f64; rounds]; n_arms];
    for r in 0..rounds {
        for k in 0..n_arms {
            let arm = (r + k) % n_arms;
            let ms = run_arm(
                arm,
                &mut blocks,
                &flat_codes,
                &mut page_buf,
                &mut next_page,
                &mut out_buf,
                false,
            );
            times[arm][r] = ms;
        }
    }

    println!("\n=== Paired medians ({rounds} interleaved rotated rounds, {nb} blocks L2-cold cycling) ===");
    println!("{:<16} {:>9} {:>9} {:>17}", "arm", "med_ms", "vs_A0", "min-max");
    for arm in 0..n_arms {
        let mut sorted = times[arm].clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let med = sorted[rounds / 2];
        let mut ratios: Vec<f64> = (0..rounds).map(|r| times[arm][r] / times[0][r]).collect();
        ratios.sort_by(|a, b| a.total_cmp(b));
        let rmed = ratios[rounds / 2];
        println!(
            "{:<16} {:9.2} {:9.4} [{:.4}, {:.4}]",
            arm_names[arm],
            med,
            rmed,
            ratios[0],
            ratios[rounds - 1]
        );
    }
}
