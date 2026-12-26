//! Rust semantic twin for `lean/CfePriceAudit.lean` plus a pure-std bzip2 block
//! analyzer that tests the frozen `compressed-front-end` price/pairing/cache/
//! double-work assumptions directly on real `.bz2` corpora.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

// ---------------------------------------------------------------------------
// 1. Exact Lean 4 Semantic Twin (`lean/CfePriceAudit.lean`)
// ---------------------------------------------------------------------------

pub const L1D_BYTES: u64 = 64 * 8 * 64; // 32 KiB
pub const L2_BYTES: u64 = 1024 * 4 * 64; // 256 KiB
pub const L3_BYTES: u64 = 20480 * 16 * 64; // 20 MiB

pub const TREE_RAW_BYTES: u64 =
    1024 * 4 + 256 + 4356 * 2 + 24 * 4 + 24 * 4 + 258 * 2 + 4 + 4 + 1;
pub const TREE_BYTES: u64 = align_up_256(TREE_RAW_BYTES);
pub const ROOM_BYTES: u64 = 7 * TREE_BYTES + 18003 * 8;

pub const FULL_THRESHOLD: usize = 3200;
pub const MAX_SELECTORS: usize = 18002;
pub const DENSE_MAX_LITERALS_PCT: usize = 16;
pub const DENSE_FROM: usize = 10;
pub const DENSE_STRIPS: usize = 16_384;
pub const NARROW_STRIPS: usize = (1 << 16) / 3 - 1;
pub const OUTQ_CHUNK: usize = 1008;
pub const OUTQ_STRIDE: usize = 1024;
pub const OUTQ_CHUNKS_MAX: usize = 1024;

pub const fn align_up_256(n: u64) -> u64 {
    ((n + 255) / 256) * 256
}

pub const fn abs_diff(x: u64, y: u64) -> u64 {
    if x <= y { y - x } else { x - y }
}

pub const fn pair_cost(joint: u64, tail: u64, x: u64, y: u64) -> u64 {
    let mn = if x <= y { x } else { y };
    joint * mn + tail * abs_diff(x, y)
}

pub const fn expected_cost_bps(fast: u64, base: u64, penalty: u64, p_bps: u64) -> u64 {
    (10_000 - p_bps) * fast + p_bps * (penalty + base)
}

pub const fn pair_active_bytes(syms_a: u64, syms_b: u64, runs_a: u64, runs_b: u64) -> u64 {
    syms_a + syms_b + 12 * 4096 + (runs_a + runs_b) * 8
}

pub fn eval_pair_list(joint: u64, tail: u64, one: u64, xs: &[u64]) -> u64 {
    let mut sum = 0u64;
    let mut i = 0;
    while i + 1 < xs.len() {
        sum += pair_cost(joint, tail, xs[i], xs[i + 1]);
        i += 2;
    }
    if i < xs.len() {
        sum += one * xs[i];
    }
    sum
}

pub fn ols_no_intercept_xy(a: u64, b: u64, xs: &[u64]) -> (u64, u64, u64) {
    let sx: u64 = xs.iter().copied().sum();
    let sx2: u64 = xs.iter().map(|&x| x * x).sum();
    let sxy: u64 = xs.iter().map(|&x| x * (a * x + b)).sum();
    (sx, sx2, sxy)
}

// ---------------------------------------------------------------------------
// 2. Pure-std Bit Reader & Exact bzip2 Block Analyzer
// ---------------------------------------------------------------------------

struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: u64,
    total_bits: u64,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], start_bit: u64) -> Self {
        Self {
            data,
            bit_pos: start_bit,
            total_bits: (data.len() as u64) * 8,
        }
    }

    #[inline]
    fn bits(&mut self, n: u32) -> Option<u64> {
        if self.bit_pos + n as u64 > self.total_bits {
            return None;
        }
        let mut out = 0u64;
        let mut rem = n;
        while rem > 0 {
            let byte_idx = (self.bit_pos / 8) as usize;
            let bit_off = (self.bit_pos % 8) as u32;
            let take = rem.min(8 - bit_off);
            let byte = self.data[byte_idx] as u64;
            let shifted = (byte >> (8 - bit_off - take)) & ((1u64 << take) - 1);
            out = (out << take) | shifted;
            self.bit_pos += take as u64;
            rem -= take;
        }
        Some(out)
    }

    #[inline]
    fn bit1(&mut self) -> Option<u8> {
        self.bits(1).map(|v| v as u8)
    }

    #[inline]
    fn peek20(&self) -> u32 {
        let mut out = 0u32;
        let mut pos = self.bit_pos;
        let mut rem = 20u32;
        while rem > 0 && pos < self.total_bits {
            let byte_idx = (pos / 8) as usize;
            let bit_off = (pos % 8) as u32;
            let take = rem.min(8 - bit_off);
            let byte = self.data[byte_idx] as u32;
            let shifted = (byte >> (8 - bit_off - take)) & ((1u32 << take) - 1);
            out = (out << take) | shifted;
            pos += take as u64;
            rem -= take;
        }
        out << rem
    }
}

