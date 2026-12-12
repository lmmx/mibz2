//! Fused streaming bzip2 front (Huffman -> MTF/RLE2 -> maximal runs) and the three
//! comparison arms on real `.bz2` blocks:
//! - Arm A: Baseline staged two-stacks (`syms -> runs(CAP=127) -> maximal -> Source(X, list, Y) -> Round 0 -> Two-Stacks`)
//! - Arm B: Shifted-Tape Streaming Front + Online `c_0`-Overlay (no `syms`, no `runs`, no `CAP=127`,
//!          no `Source`, no `g.X`, no global `Y`, no `Y_{c_0}` tape)
//! - Arm C: Online `c_0`-Exterior Contraction `E(c_0)` (eliminates `c_0` from `F` and reduces
//!          mass `n -> n - N_0` into an exact 1-vertex graph on `[N_0, n)` before Two-Stacks)

use crate::twostacks::{
    expand_single_mark, solve_graph, Book, Graph, SolveResult, Stats, StreamingRound0,
};
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC, END_MAGIC};
use mibz2::crc::crc32;
use mibz2::rle::unrle_scalar;
use mibz2::Kernels;

const MAX_GROUPS: usize = 6;
const MAX_ALPHA: usize = 258;
const MAX_CODE_LEN: usize = 23;
const GROUP_SIZE: usize = 50;
const CAP_127: u32 = 127;

/// Simple MSB-first bit reader for standalone `#![forbid(unsafe_code)]` fused Huffman+MTF/RLE2.
struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: u64,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], bit_pos: u64) -> Self {
        Self { data, bit_pos }
    }

    #[inline]
    fn read_bits(&mut self, n: u32) -> u64 {
        let mut val = 0u64;
        for _ in 0..n {
            let byte_idx = (self.bit_pos >> 3) as usize;
            let bit_in_byte = 7 - (self.bit_pos & 7);
            let bit = u64::from((self.data[byte_idx] >> bit_in_byte) & 1);
            val = (val << 1) | bit;
            self.bit_pos += 1;
        }
        val
    }

    #[inline]
    fn read_bit(&mut self) -> u32 {
        let byte_idx = (self.bit_pos >> 3) as usize;
        let bit_in_byte = 7 - (self.bit_pos & 7);
        let bit = u32::from((self.data[byte_idx] >> bit_in_byte) & 1);
        self.bit_pos += 1;
        bit
    }
}

struct CanonicalHuff {
    min_len: usize,
    max_len: usize,
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
}

impl CanonicalHuff {
    fn build(lens: &[u8]) -> Self {
        let alpha = lens.len();
        let mut min_len = MAX_CODE_LEN;
        let mut max_len = 0usize;
        for &l in lens {
            let lu = usize::from(l);
            if lu < min_len {
                min_len = lu;
            }
            if lu > max_len {
                max_len = lu;
            }
        }
        let mut perm = [0u16; MAX_ALPHA];
        let mut pp = 0usize;
        for len in min_len..=max_len {
            for (s, &l) in lens.iter().enumerate() {
                if usize::from(l) == len {
                    perm[pp] = s as u16;
                    pp += 1;
                }
            }
        }
        let mut base = [0i32; MAX_CODE_LEN];
        let mut limit = [0i32; MAX_CODE_LEN];
        for &l in lens {
            base[usize::from(l) + 1] += 1;
        }
        for i in 1..MAX_CODE_LEN {
            base[i] += base[i - 1];
        }
        let mut vec = 0i32;
        for i in min_len..=max_len {
            vec += base[i + 1] - base[i];
            limit[i] = vec - 1;
            vec <<= 1;
        }
        for i in (min_len + 1)..=max_len {
            base[i] = ((limit[i - 1] + 1) << 1) - base[i];
        }
        let _ = alpha;
        Self {
            min_len,
            max_len,
            limit,
            base,
            perm,
        }
    }

    #[inline]
    fn decode(&self, br: &mut BitReader<'_>) -> u16 {
        let mut zn = self.min_len;
        let mut zvec = br.read_bits(zn as u32) as i32;
        while zvec > self.limit[zn] {
            zn += 1;
            assert!(zn <= self.max_len);
            zvec = (zvec << 1) | (br.read_bit() as i32);
        }
        let idx = (zvec - self.base[zn]) as usize;
        self.perm[idx]
    }
}

