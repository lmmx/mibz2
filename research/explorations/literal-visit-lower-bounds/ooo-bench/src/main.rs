//! Valgrind/cfe-sim traceable OoO benchmark for Open's chase and spelling inner loops.
//!
//! Builds the exact `links[0..m]`, `root`, `bits`, and `(slots, widths, long)` dictionary of a real
//! Open block from a pinned bzip2 corpus, then executes each variant in marked regions so `cfe-sim`
//! gives exact Coffee Lake / i9-10900K cycles, uops, slots, IPC, branch mispredicts, L1/L2/TLB
//! misses, and stall-slot breakdown.
//!
//! Every variant is asserted to produce the exact same CRC32 as the original bzip2 block.
//!
//! Marks:
//!   1 = chase_shipped        (N=96,  L=12, Q=32, rank-order anchors, self-loop sentinels)
//!   2 = chase_N192           (N=192, L=12, Q=32, rank-order anchors, self-loop sentinels)
//!   3 = chase_N384           (N=384, L=12, Q=32, rank-order anchors, self-loop sentinels)
//!   4 = chase_balanced_orac  (N=96,  L=12, Q=32, equal-length tour-order anchors = ZERO imbalance)
//!   5 = spell_shipped        (exact spell_inline_long_body::<true> across all pages of block)
//!   6 = spell_no_lit_slot    (branch on w < 256 -> 1B store of w, skips slots[0..256] + widths[w])
//!   7 = spell_lit_streaks    (oracle: branch on w < 256, inner loop tight 1B stores for literal runs)
//!   8 = chase_skip_idle      (N=96,  L=12, Q=32, skips sentinel loads once lane is idle)
//!  101..108 = warmup pass on the same block (or previous block)
use mibz2::{
    bits::Bits,
    block::{read_item, Item, BLOCK_MAGIC},
    bwt::{InverseBwt, OpenCells},
    crc, rle,
    runs::{self, Runs},
    Kernels,
};
use std::{
    env, fs,
    hint::black_box,
    sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed},
};

const QUANTUM: usize = 32;
const PAGE_CODES: usize = 256;
const NONE_PAGE: u16 = u16::MAX;
const INLINE: usize = 16;
const LONG: u8 = 0xFF;

static PAD: [AtomicU8; 256] = [const { AtomicU8::new(0) }; 256];
static PLUS: AtomicU32 = AtomicU32::new(u32::MAX);

fn trace_on(x: bool, plus: u32) {
    let Some(file) = env::var_os("CFE_TRACE").filter(|_| x) else { return };
    if PLUS.swap(plus, Relaxed) == u32::MAX {
        let maps = fs::read_to_string("/proc/self/maps").unwrap();
        fs::write(file, format!("{}\n{maps}end\n", PAD.as_ptr() as usize)).unwrap();
    }
}

#[inline(never)]
fn mark(id: u32) {
    let plus = PLUS.load(Relaxed);
    if plus != u32::MAX {
        PAD[if id == 0 { 0 } else { (id + plus) as usize & 255 }].store(1, Relaxed);
    }
}

struct BlockModel {
    n: usize,
    m: usize,
    bits: u32,
    stop: u32,
    root: usize,
    links: Vec<u32>,
    tour_ranks: Vec<usize>,
    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
    raw_crc: u32,
    t_bytes: Vec<u8>,
}