#[derive(Clone, Debug)]
struct HuffTable {
    min_len: usize,
    max_len: usize,
    limit: [i32; 24],
    base: [i32; 24],
    perm: Vec<u16>,
    alpha: usize,
    oversubscribed: bool,
    sub_cells_used: usize,
    eob_len: usize,
}

impl HuffTable {
    fn build(lens: &[u8]) -> Result<Self, String> {
        let alpha = lens.len();
        let min_len = *lens.iter().min().ok_or("empty lens")? as usize;
        let max_len = *lens.iter().max().ok_or("empty lens")? as usize;
        if min_len < 1 || max_len > 20 || !(3..=258).contains(&alpha) {
            return Err(format!("bad lens range {min_len}..={max_len}, alpha={alpha}"));
        }
        // Check Kraft sum for oversubscription
        let mut kraft = 0u64;
        let scale = 1u64 << max_len;
        for &l in lens {
            kraft += scale >> l;
        }
        let oversubscribed = kraft > scale;

        // Compute second-level cells needed by a 10-bit root table
        let mut counts = [0usize; 21];
        for &l in lens {
            counts[l as usize] += 1;
        }
        let mut root_sub_bits = [0u8; 1024];
        let mut code = 0u32;
        for l in 1..=max_len {
            let n = counts[l];
            for _ in 0..n {
                if l > 10 {
                    let r = (code >> (l - 10)) as usize;
                    if r < 1024 {
                        let d = (l - 10) as u8;
                        if d > root_sub_bits[r] {
                            root_sub_bits[r] = d;
                        }
                    }
                }
                code += 1;
            }
            code <<= 1;
        }
        let sub_cells_used: usize = root_sub_bits
            .iter()
            .filter(|&&d| d > 0)
            .map(|&d| 1usize << d)
            .sum();

        let mut perm = Vec::with_capacity(alpha);
        for l in min_len..=max_len {
            for (s, &sl) in lens.iter().enumerate() {
                if sl as usize == l {
                    perm.push(s as u16);
                }
            }
        }
        let mut limit = [-1i32; 24];
        let mut base = [0i32; 24];
        let mut c = 0i32;
        let mut before = 0i32;
        for l in min_len..=max_len {
            let n = counts[l] as i32;
            base[l] = c - before;
            limit[l] = c + n - 1;
            c = (c + n) * 2;
            before += n;
        }
        let eob_len = lens[alpha - 1] as usize;
        Ok(Self {
            min_len,
            max_len,
            limit,
            base,
            perm,
            alpha,
            oversubscribed,
            sub_cells_used,
            eob_len,
        })
    }

    #[inline]
    fn decode(&self, br: &mut BitReader<'_>) -> Result<u16, String> {
        let bits = br.peek20();
        for l in self.min_len..=self.max_len {
            let v = (bits >> (20 - l)) as i32;
            if v <= self.limit[l] {
                let idx = v - self.base[l];
                if idx < 0 || idx as usize >= self.alpha {
                    return Err(format!("huff idx OOB: {idx} / {}", self.alpha));
                }
                br.bit_pos += l as u64;
                return Ok(self.perm[idx as usize]);
            }
        }
        Err("huff decode exhausted".into())
    }
}

#[derive(Clone, Debug)]
pub struct BlockStats {
    pub index: usize,
    pub level: u32,
    pub start_bit: u64,
    pub end_bit: u64,
    pub payload_bits: u64,
    pub alpha: usize,
    pub tables: usize,
    pub tables_used: usize,
    pub selectors: usize,
    pub selector_runs: usize,
    pub symbols: usize,
    pub literals: usize,
    pub digits: usize,
    pub rows: u64,
    pub retained_rows: u64,
    pub strips: usize,
    pub max_run_width: u64,
    pub rank_ge_32: usize,
    pub oversubscribed_tables: usize,
    pub over_1024_sub_cells: usize,
    pub over_4356_sub_cells: usize,
    pub max_sub_cells: usize,
    pub eob_le_10: bool,
    pub max_code_len: usize,
    pub outq_chunks_est: usize,
    pub admitted_dense: bool,
    pub dense_reject_reason: Option<&'static str>,
    pub short_of_rows_risk: bool,
}