pub struct BlockHeaderInfo {
    pub crc: u32,
    pub orig_ptr: u32,
    pub alpha: usize,
    pub seq_to_unseq: [u8; 256],
    pub c0: u8,
    pub selectors: Vec<u8>,
    tables: Vec<CanonicalHuff>,
    pub eob: u16,
}

impl BlockHeaderInfo {
    fn read(br: &mut BitReader<'_>) -> Self {
        let crc = br.read_bits(32) as u32;
        let randomized = br.read_bit();
        assert_eq!(randomized, 0, "randomized bzip2 blocks are unsupported");
        let orig_ptr = br.read_bits(24) as u32;

        let in_use16 = br.read_bits(16) as u16;
        let mut seq_to_unseq = [0u8; 256];
        let mut alpha = 0usize;
        for i in 0..16 {
            if (in_use16 & (1 << (15 - i))) != 0 {
                let bits = br.read_bits(16) as u16;
                for j in 0..16 {
                    if (bits & (1 << (15 - j))) != 0 {
                        seq_to_unseq[alpha] = (i * 16 + j) as u8;
                        alpha += 1;
                    }
                }
            }
        }
        assert!(alpha > 0);
        let c0 = seq_to_unseq[0];
        let eob = (alpha + 1) as u16;
        let n_groups = br.read_bits(3) as usize;
        let n_selectors = br.read_bits(15) as usize;

        let mut sel_mtf = vec![0u8; n_selectors];
        for slot in &mut sel_mtf {
            let mut j = 0u8;
            while br.read_bit() == 1 {
                j += 1;
            }
            *slot = j;
        }
        let mut pos = [0u8; MAX_GROUPS];
        for (i, p) in pos.iter_mut().enumerate().take(n_groups) {
            *p = i as u8;
        }
        let mut selectors = vec![0u8; n_selectors];
        for (i, &m) in sel_mtf.iter().enumerate() {
            let idx = usize::from(m);
            let v = pos[idx];
            for k in (1..=idx).rev() {
                pos[k] = pos[k - 1];
            }
            pos[0] = v;
            selectors[i] = v;
        }

        let mut tables = Vec::with_capacity(n_groups);
        for _ in 0..n_groups {
            let mut curr = br.read_bits(5) as i32;
            let mut lens = vec![0u8; alpha + 2];
            for slot in &mut lens {
                while br.read_bit() == 1 {
                    if br.read_bit() == 0 {
                        curr += 1;
                    } else {
                        curr -= 1;
                    }
                }
                *slot = curr as u8;
            }
            tables.push(CanonicalHuff::build(&lens));
        }

        Self {
            crc,
            orig_ptr,
            alpha,
            seq_to_unseq,
            c0,
            selectors,
            tables,
            eob,
        }
    }

    /// Fused Huffman + MTF + RLE2 streaming interpreter.
    /// Allocates NO `syms` vector and NO `runs` vector; emits each maximal run `(byte, width)`
    /// immediately to `on_run`. Returns `(total_huff_syms, total_n)`.
    fn stream_maximal_runs(
        &self,
        br: &mut BitReader<'_>,
        mut on_run: impl FnMut(u8, u32),
    ) -> (usize, usize) {
        let mut list: [u8; 256] = std::array::from_fn(|i| i as u8);
        let mut run = 0u32;
        let mut weight = 1u32;
        let mut cur_byte: Option<u8> = None;
        let mut cur_width = 0u32;
        let mut last_emitted: Option<u8> = None;
        let mut total_syms = 0usize;
        let mut total_n = 0usize;

        let mut group_idx = 0usize;
        let mut group_rem = 0usize;
        let mut cur_table = 0usize;

        loop {
            if group_rem == 0 {
                cur_table = usize::from(self.selectors[group_idx]);
                group_idx += 1;
                group_rem = GROUP_SIZE;
            }
            group_rem -= 1;
            let s = self.tables[cur_table].decode(br);
            total_syms += 1;

            if s <= 1 {
                run += (u32::from(s) + 1) * weight;
                weight <<= 1;
                continue;
            }

            if run != 0 {
                let c_run = self.seq_to_unseq[usize::from(list[0])];
                if cur_byte == Some(c_run) {
                    cur_width += run;
                } else {
                    if cur_width > 0 {
                        let cb = cur_byte.unwrap();
                        assert_ne!(last_emitted, Some(cb));
                        last_emitted = Some(cb);
                        total_n += cur_width as usize;
                        on_run(cb, cur_width);
                    }
                    cur_byte = Some(c_run);
                    cur_width = run;
                }
                run = 0;
                weight = 1;
            }

            if cur_width > 0 {
                let cb = cur_byte.unwrap();
                assert_ne!(last_emitted, Some(cb));
                last_emitted = Some(cb);
                total_n += cur_width as usize;
                on_run(cb, cur_width);
            }

            if s == self.eob {
                break;
            }

            let nn = usize::from(s - 1);
            let v = list[nn];
            list.copy_within(0..nn, 1);
            list[0] = v;
            cur_byte = Some(self.seq_to_unseq[usize::from(v)]);
            cur_width = 1;
        }

        (total_syms, total_n)
    }
}