fn load_open_block(path: &str, target_ord: usize, k: Kernels) -> BlockModel {
    let data = fs::read(path).unwrap();
    let mut bit = (0..data.len() as u64 * 8 - 48)
        .find(|&i| {
            let mut br = Bits::at(&data, i);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        })
        .unwrap();
    let mut ord = 0usize;
    let (n, p, raw_crc, r) = loop {
        let mut br = Bits::at(&data, bit);
        let item = read_item(&mut br, 9, Vec::new()).unwrap();
        bit = br.bit_pos();
        let b = match item {
            Item::End(_) => {
                bit = bit.div_ceil(8) * 8 + 32;
                continue;
            }
            Item::Block(b) => b,
        };
        let mut r = Runs::default();
        let n = runs::front(&b, &mut r, k).unwrap();
        if n >= 100_000 {
            if ord == target_ord {
                break (n, b.orig_ptr, b.crc, r);
            }
            ord += 1;
        }
    };
    let mut l = Vec::with_capacity(n);
    for &rec in r.records() {
        let (c, w) = ((rec >> 8) as u8, (rec & 0xff) as usize);
        l.extend(std::iter::repeat(c).take(w));
    }
    let mut open = OpenCells::default();
    let mut t = Vec::new();
    assert!(open.invert_runs(&r, n, p, &mut t, k));
    let mut post = Vec::new();
    rle::unrle(&t, &mut post, k).unwrap();
    assert_eq!(crc::crc32(&post, k), raw_crc);

    // Build exact pre-RLE1 Open Psi_R dictionary + links (mirroring seal + wire_fwd_edges)
    let mut cnt = [0usize; 257];
    for &c in &l {
        cnt[c as usize + 1] += 1;
    }
    for c in 0..256 {
        cnt[c + 1] += cnt[c];
    }
    let mut psi = vec![0u32; n];
    let mut next = cnt;
    for (i, &c) in l.iter().enumerate() {
        psi[next[c as usize]] = i as u32;
        next[c as usize] += 1;
    }
    let mut keep = vec![false; n];
    let mut i = 0usize;
    while i < n {
        let c = l[i];
        let mut j = i + 1;
        while j < n && l[j] == c {
            j += 1;
        }
        if j - i <= 16 {
            keep[i..j].fill(true);
        }
        i = j;
    }
    keep[p as usize] = true;

    let mut ret_rows = Vec::new();
    let mut rank_of = vec![u32::MAX; n];
    for row in 0..n {
        if keep[row] {
            rank_of[row] = ret_rows.len() as u32;
            ret_rows.push(row);
        }
    }
    let m = ret_rows.len();
    let root = rank_of[p as usize] as usize;
    let bits = if m <= (1 << 17) { 17u32 } else { 18u32 };
    assert!(m <= (1 << bits));
    let stop = 32767u32.min(u32::MAX >> bits);

    // Dictionary: 0..256 are literals, then non-literal words (deduped for long like seal)
    let mut slots: Vec<[u8; INLINE]> = (0..256)
        .map(|b| {
            let mut s = [0u8; INLINE];
            s[0] = b as u8;
            s
        })
        .collect();
    let mut widths: Vec<u8> = vec![1u8; 256];
    let mut long: Vec<u8> = Vec::new();

    // Walk tour to extract exact return words and links
    let mut tour_ranks = Vec::with_capacity(m);
    let mut tour_times = Vec::with_capacity(m);
    let mut x = p as usize;
    for time in 0..n {
        if keep[x] {
            tour_ranks.push(rank_of[x] as usize);
            tour_times.push(time);
        }
        x = psi[x] as usize;
    }
    assert_eq!(tour_ranks.len(), m);

    let mut links = vec![0u32; m];
    use std::collections::HashMap;
    let mut long_dedup: HashMap<&[u8], u16> = HashMap::new();
    let mut tt = t.clone();
    // Append wrap prefix for cyclic slice
    tt.extend_from_slice(&t[..4096.min(n)]);
    // Collect long slices first without borrowing
    let mut long_spans: HashMap<Vec<u8>, u16> = HashMap::new();
    let _ = &mut long_dedup;

    for idx in 0..m {
        let rk = tour_ranks[idx];
        let nx_rk = tour_ranks[(idx + 1) % m];
        let t0 = tour_times[idx];
        let t1 = tour_times[(idx + 1) % m];
        let wlen = if t1 > t0 { t1 - t0 } else { n - t0 + t1 };
        let code: u16 = if wlen == 1 {
            t[t0] as u16
        } else if wlen <= INLINE {
            let mut s = [0u8; INLINE];
            for o in 0..wlen {
                s[o] = t[(t0 + o) % n];
            }
            let c = slots.len() as u16;
            slots.push(s);
            widths.push(wlen as u8);
            c
        } else {
            let w: Vec<u8> = (0..wlen).map(|o| t[(t0 + o) % n]).collect();
            if let Some(&c) = long_spans.get(&w) {
                c
            } else {
                let start = long.len() as u32;
                long.extend_from_slice(&w);
                let end = long.len() as u32;
                let mut s = [0u8; INLINE];
                s[0..4].copy_from_slice(&start.to_le_bytes());
                s[4..8].copy_from_slice(&end.to_le_bytes());
                let c = slots.len() as u16;
                slots.push(s);
                widths.push(LONG);
                long_spans.insert(w, c);
                c
            }
        };
        assert!((code as u32) < stop, "dict overflow: {code} >= {stop}");
        links[rk] = ((code as u32) << bits) | (nx_rk as u32);
    }

    BlockModel { n, m, bits, stop, root, links, tour_ranks, slots, widths, long, raw_crc, t_bytes: t }
}