impl BlockStats {
    pub fn is_full(&self) -> bool {
        self.symbols >= FULL_THRESHOLD
    }

    pub fn active_working_set_bytes(&self) -> u64 {
        self.symbols as u64
            + (self.tables_used as u64) * 4096
            + (self.selector_runs as u64) * 8
    }

    pub fn outq_bytes_est(&self) -> u64 {
        (self.outq_chunks_est as u64) * (OUTQ_STRIDE as u64) * 2
    }
}

/// Parses all bzip2 streams and blocks in `data`, returning exact per-block statistics.
pub fn parse_bz2_blocks(data: &[u8]) -> Result<Vec<BlockStats>, String> {
    let mut blocks = Vec::new();
    let mut bit_pos = 0u64;
    let total_bits = (data.len() as u64) * 8;

    while bit_pos + 32 <= total_bits {
        // Align to byte boundary between concatenated streams
        if bit_pos % 8 != 0 {
            bit_pos += 8 - (bit_pos % 8);
        }
        let pos = (bit_pos / 8) as usize;
        if pos + 4 > data.len() {
            break;
        }
        if &data[pos..pos + 3] != b"BZh" {
            return Err(format!("bad stream magic at byte {pos}"));
        }
        let level_byte = data[pos + 3];
        if !(b'1'..=b'9').contains(&level_byte) {
            return Err(format!("bad block level byte {level_byte} at byte {pos}"));
        }
        let level = (level_byte - b'0') as u32;
        let max_len = 100_000usize * level as usize;
        let mut br = BitReader::new(data, bit_pos + 32);

        loop {
            let start_bit = br.bit_pos;
            let magic = br.bits(48).ok_or("EOF reading block magic")?;
            if magic == 0x1772_4538_5090 {
                // End-of-stream magic + 32-bit combined CRC
                let _combined_crc = br.bits(32).ok_or("EOF reading stream CRC")?;
                bit_pos = br.bit_pos;
                break;
            }
            if magic != 0x3141_5926_5359 {
                return Err(format!("bad block magic {magic:#x} at bit {start_bit}"));
            }
            let _crc = br.bits(32).ok_or("EOF reading CRC")?;
            let rand = br.bits(1).ok_or("EOF reading rand")?;
            if rand != 0 {
                return Err("randomised block unsupported".into());
            }
            let _orig_ptr = br.bits(24).ok_or("EOF reading orig_ptr")?;

            // In-use bitmap
            let mut in_use = [false; 256];
            let hi = br.bits(16).ok_or("EOF reading hi bitmap")? as u16;
            let mut n_in_use = 0usize;
            for h in 0..16 {
                if (hi & (0x8000 >> h)) != 0 {
                    let lo = br.bits(16).ok_or("EOF reading lo bitmap")? as u16;
                    for l in 0..16 {
                        if (lo & (0x8000 >> l)) != 0 {
                            in_use[h * 16 + l] = true;
                            n_in_use += 1;
                        }
                    }
                }
            }
            if n_in_use == 0 {
                return Err("empty in_use bitmap".into());
            }
            let alpha = n_in_use + 2;
            let eob = (alpha - 1) as u16;

            let n_groups = br.bits(3).ok_or("EOF reading n_groups")? as usize;
            let n_selectors = br.bits(15).ok_or("EOF reading n_selectors")? as usize;
            if !(2..=6).contains(&n_groups) || n_selectors == 0 {
                return Err("bad groups/selectors".into());
            }

            let mut order = [0u8, 1, 2, 3, 4, 5];
            let mut selectors = Vec::with_capacity(n_selectors.min(MAX_SELECTORS));
            let mut used = [false; 6];
            let mut selector_runs = 0usize;
            let mut prev_sel = 255u8;
            for i in 0..n_selectors {
                let mut j = 0usize;
                while br.bit1().ok_or("EOF reading selector")? == 1 {
                    j += 1;
                    if j >= n_groups {
                        return Err("selector >= n_groups".into());
                    }
                }
                if i < MAX_SELECTORS {
                    let v = order[j];
                    for k in (1..=j).rev() {
                        order[k] = order[k - 1];
                    }
                    order[0] = v;
                    selectors.push(v);
                    used[v as usize] = true;
                    if v != prev_sel {
                        selector_runs += 1;
                        prev_sel = v;
                    }
                }
            }

            let mut tables = Vec::with_capacity(n_groups);
            let mut oversubscribed_tables = 0usize;
            let mut over_1024_sub_cells = 0usize;
            let mut over_4356_sub_cells = 0usize;
            let mut max_sub_cells = 0usize;
            let mut max_code_len = 0usize;
            let mut eob_le_10 = false;
            for g in 0..n_groups {
                let mut cur = br.bits(5).ok_or("EOF reading start len")? as i32;
                let mut lens = vec![0u8; alpha];
                for slot in &mut lens {
                    loop {
                        if !(1..=20).contains(&cur) {
                            return Err(format!("code len out of range: {cur}"));
                        }
                        if br.bit1().ok_or("EOF reading len bit")? == 0 {
                            break;
                        }
                        let down = br.bit1().ok_or("EOF reading len dir")?;
                        cur += if down == 0 { 1 } else { -1 };
                    }
                    *slot = cur as u8;
                }
                let t = HuffTable::build(&lens)?;
                if used[g] {
                    if t.oversubscribed {
                        oversubscribed_tables += 1;
                    }
                    if t.sub_cells_used > 1024 {
                        over_1024_sub_cells += 1;
                    }
                    if t.sub_cells_used > 4356 {
                        over_4356_sub_cells += 1;
                    }
                    max_sub_cells = max_sub_cells.max(t.sub_cells_used);
                    max_code_len = max_code_len.max(t.max_len);
                    if t.eob_len <= 10 {
                        eob_le_10 = true;
                    }
                }
                tables.push(t);
            }
            let tables_used = used.iter().filter(|&&u| u).count();
            let payload_start = br.bit_pos;

            // Decode symbols, tracking exact literal ranks, run widths, strips, and retained rows
            let mut symbols = 0usize;
            let mut literals = 0usize;
            let mut digits = 0usize;
            let mut rows = 0u64;
            let mut retained_rows = 0u64;
            let mut strips = 0usize;
            let mut max_run_width = 0u64;
            let mut rank_ge_32 = 0usize;
            let mut run_bytes = [0u64; 256];
            let mut thin_rows = [0u64; 256];
            let mut strip_count = [0usize; 256];
            let mut mtf: Vec<u8> = (0..n_in_use).map(|i| i as u8).collect();

            let mut cur_table_idx = selectors[0] as usize;
            let mut group_pos = 0usize;
            let mut group_no = 0usize;
            let mut pending_run = 0u64;
            let mut run_shift = 0u32;

            let flush_run = |w: u64,
                             byte_idx: u8,
                             rows: &mut u64,
                             retained_rows: &mut u64,
                             strips: &mut usize,
                             max_run_width: &mut u64,
                             thin_rows: &mut [u64; 256],
                             strip_count: &mut [usize; 256],
                             run_bytes: &mut [u64; 256]| {
                *rows += w;
                run_bytes[byte_idx as usize] += w;
                if w > *max_run_width {
                    *max_run_width = w;
                }
                if w <= 16 {
                    *retained_rows += w;
                    thin_rows[byte_idx as usize] += w;
                } else {
                    *strips += 1;
                    strip_count[byte_idx as usize] += 1;
                }
            };

            let mut last_byte = 0u8;
            loop {
                if group_pos == 0 {
                    if group_no >= selectors.len() {
                        return Err("ran out of selectors".into());
                    }
                    cur_table_idx = selectors[group_no] as usize;
                    group_no += 1;
                    group_pos = 50;
                }
                group_pos -= 1;
                let sym = tables[cur_table_idx].decode(&mut br)?;
                if sym == eob {
                    if pending_run > 0 {
                        flush_run(
                            pending_run,
                            last_byte,
                            &mut rows,
                            &mut retained_rows,
                            &mut strips,
                            &mut max_run_width,
                            &mut thin_rows,
                            &mut strip_count,
                            &mut run_bytes,
                        );
                    }
                    break;
                }
                symbols += 1;
                if sym == 0 {
                    digits += 1;
                    pending_run += 1u64 << run_shift;
                    run_shift += 1;
                } else if sym == 1 {
                    digits += 1;
                    pending_run += 2u64 << run_shift;
                    run_shift += 1;
                } else {
                    if pending_run > 0 {
                        flush_run(
                            pending_run,
                            last_byte,
                            &mut rows,
                            &mut retained_rows,
                            &mut strips,
                            &mut max_run_width,
                            &mut thin_rows,
                            &mut strip_count,
                            &mut run_bytes,
                        );
                        run_shift = 0;
                    }
                    let rank = (sym - 1) as usize;
                    if rank >= 32 {
                        rank_ge_32 += 1;
                    }
                    let b = mtf[rank];
                    for k in (1..=rank).rev() {
                        mtf[k] = mtf[k - 1];
                    }
                    mtf[0] = b;
                    last_byte = b;
                    literals += 1;
                    pending_run = 1;
                }
            }
            let end_bit = br.bit_pos;
            let payload_bits = end_bit - payload_start;

            // Estimate OutQ chunk count: each byte needs ceil(thin_rows[c] / 1008) chunks (min 1 if >0)
            let outq_chunks_est: usize = thin_rows
                .iter()
                .map(|&r| if r == 0 { 0 } else { ((r as usize) + OUTQ_CHUNK - 1) / OUTQ_CHUNK })
                .sum();

            // Exact `kern/src/dense.rs` admission check (lines 243-256)
            let dense_most_strips = if literals * DENSE_FROM >= max_len {
                DENSE_STRIPS
            } else {
                NARROW_STRIPS
            };
            let dense_reject_reason = if symbols < FULL_THRESHOLD {
                Some("tiny(<3200)")
            } else if literals * 100 > max_len * DENSE_MAX_LITERALS_PCT {
                Some("literals>16%*max_len")
            } else if strips > dense_most_strips {
                Some("strips>limit")
            } else if outq_chunks_est >= OUTQ_CHUNKS_MAX {
                Some("chunks>=1024")
            } else {
                None
            };
            let admitted_dense = dense_reject_reason.is_none();
            let short_of_rows_risk = rows < 65_536;

            blocks.push(BlockStats {
                index: blocks.len(),
                level,
                start_bit,
                end_bit,
                payload_bits,
                alpha,
                tables: n_groups,
                tables_used,
                selectors: n_selectors,
                selector_runs,
                symbols,
                literals,
                digits,
                rows,
                retained_rows,
                strips,
                max_run_width,
                rank_ge_32,
                oversubscribed_tables,
                over_1024_sub_cells,
                over_4356_sub_cells,
                max_sub_cells,
                eob_le_10,
                max_code_len,
                outq_chunks_est,
                admitted_dense,
                dense_reject_reason,
                short_of_rows_risk,
            });
        }
        let _ = pos;
    }

    Ok(blocks)
}