#[derive(Clone, Debug, Default)]
pub struct BlockMetrics {
    pub corpus: String,
    pub block_idx: usize,
    pub n: usize,
    pub alpha: usize,
    pub huff_syms: usize,
    pub runs_cap127: usize,
    pub maximal_runs: usize,
    pub c0_byte: u8,
    pub c0_runs: usize,
    pub c0_rows: usize,
    pub first_byte_is_c0: bool,
    pub c0_strict_causal: bool,
    // Arm A (staged baseline)
    pub arm_a_stats: Stats,
    // Arm B (shifted-tape streaming front + online c_0-overlay)
    pub arm_b_online_c0_contacts: u64,
    pub arm_b_y_tape_entries: usize,
    pub arm_b_isomorphic_to_a: bool,
    // Arm C (online c_0-exterior contraction E(c_0))
    pub arm_c_active: bool,
    pub arm_c_reduced_n: usize,
    pub arm_c_initial_wires: usize,
    pub arm_c_self_overlap_events: usize,
    pub arm_c_self_overlap_laps: usize,
    pub arm_c_stats: Stats,
}

/// Arm A: Baseline staged two-stacks (`syms -> runs(CAP=127) -> maximal() -> Source(X, list, Y) -> Round 0 -> Solver`).
fn run_arm_a(syms_block: &mibz2::block::Symbols) -> (Vec<u8>, usize, usize, SolveResult) {
    // Pass 2: MTF + RLE2 into `runs: Vec<u16>` capped at 127 (mirroring `src/runs.rs`).
    let mut list: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut runs_cap127: Vec<u16> = Vec::new();
    let mut run = 0u32;
    let mut weight = 1u32;
    let mut push_capped = |c: u8, mut w: u32| {
        while w > CAP_127 {
            runs_cap127.push((u16::from(c) << 8) | (CAP_127 as u16));
            w -= CAP_127;
        }
        if w > 0 {
            runs_cap127.push((u16::from(c) << 8) | (w as u16));
        }
    };
    for &s in &syms_block.syms {
        if s <= 1 {
            run += (u32::from(s) + 1) * weight;
            weight <<= 1;
            continue;
        }
        if run != 0 {
            let c = syms_block.seq_to_unseq[usize::from(list[0])];
            push_capped(c, run);
            run = 0;
            weight = 1;
        }
        if s == syms_block.eob {
            break;
        }
        let nn = usize::from(s - 1);
        let v = list[nn];
        list.copy_within(0..nn, 1);
        list[0] = v;
        let c = syms_block.seq_to_unseq[usize::from(v)];
        push_capped(c, 1);
    }

    // Pass 3a: re-merge CAP=127 into maximal runs, split at `p`, populate `g.x` and `list[256]`.
    let p = syms_block.orig_ptr as i32;
    let mut g = Graph::new(1);
    let mut lists: Vec<Vec<i32>> = vec![Vec::new(); 256];
    let mut x = 0i32;
    let mut maximal_runs = 0usize;
    let mut i = 0usize;
    let mut mark_byte = 0u8;
    while i < runs_cap127.len() {
        let c = (runs_cap127[i] >> 8) as u8;
        let mut w = i32::from(runs_cap127[i] & 0xff);
        i += 1;
        while i < runs_cap127.len() && (runs_cap127[i] >> 8) as u8 == c {
            w += i32::from(runs_cap127[i] & 0xff);
            i += 1;
        }
        maximal_runs += 1;
        if x <= p && p < x + w {
            let l = p - x;
            let r = w - 1 - l;
            if l > 0 {
                let id = g.add(0, 0, l, i32::from(c) + 1);
                g.x.push(id);
                lists[usize::from(c)].push(id);
            }
            let out_id = g.add(0, !0, 1, 0);
            g.x.push(out_id);
            lists[usize::from(c)].push(!0);
            mark_byte = c;
            if r > 0 {
                let id = g.add(0, 0, r, i32::from(c) + 1);
                g.x.push(id);
                lists[usize::from(c)].push(id);
            }
        } else {
            let id = g.add(0, 0, w, i32::from(c) + 1);
            g.x.push(id);
            lists[usize::from(c)].push(id);
        }
        x += w;
    }
    let n = x as usize;
    let _ = mark_byte;

    // Pass 3b: copy `lists[0..256]` into global `g.y`.
    for (c, bucket) in lists.iter().enumerate() {
        for &entry in bucket {
            if entry >= 0 {
                g.y.push(entry);
            } else {
                let in_id = g.add(!0, 0, 1, (c as i32) + 1);
                g.y.push(in_id);
            }
        }
    }

    let res = solve_graph(g, Book::new(), true);
    let pre_rle1 = expand_single_mark(&res, n);
    (pre_rle1, runs_cap127.len(), maximal_runs, res)
}