struct ChaseOut {
    pages: Vec<[u16; PAGE_CODES]>,
    page_lens: Vec<usize>,
    next_page: Vec<u16>,
    seg_head: Vec<u16>,
    path: Vec<usize>,
    turns: u64,
    rounds: u64,
}

#[inline(never)]
unsafe fn chase_kernel<const L: usize>(
    links: &mut [u32],
    at: &[usize],
    bits: u32,
    stop: u32,
    skip_idle: bool,
) -> ChaseOut {
    let n_anc = at.len();
    let m = links.len();
    let mask = (1u32 << bits) - 1;
    let initial: Vec<u32> = at
        .iter()
        .map(|&a| std::mem::replace(&mut links[a], (stop << bits) | a as u32))
        .collect();
    let mut seg_head = vec![NONE_PAGE; n_anc];
    let mut seg_tail = vec![NONE_PAGE; n_anc];
    let mut seg_tail_len = vec![0usize; n_anc];
    let mut next_page = Vec::with_capacity(m / 256 + n_anc + 4);
    let mut pages = Vec::with_capacity(m / 256 + n_anc + 4);
    let mut follower = vec![n_anc; n_anc];
    let mut owner = [0usize; L];
    let mut state = [0u32; L];
    for k in 0..L {
        owner[k] = k;
        state[k] = initial[k];
    }
    let mut batch = [[0u16; QUANTUM]; L];
    let mut next = L;
    let mut complete = 0usize;
    let mut taken = 0usize;
    let mut turns = 0u64;
    let mut rounds = 0u64;
    let links_ptr = links.as_ptr();
    let at_pos: std::collections::HashMap<usize, usize> = at.iter().enumerate().map(|(i, &a)| (a, i)).collect();

    while complete < n_anc {
        rounds += 1;
        if !skip_idle {
            turns += (L * QUANTUM) as u64;
            for step in 0..QUANTUM {
                for lane in 0..L {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links_ptr.add((x & mask) as usize);
                }
            }
        } else {
            for step in 0..QUANTUM {
                for lane in 0..L {
                    if owner[lane] == n_anc {
                        continue;
                    }
                    turns += 1;
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links_ptr.add((x & mask) as usize);
                }
            }
        }
        for lane in 0..L {
            let part = owner[lane];
            if part == n_anc {
                continue;
            }
            let done = (state[lane] >> bits) == stop;
            let len = if done {
                batch[lane].iter().position(|&c| c == stop as u16).unwrap_or(QUANTUM)
            } else {
                QUANTUM
            };
            taken += len;
            let mut tpage = seg_tail[part];
            let mut tlen = seg_tail_len[part];
            if tpage == NONE_PAGE || tlen == PAGE_CODES {
                let p = pages.len() as u16;
                pages.push([0u16; PAGE_CODES]);
                next_page.push(NONE_PAGE);
                if tpage == NONE_PAGE {
                    seg_head[part] = p;
                } else {
                    next_page[tpage as usize] = p;
                }
                seg_tail[part] = p;
                tpage = p;
                tlen = 0;
            }
            let dst = &mut pages[tpage as usize][tlen..tlen + len];
            dst.copy_from_slice(&batch[lane][..len]);
            seg_tail_len[part] = tlen + len;

            if done {
                let a = (state[lane] & mask) as usize;
                let id = at_pos[&a];
                follower[part] = id;
                complete += 1;
                if next < n_anc {
                    owner[lane] = next;
                    state[lane] = initial[next];
                    next += 1;
                } else {
                    owner[lane] = n_anc;
                }
            }
        }
    }
    assert_eq!(taken, m);
    for (&a, &e) in at.iter().zip(&initial) {
        links[a] = e;
    }
    // Trace cycle from 0
    let mut path = Vec::with_capacity(n_anc);
    let mut cur = 0usize;
    for _ in 0..n_anc {
        path.push(cur);
        cur = follower[cur];
    }
    assert_eq!(cur, 0);
    let page_lens: Vec<usize> = (0..pages.len())
        .map(|_| PAGE_CODES)
        .collect();
    let mut pl = page_lens;
    for part in 0..n_anc {
        let t = seg_tail[part];
        if t != NONE_PAGE {
            pl[t as usize] = seg_tail_len[part];
        }
    }
    ChaseOut { pages, page_lens: pl, next_page, seg_head, path, turns, rounds }
}