// ---------------------------------------------------------------------------
// 3. Pairing & 10-Worker Makespan Simulation
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct PairingReport {
    pub name: &'static str,
    pub mean_loop_k: f64,
    pub mean_imbalance_pct: f64,
    pub max_imbalance: u64,
    pub wall_x4_w10_ms: f64,
}

pub fn eval_pairing_strategy(
    blocks: &[BlockStats],
    joint: f64,
    tail: f64,
    lit: f64,
    one: f64,
    one_lit: f64,
    pairs: &[(usize, usize)],
    unpaired: &[usize],
) -> (f64, f64, u64) {
    let n_full = blocks.iter().filter(|b| b.is_full()).count().max(1) as f64;
    let mut total = 0.0;
    let mut total_imb = 0.0;
    let mut total_sym = 0.0;
    let mut max_imb = 0u64;
    for &(i, j) in pairs {
        let a = blocks[i].symbols as u64;
        let b = blocks[j].symbols as u64;
        let la = blocks[i].literals as f64;
        let lb = blocks[j].literals as f64;
        let mn = a.min(b) as f64;
        let imb = abs_diff(a, b);
        total += joint * mn + tail * (imb as f64) + lit * (la + lb);
        total_imb += imb as f64;
        total_sym += (a + b) as f64;
        max_imb = max_imb.max(imb);
    }
    for &i in unpaired {
        let a = blocks[i].symbols as f64;
        let la = blocks[i].literals as f64;
        total += one * a + one_lit * la;
        total_sym += a;
    }
    let mean_k = total / n_full / 1e3;
    let imb_pct = if total_sym > 0.0 {
        100.0 * total_imb / total_sym
    } else {
        0.0
    };
    (mean_k, imb_pct, max_imb)
}