/// Arm B: Direct Shifted-Tape Streaming Front + Online `c_0`-Overlay from raw bzip2 bitstream.
fn run_arm_b(
    hdr: &BlockHeaderInfo,
    br: &mut BitReader<'_>,
) -> (
    Vec<u8>,
    usize,
    usize,
    usize,
    usize,
    bool,
    bool,
    usize,
    SolveResult,
    u64,
    u64,
    u64,
) {
    let p = hdr.orig_ptr as i32;
    let c0 = hdr.c0;
    let mut r0 = StreamingRound0::new();
    let mut y_tapes: Vec<Vec<i32>> = vec![Vec::new(); 256];
    let mut x = 0i32;
    let mut c0_runs = 0usize;
    let mut c0_rows = 0usize;
    let mut first_byte_is_c0 = false;
    let mut c0_strict_causal = true;
    let mut run_idx = 0usize;

    let (total_syms, total_n) = hdr.stream_maximal_runs(br, |c, w_u32| {
        let w = w_u32 as i32;
        if run_idx == 0 && c == c0 {
            first_byte_is_c0 = true;
        }
        run_idx += 1;
        if c == c0 {
            c0_runs += 1;
            if (c0_rows as i32) >= x {
                c0_strict_causal = false;
            }
            c0_rows += w_u32 as usize;
        }

        let mut emit_wire = |byte: u8, width: i32, is_mark: bool| {
            if is_mark {
                // External output wire on X (u=0, v=!0, w=1, label=0)
                let _out_id = r0.push_wire(0, !0, 1, 0);
                // External input wire on Y (u=!0, v=0, w=1, label=byte+1)
                let in_id = r0.push_wire(!0, 0, 1, i32::from(byte) + 1);
                if byte == c0 {
                    r0.feed_y_wire(in_id, true);
                } else {
                    y_tapes[usize::from(byte)].push(in_id);
                }
            } else {
                let id = r0.push_wire(0, 0, width, i32::from(byte) + 1);
                if byte == c0 {
                    // Online Round-0 overlay BEFORE EOB! No `y_tapes[c0]` storage!
                    r0.feed_y_wire(id, true);
                } else {
                    y_tapes[usize::from(byte)].push(id);
                }
            }
        };

        if x <= p && p < x + w {
            let l = p - x;
            let r = w - 1 - l;
            if l > 0 {
                emit_wire(c, l, false);
            }
            emit_wire(c, 1, true);
            if r > 0 {
                emit_wire(c, r, false);
            }
        } else {
            emit_wire(c, w, false);
        }
        x += w;
    });

    assert_eq!(x as usize, total_n);
    assert!(
        y_tapes[usize::from(c0)].is_empty(),
        "Y_c0 tape must remain empty"
    );

    let mut y_tape_entries = 0usize;
    for &c in &hdr.seq_to_unseq[1..hdr.alpha] {
        let tape = &y_tapes[usize::from(c)];
        y_tape_entries += tape.len();
        for &wire_id in tape {
            r0.feed_y_wire(wire_id, false);
        }
    }

    let online_c0_contacts = r0.online_c0_contacts;
    let online_c0_f = r0.online_c0_f_contacts;
    let online_c0_b = r0.online_c0_b_contacts;
    let res = r0.finish_and_solve(Book::new(), true);
    let pre_rle1 = expand_single_mark(&res, total_n);

    (
        pre_rle1,
        total_syms,
        total_n,
        c0_runs,
        c0_rows,
        first_byte_is_c0,
        c0_strict_causal,
        y_tape_entries,
        res,
        online_c0_contacts,
        online_c0_f,
        online_c0_b,
    )
}