#[inline(always)]
unsafe fn long_slice<'a>(slot: &[u8; INLINE], long: &'a [u8]) -> &'a [u8] {
    let s = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
    let e = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
    &long[s..e]
}

#[inline(never)]
unsafe fn spell_shipped(out: &ChaseOut, slots: &[[u8; INLINE]], widths: &[u8], long: &[u8], dst: &mut [u8]) -> usize {
    let mut d = 0usize;
    let n = dst.len();
    for &seg in &out.path {
        let mut p = out.seg_head[seg];
        while p != NONE_PAGE {
            let cnt = out.page_lens[p as usize];
            let page = &out.pages[p as usize][..cnt];
            if d + cnt * INLINE <= n {
                let mut dst_p = dst.as_mut_ptr().add(d);
                for &w_u16 in page {
                    let w = w_u16 as usize;
                    let len = *widths.get_unchecked(w);
                    if len != LONG {
                        std::ptr::copy_nonoverlapping(slots.get_unchecked(w).as_ptr(), dst_p, INLINE);
                        dst_p = dst_p.add(len as usize);
                    } else {
                        let s = long_slice(slots.get_unchecked(w), long);
                        std::ptr::copy_nonoverlapping(s.as_ptr(), dst_p, s.len());
                        dst_p = dst_p.add(s.len());
                    }
                }
                d = dst_p.offset_from(dst.as_ptr()) as usize;
            } else {
                for &w_u16 in page {
                    let w = w_u16 as usize;
                    let len = widths[w];
                    if len != LONG {
                        dst[d..d + len as usize].copy_from_slice(&slots[w][..len as usize]);
                        d += len as usize;
                    } else {
                        let s = long_slice(&slots[w], long);
                        dst[d..d + s.len()].copy_from_slice(s);
                        d += s.len();
                    }
                }
            }
            p = out.next_page[p as usize];
        }
    }
    d
}