pub fn pair_indices_sequential(indices: &[usize]) -> (Vec<(usize, usize)>, Vec<usize>) {
    let mut pairs = Vec::new();
    let mut unpaired = Vec::new();
    let mut i = 0;
    while i + 1 < indices.len() {
        pairs.push((indices[i], indices[i + 1]));
        i += 2;
    }
    if i < indices.len() {
        unpaired.push(indices[i]);
    }
    (pairs, unpaired)
}

/// Windowed pairing: within each window of `win` full blocks, sort by symbol count
/// and pair adjacent sizes (strictly optimal inside each window by the Lean
/// rearrangement theorem `pairCost_sorted_le_cross1`).
pub fn pair_indices_windowed(
    blocks: &[BlockStats],
    indices: &[usize],
    win: usize,
) -> (Vec<(usize, usize)>, Vec<usize>) {
    let mut pairs = Vec::new();
    let mut unpaired = Vec::new();
    for chunk in indices.chunks(win) {
        let mut v = chunk.to_vec();
        v.sort_by_key(|&idx| blocks[idx].symbols);
        let (p, u) = pair_indices_sequential(&v);
        pairs.extend(p);
        unpaired.extend(u);
    }
    (pairs, unpaired)
}

/// Simulates `pairing.py` 10-worker x4 makespan with exact per-block symbol/literal counts.
pub fn simulate_w10_makespan_ms(
    full_blocks: &[&BlockStats],
    stop_at_2w: bool,
    joint: f64,
    tail: f64,
    lit: f64,
    one: f64,
    one_lit: f64,
    head_cost: f64,
    other_cost: f64,
    rate_ms_per_k: f64,
    workers: usize,
    copies: usize,
) -> f64 {
    let mut stream: Vec<&BlockStats> = Vec::with_capacity(full_blocks.len() * copies);
    for _ in 0..copies {
        stream.extend_from_slice(full_blocks);
    }
    let mut heap: BinaryHeap<Reverse<u64>> = (0..workers).map(|_| Reverse(0)).collect();
    let mut i = 0usize;
    let mut end = 0.0f64;
    // Track exact times via fixed-point (nanocycles? just scale by 1000)
    while i < stream.len() {
        let Reverse(t_scaled) = heap.pop().unwrap();
        let t = t_scaled as f64 / 1000.0;
        let left = stream.len() - i;
        let do_pair = left >= 2 && (!stop_at_2w || left > 2 * workers);
        let (k, c) = if do_pair {
            let a = stream[i];
            let b = stream[i + 1];
            let mn = a.symbols.min(b.symbols) as f64;
            let imb = abs_diff(a.symbols as u64, b.symbols as u64) as f64;
            let lits = (a.literals + b.literals) as f64;
            (2, 2.0 * other_cost + 2.0 * head_cost + joint * mn + tail * imb + lit * lits)
        } else {
            let a = stream[i];
            (1, other_cost + head_cost + one * a.symbols as f64 + one_lit * a.literals as f64)
        };
        i += k;
        let nt = t + c;
        if nt > end {
            end = nt;
        }
        heap.push(Reverse((nt * 1000.0).round() as u64));
    }
    end * rate_ms_per_k / 1e3 / (stream.len() as f64 / workers as f64)
}