#[derive(Clone, Copy, Debug)]
struct ExitSeg {
    /// Start position of this exit segment in L (the domain `x`).
    x_start: i32,
    /// Width of this segment.
    len: i32,
    /// Kept target row in `[k, N_0)` (or original row for kept atoms; `-1` for fixed points `< k`).
    target_row: i32,
    /// Byte at `target_row` (`L[target_row]`, which is `> c0` unless `target_row == p`).
    target_byte: u8,
    /// Number of `c0` steps taken to reach `target_row` (`0` for kept atoms, `>= 1` for `S`-rows).
    c0_steps: i32,
}

/// Arm C: Online `c_0`-Exterior Contraction `E(c_0)` during MTF/RLE2, reducing `[0, n)`
/// to an exact 1-vertex interval exchange on `[N_0, n)` before Two-Stacks.
fn run_arm_c(
    hdr: &BlockHeaderInfo,
    br: &mut BitReader<'_>,
) -> (Vec<u8>, bool, usize, usize, usize, usize, Stats) {
    let p = hdr.orig_ptr as i32;
    let c0 = hdr.c0;

    // Online exit map covering `[0, x)` as contiguous `ExitSeg`s in exact increasing `x_start` order!
    let mut segs: Vec<ExitSeg> = Vec::new();

    let mut x = 0i32;
    let mut q_c0 = 0i32;
    let mut k_init_c0 = 0i32;
    let mut seen_non_c0 = false;
    let mut ptr_0 = 0usize; // Strictly monotone cursor into `segs` for online `q_c0` lookup!
    let mut self_overlap_events = 0usize;
    let mut self_overlap_laps = 0usize;
    let mut mark_is_c0 = false;
    let mut mark_c0_q = -1i32;

    let (_total_syms, total_n) = hdr.stream_maximal_runs(br, |c, w_u32| {
        let w = w_u32 as i32;
        if !seen_non_c0 && c == c0 {
            // Initial `c_0` run `[0, k)`: fixed points `LF(u) = u`!
            segs.push(ExitSeg {
                x_start: x,
                len: w,
                target_row: -1,
                target_byte: c0,
                c0_steps: 0,
            });
            k_init_c0 += w;
            q_c0 += w;
            if x <= p && p < x + w {
                mark_is_c0 = true;
                mark_c0_q = p;
            }
            x += w;
            return;
        }
        seen_non_c0 = true;

        if c != c0 {
            segs.push(ExitSeg {
                x_start: x,
                len: w,
                target_row: x,
                target_byte: c,
                c0_steps: 0,
            });
            x += w;
            return;
        }

        // `c == c0` and `x >= k_init_c0` with `q_c0 < x` strictly!
        // Split around `p` if `p` lies in `[x, x + w)` so `p` itself is kept (never contracted into `S`).
        let mut emit_s_piece = |px: i32, pq: i32, pw: i32, is_mark: bool| {
            if is_mark {
                mark_is_c0 = true;
                mark_c0_q = pq;
                // `p` is a kept singleton in `K`: `exit(p) = (p, 0)`.
                segs.push(ExitSeg {
                    x_start: px,
                    len: 1,
                    target_row: px,
                    target_byte: c0,
                    c0_steps: 0,
                });
                return;
            }
            assert!(pq < px, "strict causality q < x violated");
            let d_shift = px - pq;
            if pq + pw > px {
                self_overlap_events += 1;
                self_overlap_laps += (pw / d_shift) as usize;
            }
            // Monotone cursor `ptr_0` locates `pq` inside `segs` (which already covers `[0, px)`).
            let mut cur_x = px;
            let mut cur_q = pq;
            let mut rem = pw;
            while rem > 0 {
                while ptr_0 < segs.len() && segs[ptr_0].x_start + segs[ptr_0].len <= cur_q {
                    ptr_0 += 1;
                }
                let src = segs[ptr_0];
                assert!(src.x_start <= cur_q && cur_q < src.x_start + src.len);
                let off = cur_q - src.x_start;
                let take = rem.min(src.len - off);
                segs.push(ExitSeg {
                    x_start: cur_x,
                    len: take,
                    target_row: src.target_row + off,
                    target_byte: src.target_byte,
                    c0_steps: src.c0_steps + 1,
                });
                cur_x += take;
                cur_q += take;
                rem -= take;
            }
        };

        if x <= p && p < x + w {
            let l = p - x;
            let r = w - 1 - l;
            if l > 0 {
                emit_s_piece(x, q_c0, l, false);
            }
            emit_s_piece(p, q_c0 + l, 1, true);
            if r > 0 {
                emit_s_piece(p + 1, q_c0 + l + 1, r, false);
            }
        } else {
            emit_s_piece(x, q_c0, w, false);
        }
        q_c0 += w;
        x += w;
    });

    assert_eq!(x as usize, total_n);
    let n0 = q_c0;
    let n = total_n as i32;

    // Edge cases:
    if p < k_init_c0 || n0 == n {
        // Marked cycle is the 1-cycle `(p)` on `c_0`, or entire block is `c_0^n`.
        return (
            vec![c0; total_n],
            false,
            0,
            0,
            self_overlap_events,
            self_overlap_laps,
            Stats::default(),
        );
    }
    if n0 == 0 {
        // `c_0` was unused; nothing to contract! Build ordinary 1-vertex graph on `[0, n)`.
        return (
            Vec::new(),
            false,
            total_n,
            0,
            self_overlap_events,
            self_overlap_laps,
            Stats::default(),
        );
    }

    // Helper: binary-search `segs` for a single row `r` (called at most once, only for `mark_c0_q`).
    let lookup_exit_row = |row: i32| -> (i32, u8, i32) {
        let idx = segs
            .binary_search_by(|seg| {
                if seg.x_start + seg.len <= row {
                    std::cmp::Ordering::Less
                } else if seg.x_start > row {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .expect("row in segs");
        let seg = segs[idx];
        let off = row - seg.x_start;
        (seg.target_row + off, seg.target_byte, seg.c0_steps)
    };

    // Determine the exact external input target `(in_target_row, in_c0_steps, in_tail_byte)`
    // in the reduced `[N_0, n)` graph:
    // - If `L[p] != c0`: `in_target_row = p`, `in_c0_steps = 0`, `in_tail_byte = L[p]`.
    // - If `L[p] == c0`: follow `LF(p) = mark_c0_q` through `exit` -> `(v_p, b_p, d_p)` with `+1` c0 step!
    let (in_target_row, in_c0_steps, in_tail_byte) = if !mark_is_c0 {
        let (tr, tb, steps) = lookup_exit_row(p);
        assert_eq!(tr, p);
        assert_eq!(steps, 0);
        (p, 0, tb)
    } else {
        assert!(mark_c0_q >= k_init_c0 && mark_c0_q < p);
        let (tr, tb, steps) = lookup_exit_row(mark_c0_q);
        assert!(tr >= k_init_c0 && tr < n0 && tb != c0);
        (tr, steps + 1, tb)
    };

    // Build exact reduced `V = 1` Graph on `[N_0, n)`!
    let mut book = Book::new();
    let mut g = Graph::new(1);

    // For every wire in `[N_0, n)`, record `(target_row, len, wire_id)` grouped by `target_byte`
    // so we can assemble `g.y` in exact F-order (increasing `target_row` within each letter `c > c0`)!
    let mut y_pieces: Vec<Vec<(i32, i32, i32)>> = vec![Vec::new(); 256];

    let mut ext_out_count = 0usize;
    let mut emit_x_piece = |target_row: i32, target_byte: u8, len: i32, c0_steps: i32| {
        // Check if this piece hits the mark `p` (either `target_row == p` when `p >= N_0`
        // and `c0_steps == 0`, OR `target_row == p` when `p < N_0` via a `c_0`-exit chain!).
        if target_row <= p && p < target_row + len {
            let l = p - target_row;
            let r = len - 1 - l;
            if l > 0 {
                let lbl = book.add_prefix_byte(c0, c0_steps, target_byte);
                let id = g.add(0, 0, l, lbl);
                g.x.push(id);
                y_pieces[usize::from(target_byte)].push((target_row, l, id));
            }
            // External output wire at `p`: label is `c0^{c0_steps}` (empty if `c0_steps == 0`)!
            let out_lbl = if c0_steps == 0 {
                0
            } else {
                book.add_repeat_byte(c0, c0_steps)
            };
            let out_id = g.add(0, !0, 1, out_lbl);
            g.x.push(out_id);
            ext_out_count += 1;
            if r > 0 {
                let lbl = book.add_prefix_byte(c0, c0_steps, target_byte);
                let id = g.add(0, 0, r, lbl);
                g.x.push(id);
                y_pieces[usize::from(target_byte)].push((target_row + l + 1, r, id));
            }
        } else {
            let lbl = book.add_prefix_byte(c0, c0_steps, target_byte);
            let id = g.add(0, 0, len, lbl);
            g.x.push(id);
            y_pieces[usize::from(target_byte)].push((target_row, len, id));
        }
    };

    // Walk `segs` covering `[N_0, n)` (skipping everything `< N_0`, splitting any straddling seg at `N_0`).
    for &seg in &segs {
        let seg_end = seg.x_start + seg.len;
        if seg_end <= n0 {
            continue;
        }
        let skip = (n0 - seg.x_start).max(0);
        let len = seg.len - skip;
        let trow = seg.target_row + skip;
        emit_x_piece(trow, seg.target_byte, len, seg.c0_steps);
    }
    assert_eq!(
        ext_out_count, 1,
        "must have exactly one external output mark"
    );

    // Add the single external input wire at `(in_target_row, 1)` inside `y_pieces[in_tail_byte]`!
    let in_lbl = book.add_prefix_byte(c0, in_c0_steps, in_tail_byte);
    let in_id = g.add(!0, 0, 1, in_lbl);
    y_pieces[usize::from(in_tail_byte)].push((in_target_row, 1, in_id));

    // Assemble `g.y` in exact F-order: for each letter `c > c0`, sort `y_pieces[c]` by `target_row`
    // (note: pieces with `target_row >= N_0` are already monotone; only pieces targeting `[k, N_0)`
    // can interleave out of arrival order when two `c_0`-runs exit into different halves of `[k, N_0)`).
    for &c in &hdr.seq_to_unseq[1..hdr.alpha] {
        let bucket = &mut y_pieces[usize::from(c)];
        bucket.sort_unstable_by_key(|&(trow, _, _)| trow);
        for &(_, _, id) in bucket.iter() {
            g.y.push(id);
        }
    }

    let init_wires = g.a.len();
    let res = solve_graph(g, book, false);
    let pre_rle1 = expand_single_mark(&res, total_n);
    (
        pre_rle1,
        true,
        (n - n0) as usize,
        init_wires,
        self_overlap_events,
        self_overlap_laps,
        res.stats,
    )
}

/// Decode every block in a pinned `.bz2` file across Reference (`mibz2`), Arm A, Arm B, and Arm C,
/// asserting 100% byte-exact + CRC-exact parity and Arm A/B isomorphism on every block.
pub fn check_corpus(corpus_name: &str, data: &[u8]) -> Vec<BlockMetrics> {
    let ref_plain = mibz2::decode(data).expect("mibz2 reference decode");
    let mut arm_a_plain = Vec::with_capacity(ref_plain.len());
    let mut arm_b_plain = Vec::with_capacity(ref_plain.len());
    let mut arm_c_plain = Vec::with_capacity(ref_plain.len());

    let mut metrics = Vec::new();
    let mut pos = 0usize;
    let mut block_idx = 0usize;
    let kernels = Kernels::detect();

    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh", "valid bzip2 stream header");
        let level = u32::from(data[pos + 3] - b'0');
        assert!((1..=9).contains(&level));

        let mut ref_br = Bits::at(data, 8 * (pos as u64 + 4));
        let mut own_br = BitReader::new(data, 8 * (pos as u64 + 4));

        loop {
            let magic = own_br.read_bits(48);
            if magic == END_MAGIC {
                let _stream_crc = own_br.read_bits(32);
                match read_item(&mut ref_br, level, Vec::new()).expect("ref end") {
                    Item::End(_) => {}
                    Item::Block(_) => panic!("stream end desync"),
                }
                break;
            }
            assert_eq!(magic, BLOCK_MAGIC, "block magic");
            let ref_block = match read_item(&mut ref_br, level, Vec::new()).expect("ref block") {
                Item::Block(b) => b,
                Item::End(_) => panic!("block desync"),
            };

            let hdr = BlockHeaderInfo::read(&mut own_br);
            assert_eq!(hdr.crc, ref_block.crc);
            assert_eq!(hdr.orig_ptr, ref_block.orig_ptr);

            // Save bit position right after header so both Arm B and Arm C decode straight from
            // the raw Huffman bitstream with ZERO `syms` vector!
            let huff_start_bit = own_br.bit_pos;

            // Arm A: Staged baseline
            let (a_pre, runs_cap127, maximal_runs_a, a_res) = run_arm_a(&ref_block);
            let mut a_out = Vec::new();
            unrle_scalar(&a_pre, &mut a_out, 0).expect("Arm A RLE1");
            assert_eq!(crc32(&a_out, kernels), hdr.crc, "Arm A CRC mismatch");
            arm_a_plain.extend_from_slice(&a_out);

            // Arm B: Shifted-Tape Streaming Front + Online c_0-Overlay
            let mut br_b = BitReader::new(data, huff_start_bit);
            let (
                b_pre,
                huff_syms_b,
                n_b,
                c0_runs,
                c0_rows,
                first_byte_is_c0,
                c0_strict_causal,
                y_tape_entries,
                b_res,
                online_c0_contacts,
                _online_c0_f,
                _online_c0_b,
            ) = run_arm_b(&hdr, &mut br_b);
            assert_eq!(
                huff_syms_b,
                ref_block.syms.len(),
                "Huffman symbol count parity"
            );
            assert_eq!(b_pre, a_pre, "Arm B pre-RLE1 byte mismatch");
            let mut b_out = Vec::new();
            unrle_scalar(&b_pre, &mut b_out, 0).expect("Arm B RLE1");
            assert_eq!(crc32(&b_out, kernels), hdr.crc, "Arm B CRC mismatch");
            assert_eq!(b_out, a_out);
            arm_b_plain.extend_from_slice(&b_out);

            // Exact edge-by-edge Round-0 AND multi-round structural isomorphism check between Arm A and Arm B:
            a_res
                .round0
                .as_ref()
                .expect("Arm A r0")
                .assert_isomorphic_single_mark(b_res.round0.as_ref().expect("Arm B r0"));
            let isomorphic = a_res.stats == b_res.stats;
            assert!(
                isomorphic,
                "Arm A and Arm B stats diverged on {} block {}: {:?} vs {:?}",
                corpus_name, block_idx, a_res.stats, b_res.stats
            );

            // Arm C: Online c_0-Exterior Contraction E(c_0)
            let mut br_c = BitReader::new(data, huff_start_bit);
            let (c_pre_raw, c_active, c_reduced_n, c_init_wires, c_self_ev, c_self_laps, c_stats) =
                run_arm_c(&hdr, &mut br_c);
            let c_pre = if !c_active && c_pre_raw.is_empty() {
                b_pre.clone()
            } else {
                c_pre_raw
            };
            assert_eq!(
                c_pre, a_pre,
                "Arm C pre-RLE1 byte mismatch on {} block {}",
                corpus_name, block_idx
            );
            let mut c_out = Vec::new();
            unrle_scalar(&c_pre, &mut c_out, 0).expect("Arm C RLE1");
            assert_eq!(crc32(&c_out, kernels), hdr.crc, "Arm C CRC mismatch");
            arm_c_plain.extend_from_slice(&c_out);

            // Advance `own_br` to end of block (matching `br_b` and `ref_br`).
            assert_eq!(br_b.bit_pos, br_c.bit_pos);
            assert_eq!(br_b.bit_pos, ref_br.bit_pos());
            own_br.bit_pos = br_b.bit_pos;

            metrics.push(BlockMetrics {
                corpus: corpus_name.to_string(),
                block_idx,
                n: n_b,
                alpha: hdr.alpha,
                huff_syms: huff_syms_b,
                runs_cap127,
                maximal_runs: maximal_runs_a,
                c0_byte: hdr.c0,
                c0_runs,
                c0_rows,
                first_byte_is_c0,
                c0_strict_causal,
                arm_a_stats: a_res.stats,
                arm_b_online_c0_contacts: online_c0_contacts,
                arm_b_y_tape_entries: y_tape_entries,
                arm_b_isomorphic_to_a: isomorphic,
                arm_c_active: c_active,
                arm_c_reduced_n: c_reduced_n,
                arm_c_initial_wires: c_init_wires,
                arm_c_self_overlap_events: c_self_ev,
                arm_c_self_overlap_laps: c_self_laps,
                arm_c_stats: if c_active { c_stats } else { b_res.stats },
            });
            block_idx += 1;
        }
        pos = own_br.bit_pos.div_ceil(8) as usize;
    }

    assert_eq!(arm_a_plain, ref_plain, "Arm A full stream mismatch");
    assert_eq!(arm_b_plain, ref_plain, "Arm B full stream mismatch");
    assert_eq!(arm_c_plain, ref_plain, "Arm C full stream mismatch");
    metrics
}