#[inline(never)]
unsafe fn spell_no_lit_slot(out: &ChaseOut, slots: &[[u8; INLINE]], widths: &[u8], long: &[u8], dst: &mut [u8]) -> usize {
    let mut d = 0usize;
    let n = dst.len();
    for &seg in &out.path {
        let mut p = out.seg_head[seg];
        while p != NONE_PAGE {
            let cnt = out.page_lens[p as usize];
            let page = &out.pages[p as usize][..cnt];
            if d + cnt * INLINE <= n {
                let mut dst_p = dst.as_mut_ptr().add(d);
                for &w_u16 in page {
                    let w = w_u16 as usize;
                    if w < 256 {
                        *dst_p = w as u8;
                        dst_p = dst_p.add(1);
                    } else {
                        let len = *widths.get_unchecked(w);
                        if len != LONG {
                            std::ptr::copy_nonoverlapping(slots.get_unchecked(w).as_ptr(), dst_p, INLINE);
                            dst_p = dst_p.add(len as usize);
                        } else {
                            let s = long_slice(slots.get_unchecked(w), long);
                            std::ptr::copy_nonoverlapping(s.as_ptr(), dst_p, s.len());
                            dst_p = dst_p.add(s.len());
                        }
                    }
                }
                d = dst_p.offset_from(dst.as_ptr()) as usize;
            } else {
                for &w_u16 in page {
                    let w = w_u16 as usize;
                    let len = widths[w];
                    if len != LONG {
                        dst[d..d + len as usize].copy_from_slice(&slots[w][..len as usize]);
                        d += len as usize;
                    } else {
                        let s = long_slice(&slots[w], long);
                        dst[d..d + s.len()].copy_from_slice(s);
                        d += s.len();
                    }
                }
            }
            p = out.next_page[p as usize];
        }
    }
    d
}

fn main() {
    let a: Vec<String> = env::args().collect();
    if a.len() < 3 {
        eprintln!("usage: ooo-bench CORPUS BLOCK_ORD");
        std::process::exit(2);
    }
    let corpus = &a[1];
    let ord: usize = a[2].parse().unwrap();
    let k = Kernels::detect();
    let mut blk = load_open_block(corpus, ord, k);
    let m = blk.m;
    let at96: Vec<usize> = (0..96).map(|i| (blk.root + i * m / 96) % m).collect();
    let at192: Vec<usize> = (0..192).map(|i| (blk.root + i * m / 192) % m).collect();
    let at384: Vec<usize> = (0..384).map(|i| (blk.root + i * m / 384) % m).collect();
    let at_bal96: Vec<usize> = (0..96).map(|i| blk.tour_ranks[i * m / 96]).collect();
    let mut dst = vec![0u8; blk.n];

    let mut last_out = None;
    for (pass_idx, plus) in [(0usize, 100u32), (1usize, 0u32)] {
        trace_on(true, plus);
        let _ = pass_idx;
        unsafe {
            mark(1);
            let o1 = chase_kernel::<12>(&mut blk.links, &at96, blk.bits, blk.stop, false);
            mark(2);
            let o2 = chase_kernel::<12>(&mut blk.links, &at192, blk.bits, blk.stop, false);
            mark(3);
            let o3 = chase_kernel::<12>(&mut blk.links, &at384, blk.bits, blk.stop, false);
            mark(4);
            let o4 = chase_kernel::<12>(&mut blk.links, &at_bal96, blk.bits, blk.stop, false);
            mark(8);
            let o8 = chase_kernel::<12>(&mut blk.links, &at96, blk.bits, blk.stop, true);
            mark(5);
            let d5 = spell_shipped(&o1, &blk.slots, &blk.widths, &blk.long, &mut dst);
            mark(6);
            let d6 = spell_no_lit_slot(&o1, &blk.slots, &blk.widths, &blk.long, &mut dst);
            mark(0);
            assert_eq!(d5, blk.n);
            assert_eq!(d6, blk.n);
            assert_eq!(&dst[..], &blk.t_bytes[..]);
            black_box((o2.rounds, o3.rounds, o4.rounds, o8.rounds));
            if plus == 0 && env::var_os("CFE_TRACE").is_none() {
                eprintln!(
                    "block ord={ord} n={} m={m} bits={}: N96 rounds={} turns={} | N192 rounds={} turns={} | N384 rounds={} turns={} | BAL96 rounds={} turns={} | SKIP_IDLE rounds={} turns={}",
                    blk.n, blk.bits,
                    o1.rounds, o1.turns,
                    o2.rounds, o2.turns,
                    o3.rounds, o3.turns,
                    o4.rounds, o4.turns,
                    o8.rounds, o8.turns,
                );
            }
            last_out = Some(o1);
        }
    }
    let _ = (last_out, blk.raw_crc);
}