// ---------------------------------------------------------------------------
// 4. Ordinary Least Squares (Pure Rust Gaussian Elimination)
// ---------------------------------------------------------------------------

pub fn solve_ols(x: &[Vec<f64>], y: &[f64]) -> Vec<f64> {
    let m = x[0].len();
    let mut a = vec![vec![0.0f64; m + 1]; m];
    for (row, &yi) in x.iter().zip(y.iter()) {
        for r in 0..m {
            for c in 0..m {
                a[r][c] += row[r] * row[c];
            }
            a[r][m] += row[r] * yi;
        }
    }
    // Gauss-Jordan elimination with partial pivoting
    for col in 0..m {
        let mut piv = col;
        for r in (col + 1)..m {
            if a[r][col].abs() > a[piv][col].abs() {
                piv = r;
            }
        }
        a.swap(col, piv);
        let d = a[col][col];
        if d.abs() < 1e-18 {
            continue;
        }
        for c in col..=m {
            a[col][c] /= d;
        }
        for r in 0..m {
            if r != col {
                let f = a[r][col];
                for c in col..=m {
                    a[r][c] -= f * a[col][c];
                }
            }
        }
    }
    (0..m).map(|r| a[r][m]).collect()
}

pub fn loocv_errors(x: &[Vec<f64>], y: &[f64]) -> (f64, f64) {
    let n = x.len();
    let mut max_err = 0.0f64;
    let mut sq_sum = 0.0f64;
    for skip in 0..n {
        let tx: Vec<Vec<f64>> = x
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != skip)
            .map(|(_, r)| r.clone())
            .collect();
        let ty: Vec<f64> = y
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != skip)
            .map(|(_, &v)| v)
            .collect();
        let c = solve_ols(&tx, &ty);
        let pred: f64 = x[skip].iter().zip(c.iter()).map(|(xi, ci)| xi * ci).sum();
        let err = (pred - y[skip]).abs();
        if err > max_err {
            max_err = err;
        }
        sq_sum += err * err;
    }
    (max_err, (sq_sum / n as f64).sqrt())
}

// ---------------------------------------------------------------------------
// 5. Semantic-Twin & Corpus Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twin_matches_lean_constants_and_identities() {
        assert_eq!(L1D_BYTES, 32_768);
        assert_eq!(L2_BYTES, 262_144);
        assert_eq!(L3_BYTES, 20_971_520);
        assert_eq!(TREE_RAW_BYTES, 13_781);
        assert_eq!(TREE_BYTES, 13_824);
        assert_eq!(ROOM_BYTES, 240_792);
        assert!(2 * ROOM_BYTES > L2_BYTES);
        assert!(pair_active_bytes(104_353, 109_120, 806, 806) == 275_521);
        assert!(pair_active_bytes(104_353, 109_120, 806, 806) > L2_BYTES);

        // Exhaustive check of imbalance decomposition & sorted optimality on grid
        for &(joint, tail) in &[(500u64, 401u64), (468, 443)] {
            for x in [0u64, 1, 50, 3200, 104353] {
                for y in [0u64, 1, 50, 3200, 109120] {
                    assert_eq!(pair_cost(joint, tail, x, y), pair_cost(joint, tail, y, x));
                    assert_eq!(
                        2 * pair_cost(joint, tail, x, y),
                        joint * (x + y) + (2 * tail - joint) * abs_diff(x, y)
                    );
                }
            }
            for &(a, b, c, d) in &[
                (100u64, 200, 300, 400),
                (3200, 3200, 100000, 100000),
                (80000, 95000, 140000, 220000),
            ] {
                let opt = pair_cost(joint, tail, a, b) + pair_cost(joint, tail, c, d);
                let c1 = pair_cost(joint, tail, a, c) + pair_cost(joint, tail, b, d);
                let c2 = pair_cost(joint, tail, a, d) + pair_cost(joint, tail, b, c);
                assert!(opt <= c1);
                assert!(opt <= c2);
                if b < c && joint < 2 * tail {
                    assert!(opt < c1);
                }
            }
        }
    }

    #[test]
    fn twin_matches_lean_tiny_block_poison_and_breakeven() {
        for l in [10_000u64, 100_000, 500_000] {
            for s in [0u64, 100, 3200, 11_170, 11_171, 50_000, l] {
                if s > l {
                    continue;
                }
                assert_eq!(
                    pair_cost(468, 443, l, s),
                    401 * l + (42 * l + 25 * s)
                );
                let beats_one = pair_cost(468, 443, l, s) < 401 * (l + s);
                assert_eq!(beats_one, 21 * l < 188 * s);
                assert!(pair_cost(500, 401, l, s) <= 401 * (l + s));
            }
        }
    }

    #[test]
    fn twin_matches_lean_fallback_and_stop_rule_caps() {
        for p in 0..=10_000u64 {
            assert_eq!(expected_cost_bps(756, 1494, 756, p) < 10_000 * 1494, p < 4940);
            assert_eq!(
                expected_cost_bps(756, 1494, 756, p) <= 10_000 * (1494 - 600),
                p <= 923
            );
            assert_eq!(expected_cost_bps(314, 699, 314, p) < 10_000 * 699, p < 5508);
            assert_eq!(expected_cost_bps(438, 795, 438, p) < 10_000 * 795, p < 4491);
            assert_eq!(expected_cost_bps(9227, 56677, 9227, p) < 10_000 * 56677, p < 8373);
        }
    }

    #[test]
    fn twin_matches_lean_ols_no_intercept_bias() {
        let xs = [80_000u64, 90_000, 100_000, 200_000, 220_000];
        let (a, b) = (4u64, 30_000u64);
        let (sx, sx2, sxy) = ols_no_intercept_xy(a, b, &xs);
        assert_eq!(sxy, a * sx2 + b * sx);
        let x_threshold = sx2 / sx;
        // Below threshold -> underpredicts; above threshold -> overpredicts
        let x_small = x_threshold - 1;
        assert!(x_small * sxy < (a * x_small + b) * sx2);
        let x_large = x_threshold + 1;
        assert!((a * x_large + b) * sx2 < x_large * sxy);
    }

    #[test]
    fn twin_reproduces_wikidata_block_counts_if_present() {
        let path = "/home/antigravity/shared-corpora/wikidata.bz2";
        if let Ok(data) = std::fs::read(path) {
            let blocks = parse_bz2_blocks(&data).expect("parse wikidata.bz2");
            assert_eq!(blocks.len(), 431);
            let full: Vec<_> = blocks.iter().filter(|b| b.is_full()).collect();
            assert_eq!(full.len(), 233);
            let full_syms: usize = full.iter().map(|b| b.symbols).sum();
            let all_syms: usize = blocks.iter().map(|b| b.symbols).sum();
            let ratio = full_syms as f64 / all_syms as f64;
            assert!((ratio - 0.99968).abs() < 0.0001, "ratio={ratio}");
            // Exact match with census-wikidata.txt: 232 of 431 taken by dense front
            let dense_taken = blocks.iter().filter(|b| b.admitted_dense).count();
            assert_eq!(dense_taken, 232, "expected 232 dense-admitted blocks on wikidata");
            // Check exact symbol/literal count on block 73 (FACTS.md: 104,353 syms, 64,630 literals)
            assert_eq!(blocks[73].symbols, 104_353);
            assert_eq!(blocks[73].literals, 64_630);
        }
    }

    #[test]
    fn twin_reproduces_huffman_mean_fit_if_present() {
        let wpath = "/home/antigravity/shared-corpora/wikidata.bz2";
        let ppath = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../compressed-front-end/results/huffman-mean-prices.txt"
        );
        if let (Ok(data), Ok(prices_txt)) = (std::fs::read(wpath), std::fs::read_to_string(ppath)) {
            let blocks = parse_bz2_blocks(&data).unwrap();
            let full: Vec<&BlockStats> = blocks.iter().filter(|b| b.is_full()).collect();
            let at = |idx: usize| full.iter().position(|b| b.index == idx).unwrap();

            let mut ship_x = Vec::new();
            let mut ship_y = Vec::new();
            let mut lean_x = Vec::new();
            let mut lean_y = Vec::new();
            for line in prices_txt.lines() {
                let f: Vec<&str> = line.split_whitespace().collect();
                if f.len() > 3 && f[2] == "now" && f[1] == "r6" {
                    let cyc: f64 = f[3].parse().unwrap();
                    if let Some(rest) = f[0].strip_prefix("ship-m") {
                        let b = full[at(rest.parse().unwrap())];
                        ship_x.push(vec![b.symbols as f64, b.literals as f64]);
                        ship_y.push(cyc);
                    } else if let Some(rest) = f[0].strip_prefix("lean-m") {
                        let k = at(rest.parse().unwrap());
                        let (a, b) = (full[k], full[k + 1]);
                        lean_x.push(vec![
                            a.symbols.min(b.symbols) as f64,
                            abs_diff(a.symbols as u64, b.symbols as u64) as f64,
                            (a.literals + b.literals) as f64,
                        ]);
                        lean_y.push(cyc);
                    }
                }
            }
            let cs = solve_ols(&ship_x, &ship_y);
            assert!((cs[0] - 5.15).abs() < 0.02, "ship c0={}", cs[0]);
            assert!((cs[1] - 0.88).abs() < 0.02, "ship c1={}", cs[1]);
            let cl = solve_ols(&lean_x, &lean_y);
            assert!((cl[0] - 4.68).abs() < 0.02, "lean c0={}", cl[0]);
            assert!((cl[1] - 4.43).abs() < 0.02, "lean c1={}", cl[1]);
            assert!((cl[2] - 0.45).abs() < 0.02, "lean c2={}", cl[2]);
        }
    }

    #[test]
    fn twin_parses_secondary_corpora_including_full_256_alphabet() {
        for &(path, expected_blocks) in &[
            ("/home/antigravity/shared-corpora/cargo.bz2", 39usize),
            ("/home/antigravity/shared-corpora/librustc_driver.bz2", 170),
            ("/home/antigravity/shared-corpora/text.bz2", 35),
        ] {
            if let Ok(data) = std::fs::read(path) {
                let blocks = parse_bz2_blocks(&data).unwrap_or_else(|e| panic!("{path}: {e}"));
                assert_eq!(blocks.len(), expected_blocks, "{path}");
                // Every pair in secondary corpora overflows 256 KiB L2
                let full: Vec<_> = blocks.iter().filter(|b| b.is_full()).collect();
                for pair in full.chunks_exact(2) {
                    let ws = pair_active_bytes(
                        pair[0].symbols as u64,
                        pair[1].symbols as u64,
                        pair[0].selector_runs as u64,
                        pair[1].selector_runs as u64,
                    );
                    assert!(ws > L2_BYTES, "{path} pair unexpectedly fit L2: {ws}");
                }
            }
        }
    }
}
