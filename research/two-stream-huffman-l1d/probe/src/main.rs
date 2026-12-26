#![forbid(unsafe_code)]
//! Exact empirical analyzer for compact u16 B=10 Huffman root LUTs and two-block L1d residency.
//! Cross-checks every block's decoded symbol stream against `mibz2::block::read_item`.

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use std::collections::HashMap;
use std::env;
use std::fs;

const MAX_GROUPS: usize = 6;
const MAX_SELECTORS: usize = 18002;
const MAX_ALPHA: usize = 258;
const MAX_CODE_LEN: usize = 23;
const GROUP: usize = 50;

#[derive(Clone)]
struct RawBlock {
    idx: usize,
    n_groups: usize,
    n_sel: usize,
    alpha: usize,
    eob: u16,
    used_groups: u8,
    selectors: Vec<u8>,
    runs: Vec<(u8, u32)>,
    lens: Vec<Vec<u8>>,
    data_start_bit: u64,
    syms: Vec<u16>,
}

#[derive(Clone)]
struct Canonical {
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; MAX_ALPHA],
    min_len: u32,
    max_len: u32,
    alpha: usize,
    eob: u16,
    /// Map symbol -> canonical rank ordered by (code_len, symbol) for top-K experiment
    freq_rank: [u16; MAX_ALPHA],
}

impl Canonical {
    fn build(lens: &[u8], eob: u16) -> Self {
        let alpha = lens.len();
        let mut min_len = 32u32;
        let mut max_len = 0u32;
        let mut sym_len = [0u8; MAX_ALPHA];
        for (i, &l) in lens.iter().enumerate() {
            let l = l as u32;
            sym_len[i] = l as u8;
            if l > max_len {
                max_len = l;
            }
            if l < min_len {
                min_len = l;
            }
        }
        let mut counts = [0i32; MAX_CODE_LEN];
        for &l in lens {
            counts[l as usize] += 1;
        }
        let mut limit = [0i32; MAX_CODE_LEN];
        let mut base = [0i32; MAX_CODE_LEN];
        let mut pos = [0usize; MAX_CODE_LEN];
        let mut perm = [0u16; MAX_ALPHA];
        let mut acc = 0i32;
        for i in 1..MAX_CODE_LEN {
            base[i] = acc;
            pos[i] = acc as usize;
            acc += counts[i];
        }
        for (j, &l) in lens.iter().enumerate() {
            let lu = l as usize;
            let idx = pos[lu];
            perm[idx] = j as u16;
            pos[lu] = idx + 1;
        }
        let mut vec = 0i32;
        let mut base_adj = [0i32; MAX_CODE_LEN];
        for i in min_len as usize..=max_len as usize {
            base_adj[i] = vec - base[i];
            vec += counts[i];
            limit[i] = vec - 1;
            vec <<= 1;
        }
        let base = base_adj;
        let mut freq_rank = [255u16; MAX_ALPHA];
        for (r, &s) in perm[..alpha].iter().enumerate() {
            freq_rank[s as usize] = r as u16;
        }
        Self { limit, base, perm, sym_len, min_len, max_len, alpha, eob, freq_rank }
    }

    fn decode_one(&self, br: &mut Bits) -> Result<u16, &'static str> {
        let mut zn = self.min_len;
        let mut zvec = br.bits(zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            if zn > 20 {
                return Err("code too long");
            }
            zvec = (zvec << 1) | br.bits(1) as i32;
        }
        let idx = zvec - self.base[zn as usize];
        if idx < 0 || idx as usize >= self.alpha {
            return Err("bad code");
        }
        Ok(self.perm[idx as usize])
    }

    /// Look up the root table entry for a `bits`-wide window `w`, returning (symbols_emitted, bits_consumed, is_slow)
    /// For a canonical Huffman code, we can simulate any root encoding directly by decoding greedily from `w`.
    fn decode_prefix_chain(&self, w: u32, root_bits: u32, max_k: usize) -> (Vec<u16>, u32) {
        let mut out = Vec::new();
        let mut pos = 0u32;
        while out.len() < max_k && pos < root_bits {
            let rem = root_bits - pos;
            let mut matched = None;
            for zn in self.min_len..=rem.min(self.max_len) {
                let code = ((w >> (root_bits - pos - zn)) & ((1 << zn) - 1)) as i32;
                if code <= self.limit[zn as usize] {
                    let idx = code - self.base[zn as usize];
                    if idx >= 0 && (idx as usize) < self.alpha {
                        matched = Some((self.perm[idx as usize], zn));
                    }
                    break;
                }
            }
            let Some((s, zn)) = matched else { break };
            if s == self.eob || s == 256 {
                break;
            }
            out.push(s);
            pos += zn;
        }
        (out, pos)
    }
}

fn parse_block(data: &[u8], start_bit: u64, idx: usize) -> Option<(RawBlock, u64)> {
    let mut br = Bits::at(data, start_bit);
    let magic = ((br.bits(24) as u64) << 24) | (br.bits(24) as u64);
    if magic != BLOCK_MAGIC {
        return None;
    }
    let _crc = ((br.bits(16) as u32) << 16) | (br.bits(16) as u32);
    let _rand = br.bits(1);
    let _orig = br.bits(24);
    let in_use16 = br.bits(16);
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if (in_use16 & (1 << (15 - i))) != 0 {
            n_in_use += br.bits(16).count_ones() as usize;
        }
    }
    let alpha = n_in_use + 2;
    let eob = (alpha - 1) as u16;
    let n_groups = br.bits(3) as usize;
    let n_sel = br.bits(15) as usize;
    let mut pos_mtf = [0u8, 1, 2, 3, 4, 5];
    let mut selectors = Vec::with_capacity(n_sel);
    let mut used_groups = 0u8;
    for _ in 0..n_sel {
        let mut j = 0usize;
        while br.bits(1) != 0 {
            j += 1;
        }
        let g = pos_mtf[j];
        for k in (1..=j).rev() {
            pos_mtf[k] = pos_mtf[k - 1];
        }
        pos_mtf[0] = g;
        selectors.push(g);
        used_groups |= 1 << g;
    }
    let mut runs: Vec<(u8, u32)> = Vec::new();
    for &g in &selectors {
        if let Some(last) = runs.last_mut() {
            if last.0 == g {
                last.1 += 1;
                continue;
            }
        }
        runs.push((g, 1));
    }
    let mut lens = Vec::with_capacity(n_groups);
    for _ in 0..n_groups {
        let mut curr = br.bits(5) as i32;
        let mut gl = Vec::with_capacity(alpha);
        for _ in 0..alpha {
            loop {
                if br.bits(1) == 0 {
                    break;
                }
                if br.bits(1) == 0 {
                    curr += 1;
                } else {
                    curr -= 1;
                }
            }
            gl.push(curr as u8);
        }
        lens.push(gl);
    }
    let data_start_bit = br.bit_pos();
    let canon: Vec<Canonical> = lens.iter().map(|gl| Canonical::build(gl, eob)).collect();
    let mut syms = Vec::new();
    let mut g_idx = 0usize;
    let mut g_pos = 0usize;
    loop {
        if g_pos == 0 {
            if g_idx >= n_sel {
                return None;
            }
            g_pos = GROUP;
        }
        let g = selectors[g_idx] as usize;
        g_pos -= 1;
        if g_pos == 0 {
            g_idx += 1;
        }
        let s = canon[g].decode_one(&mut br).ok()?;
        syms.push(s);
        if s == eob {
            break;
        }
    }
    let next_bit = br.bit_pos();
    // Cross-check against mibz2::block::read_item
    let mut br_chk = Bits::at(data, start_bit);
    let Ok(Item::Block(mb)) = read_item(&mut br_chk, 9, Vec::new()) else {
        panic!("mibz2 failed to read block {idx}");
    };
    let mb_syms: Vec<u16> = mb.syms.iter().map(|x| *x).collect();
    assert_eq!(syms.len(), mb_syms.len(), "block {idx} sym len mismatch");
    assert_eq!(syms, mb_syms, "block {idx} sym content mismatch");
    Some((
        RawBlock {
            idx,
            n_groups,
            n_sel,
            alpha,
            eob,
            used_groups,
            selectors,
            runs,
            lens,
            data_start_bit,
            syms,
        },
        next_bit,
    ))
}

#[derive(Clone, Copy, Debug)]
enum Scheme {
    /// Shipped: B=10 u32 (4 KiB/table), K=3 any byte < 256
    U32B10K3,
    /// B=10 u32 (4 KiB/table), K=2 any byte < 256
    U32B10K2,
    /// L84 rescue: B=9 u32 (2 KiB/table), K=3 any byte < 256
    U32B9K3,
    /// U16-A: B=10 u16 (2 KiB/table), K=1(0..256), K=2(0..32,0..32), K=3(0..8,0..8,0..8)
    U16A,
    /// U16-A2: B=10 u16, K=2(0..32,0..32), K=3(0..16,0..8,0..8)
    U16A2_0,
    /// U16-A2b: B=10 u16, K=2(0..32,0..32), K=3(0..8,0..8,0..16)
    U16A2_2,
    /// U16-A-freq: B=10 u16, K=2(freq_rank < 32), K=3(freq_rank < 8)
    U16AFreq,
    /// U16-B (zero bits 4..5, no `and 15`): B=10 u16, K=1(0..256), K=2(0..16,0..16), no K=3
    U16BNoAnd,
    /// U16-B-freq: same as U16-B with freq_rank < 16
    U16BFreqNoAnd,
    /// U16-C: B=10 u16, K=1(0..256), K=2(0..32,0..32), no K=3
    U16CNoK3,
    /// U16-D: B=10 u16, K=1(0..256), K=2(0..16,0..16), K=3(0..8,0..8,0..8) -> 4-bit s0,s1 spare
    /// Also try B=9 u16 (1 KiB/table), K=1(0..256), K=2(0..32,0..32), K=3(0..8,0..8,0..8)
    U16B9,
    /// U16-E: B=10 u16, K=1(0..256), K=2(0..64,0..32), no K=3 (16 bits: 1+6+5+4=16 -> no room for K=1, skip)
    /// Hybrid U16-K2(0..32,0..32) + K3(0..16,0..4,0..4) (10 bits!)
    U16A16_4_4,
    /// Hybrid U16-K2(0..32,0..32) + K3(0..4,0..4,0..16)
    U16A4_4_16,
    /// Hybrid: B=10 u16 when `multi`, B=9 u16 when `!multi` (1 KiB/table!)
    U16AB10OrB9,
}

#[derive(Default, Clone)]
struct Stats {
    syms: u64,
    lookups: u64,
    slow: u64,
    k1: u64,
    k2: u64,
    k3: u64,
    demoted_k3_to_k2: u64,
    demoted_k2_to_k1: u64,
    demoted_k3_to_k1: u64,
    table_bytes: u64,
    blocks: u64,
}

impl Scheme {
    fn root_bits(self, multi: bool) -> u32 {
        match self {
            Scheme::U32B9K3 | Scheme::U16B9 => 9,
            Scheme::U16AB10OrB9 => if multi { 10 } else { 9 },
            _ => 10,
        }
    }
    fn entry_bytes(self) -> usize {
        match self {
            Scheme::U32B10K3 | Scheme::U32B10K2 | Scheme::U32B9K3 => 4,
            _ => 2,
        }
    }
    fn ok_k2(self, s0: u16, s1: u16, c: &Canonical) -> bool {
        match self {
            Scheme::U32B10K3 | Scheme::U32B10K2 | Scheme::U32B9K3 => s0 < 256 && s1 < 256,
            Scheme::U16A | Scheme::U16A2_0 | Scheme::U16A2_2 | Scheme::U16CNoK3
            | Scheme::U16B9 | Scheme::U16A16_4_4 | Scheme::U16A4_4_16 | Scheme::U16AB10OrB9 => {
                s0 < 32 && s1 < 32
            }
            Scheme::U16AFreq => c.freq_rank[s0 as usize] < 32 && c.freq_rank[s1 as usize] < 32,
            Scheme::U16BNoAnd => s0 < 16 && s1 < 16,
            Scheme::U16BFreqNoAnd => c.freq_rank[s0 as usize] < 16 && c.freq_rank[s1 as usize] < 16,
        }
    }
    fn ok_k3(self, s0: u16, s1: u16, s2: u16, c: &Canonical) -> bool {
        match self {
            Scheme::U32B10K3 | Scheme::U32B9K3 => s0 < 256 && s1 < 256 && s2 < 256,
            Scheme::U32B10K2 | Scheme::U16BNoAnd | Scheme::U16BFreqNoAnd | Scheme::U16CNoK3 => false,
            Scheme::U16A | Scheme::U16B9 | Scheme::U16AB10OrB9 => s0 < 8 && s1 < 8 && s2 < 8,
            Scheme::U16A2_0 => s0 < 16 && s1 < 8 && s2 < 8,
            Scheme::U16A2_2 => s0 < 8 && s1 < 8 && s2 < 16,
            Scheme::U16AFreq => {
                c.freq_rank[s0 as usize] < 8
                    && c.freq_rank[s1 as usize] < 8
                    && c.freq_rank[s2 as usize] < 8
            }
            Scheme::U16A16_4_4 => s0 < 16 && s1 < 4 && s2 < 4,
            Scheme::U16A4_4_16 => s0 < 4 && s1 < 4 && s2 < 16,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Scheme::U32B10K3 => "u32_b10_k3 (ship)",
            Scheme::U32B10K2 => "u32_b10_k2",
            Scheme::U32B9K3 => "u32_b9_k3 (L84)",
            Scheme::U16A => "u16_A(k2<32,k3<8)",
            Scheme::U16A2_0 => "u16_A2(16,8,8)",
            Scheme::U16A2_2 => "u16_A2(8,8,16)",
            Scheme::U16AFreq => "u16_A_freq",
            Scheme::U16BNoAnd => "u16_B_noand(k2<16)",
            Scheme::U16BFreqNoAnd => "u16_Bf_noand(k2<16)",
            Scheme::U16CNoK3 => "u16_C(k2<32,nok3)",
            Scheme::U16B9 => "u16_b9(k2<32,k3<8)",
            Scheme::U16A16_4_4 => "u16_A(16,4,4)",
            Scheme::U16A4_4_16 => "u16_A(4,4,16)",
            Scheme::U16AB10OrB9 => "u16_A_b10|b9",
        }
    }
}

/// Exact 8-way set-associative 32 KiB LRU cache simulator (64 B lines, 64 sets).
struct L1dSim {
    tags: [[u64; 8]; 64],
    lru: [[u8; 8]; 64],
    hits: u64,
    misses: u64,
}

impl L1dSim {
    fn new() -> Self {
        Self { tags: [[u64::MAX; 8]; 64], lru: [[0; 8]; 64], hits: 0, misses: 0 }
    }
    fn access(&mut self, addr: u64) {
        let line = addr >> 6;
        let set = (line as usize) & 63;
        let tag = line >> 6;
        for w in 0..8 {
            if self.tags[set][w] == tag {
                let old = self.lru[set][w];
                for x in 0..8 {
                    if self.lru[set][x] < old {
                        self.lru[set][x] += 1;
                    }
                }
                self.lru[set][w] = 0;
                self.hits += 1;
                return;
            }
        }
        // miss: evict way with max lru (or empty)
        let mut victim = 0usize;
        for w in 0..8 {
            if self.tags[set][w] == u64::MAX {
                victim = w;
                break;
            }
            if self.lru[set][w] > self.lru[set][victim] {
                victim = w;
            }
        }
        let old = self.lru[set][victim];
        for x in 0..8 {
            if x != victim && self.lru[set][x] <= old {
                self.lru[set][x] = self.lru[set][x].saturating_add(1);
            }
        }
        self.tags[set][victim] = tag;
        self.lru[set][victim] = 0;
        self.misses += 1;
    }
}

/// Replay a block's exact bit stream under `scheme`, optionally logging `(table_id, entry_idx)`
/// for L1d simulation.
fn replay_block(
    data: &[u8],
    blk: &RawBlock,
    canon: &[Canonical],
    scheme: Scheme,
    stats: &mut Stats,
    trace: Option<&mut Vec<(u8, u16)>>,
) {
    let mut trace = trace;
    let mut br = Bits::at(data, blk.data_start_bit);
    let total_syms = blk.syms.len();
    let mut sym_i = 0usize;
    let mut sel_i = 0usize;
    let mut rem_in_run = 0usize;
    let mut cur_g = 0usize;

    let build_pairs = blk.n_sel >= 64;
    let build_triples = blk.n_sel >= 1024;
    let multi = build_pairs && canon.iter().enumerate().any(|(g, c)| {
        (blk.used_groups >> g) & 1 != 0 && 2 * c.min_len <= scheme.root_bits(true)
    });
    let used_n = blk.used_groups.count_ones() as u64;
    stats.table_bytes += used_n * (1u64 << scheme.root_bits(multi)) * scheme.entry_bytes() as u64;
    stats.blocks += 1;

    // Precompute root table lengths/entries per active group for fast exact lookup
    let rb = scheme.root_bits(multi);
    let rlen = 1usize << rb;
    let mut entries: Vec<Vec<(u8, u32)>> = vec![Vec::new(); blk.n_groups];
    for g in 0..blk.n_groups {
        if (blk.used_groups >> g) & 1 == 0 {
            continue;
        }
        let c = &canon[g];
        let mut tbl = vec![(0u8, 0u32); rlen];
        let max_k = if build_triples && build_pairs { 3 } else if build_pairs { 2 } else { 1 };
        for w in 0..rlen {
            let (chain, consumed) = c.decode_prefix_chain(w as u32, rb, max_k);
            if chain.is_empty() || chain[0] >= 256 {
                tbl[w] = (0, 0);
                continue;
            }
            let s0 = chain[0];
            let l0 = c.sym_len[s0 as usize] as u32;
            if chain.len() == 3 && scheme.ok_k3(s0, chain[1], chain[2], c) {
                tbl[w] = (3, consumed);
            } else if chain.len() >= 2 && scheme.ok_k2(s0, chain[1], c) {
                let l01 = l0 + c.sym_len[chain[1] as usize] as u32;
                tbl[w] = (2, l01);
            } else {
                tbl[w] = (1, l0);
            }
        }
        entries[g] = tbl;
    }

    // Track demotions vs full U32B10K3
    let full_max_k = if build_triples && build_pairs { 3 } else if build_pairs { 2 } else { 1 };

    let mut syms_left_in_blk = total_syms;
    let mut bit_pos = blk.data_start_bit;
    let data_bits = data.len() as u64 * 8;
    while sel_i < blk.runs.len() && sym_i < total_syms {
        cur_g = blk.runs[sel_i].0 as usize;
        rem_in_run = blk.runs[sel_i].1 as usize * GROUP;
        sel_i += 1;
        let c = &canon[cur_g];
        let tbl = &entries[cur_g];
        while rem_in_run > 0 && sym_i < total_syms {
            // peek rb bits
            let mut br_p = Bits::at(data, bit_pos);
            let avail = data_bits.saturating_sub(bit_pos);
            let w = if avail >= rb as u64 {
                br_p.bits(rb)
            } else {
                let mut x = 0u32;
                for _ in 0..avail {
                    x = (x << 1) | br_p.bits(1);
                }
                x << (rb as u64 - avail)
            };
            if let Some(ref mut tr) = trace {
                tr.push((cur_g as u8, w as u16));
            }
            let (cnt, consumed) = tbl[w as usize];
            let max_here = rem_in_run.min(syms_left_in_blk);
            if cnt == 0 || (cnt as usize) > max_here {
                // slow path or end-of-run partial: decode 1 symbol canonically
                let mut br_s = Bits::at(data, bit_pos);
                let s = c.decode_one(&mut br_s).unwrap();
                assert_eq!(s, blk.syms[sym_i]);
                bit_pos = br_s.bit_pos();
                if cnt == 0 {
                    stats.slow += 1;
                } else {
                    stats.k1 += 1;
                }
                stats.lookups += 1;
                sym_i += 1;
                rem_in_run -= 1;
                syms_left_in_blk -= 1;
                if s == blk.eob {
                    return;
                }
            } else {
                // check demotion if comparing against full K
                let (full_chain, _) = c.decode_prefix_chain(w, rb, full_max_k);
                let fc = full_chain.iter().take_while(|&&x| x < 256).count().min(max_here);
                if fc == 3 && cnt == 2 {
                    stats.demoted_k3_to_k2 += 1;
                } else if fc == 3 && cnt == 1 {
                    stats.demoted_k3_to_k1 += 1;
                } else if fc == 2 && cnt == 1 {
                    stats.demoted_k2_to_k1 += 1;
                }
                match cnt {
                    1 => stats.k1 += 1,
                    2 => stats.k2 += 1,
                    3 => stats.k3 += 1,
                    _ => unreachable!(),
                }
                stats.lookups += 1;
                bit_pos += consumed as u64;
                sym_i += cnt as usize;
                rem_in_run -= cnt as usize;
                syms_left_in_blk -= cnt as usize;
            }
        }
    }
    let _ = &mut br;
}

fn scan_corpus(path: &str, max_blocks: usize) -> (Vec<u8>, Vec<RawBlock>) {
    let data = fs::read(path).unwrap();
    let total_bits = data.len() as u64 * 8;
    let mut bit = (0..total_bits - 48)
        .find(|&i| {
            let mut br = Bits::at(&data, i);
            ((br.bits(24) as u64) << 24) | (br.bits(24) as u64) == BLOCK_MAGIC
        })
        .unwrap();
    let mut blocks = Vec::new();
    let mut idx = 0usize;
    while bit + 48 < total_bits && blocks.len() < max_blocks {
        let mut br = Bits::at(&data, bit);
        let magic = ((br.bits(24) as u64) << 24) | (br.bits(24) as u64);
        if magic == 0x1772_4538_5090 {
            bit = (br.bit_pos() + 32).div_ceil(8) * 8;
            if bit + 48 >= total_bits {
                break;
            }
            continue;
        }
        if magic != BLOCK_MAGIC {
            bit += 1;
            continue;
        }
        if let Some((blk, next)) = parse_block(&data, bit, idx) {
            if blk.n_sel >= 64 {
                blocks.push(blk);
            }
            bit = next;
            idx += 1;
        } else {
            break;
        }
    }
    (data, blocks)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: huff-u16-probe <file.bz2> [max_blocks]");
        std::process::exit(1);
    }
    let path = &args[1];
    let max_blocks: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10_000);
    let (data, blocks) = scan_corpus(path, max_blocks);
    println!("corpus={path} blocks_ge64sel={} total_syms={}",
        blocks.len(), blocks.iter().map(|b| b.syms.len() as u64).sum::<u64>());

    // 1. Alphabet & K=2/K=3 symbol rank distribution
    let mut sym_hist = [0u64; MAX_ALPHA];
    let mut max_alpha = 0usize;
    let mut sum_alpha = 0u64;
    let mut sum_groups = 0u64;
    let mut sum_runs = 0u64;
    let mut sum_sel = 0u64;
    let mut single_grp_runs = 0u64;
    for b in &blocks {
        max_alpha = max_alpha.max(b.alpha);
        sum_alpha += b.alpha as u64;
        sum_groups += b.used_groups.count_ones() as u64;
        sum_runs += b.runs.len() as u64;
        sum_sel += b.n_sel as u64;
        single_grp_runs += b.runs.iter().filter(|r| r.1 == 1).count() as u64;
        for &s in &b.syms {
            sym_hist[s as usize] += 1;
        }
    }
    let tot_s: u64 = sym_hist.iter().sum();
    let lt8: u64 = sym_hist[..8].iter().sum();
    let lt16: u64 = sym_hist[..16].iter().sum();
    let lt32: u64 = sym_hist[..32].iter().sum();
    let runab: u64 = sym_hist[0] + sym_hist[1];
    println!(
        "mean_alpha={:.1} max_alpha={max_alpha} mean_used_groups={:.2} mean_sel={:.1} mean_runs={:.1} single_sel_runs={:.1}%",
        sum_alpha as f64 / blocks.len().max(1) as f64,
        sum_groups as f64 / blocks.len().max(1) as f64,
        sum_sel as f64 / blocks.len().max(1) as f64,
        sum_runs as f64 / blocks.len().max(1) as f64,
        100.0 * single_grp_runs as f64 / sum_runs.max(1) as f64
    );
    println!(
        "sym_cdf: runab(0..1)={:.2}% <8={:.2}% <16={:.2}% <32={:.2}%",
        100.0 * runab as f64 / tot_s.max(1) as f64,
        100.0 * lt8 as f64 / tot_s.max(1) as f64,
        100.0 * lt16 as f64 / tot_s.max(1) as f64,
        100.0 * lt32 as f64 / tot_s.max(1) as f64,
    );

    let schemes = [
        Scheme::U32B10K3,
        Scheme::U32B10K2,
        Scheme::U32B9K3,
        Scheme::U16A,
        Scheme::U16A2_0,
        Scheme::U16A2_2,
        Scheme::U16AFreq,
        Scheme::U16BNoAnd,
        Scheme::U16BFreqNoAnd,
        Scheme::U16CNoK3,
        Scheme::U16A16_4_4,
        Scheme::U16A4_4_16,
        Scheme::U16B9,
        Scheme::U16AB10OrB9,
    ];

    let all_canons: Vec<Vec<Canonical>> = blocks
        .iter()
        .map(|b| b.lens.iter().map(|gl| Canonical::build(gl, b.eob)).collect())
        .collect();

    println!("\n{:<22} {:>10} {:>7} {:>6} {:>6} {:>6} {:>6} {:>8} {:>7} {:>7} {:>7}",
        "scheme", "lookups", "sym/lk", "lk/sh", "slow%", "k2%", "k3%", "tblKiB/b", "d3>2%", "d3>1%", "d2>1%");
    let mut base_lookups = 0u64;
    for &sc in &schemes {
        let mut st = Stats::default();
        for (b, c) in blocks.iter().zip(all_canons.iter()) {
            replay_block(&data, b, c, sc, &mut st, None);
        }
        st.syms = tot_s;
        if base_lookups == 0 {
            base_lookups = st.lookups;
        }
        let lk = st.lookups.max(1) as f64;
        println!(
            "{:<22} {:>10} {:>7.3} {:>6.3} {:>5.2}% {:>5.1}% {:>5.1}% {:>8.1} {:>6.2}% {:>6.2}% {:>6.2}%",
            sc.name(),
            st.lookups,
            st.syms as f64 / lk,
            st.lookups as f64 / base_lookups.max(1) as f64,
            100.0 * st.slow as f64 / lk,
            100.0 * st.k2 as f64 / lk,
            100.0 * st.k3 as f64 / lk,
            st.table_bytes as f64 / (1024.0 * st.blocks.max(1) as f64),
            100.0 * st.demoted_k3_to_k2 as f64 / lk,
            100.0 * st.demoted_k3_to_k1 as f64 / lk,
            100.0 * st.demoted_k2_to_k1 as f64 / lk,
        );
    }

    // 2. Simulate 8-way 32 KiB L1d cache for single-stream vs two-stream lockstep!
    if blocks.len() >= 2 {
        println!("\n=== 8-way 32 KiB L1d table-miss simulation (plus 2x 1 KiB chunks + 2 KiB sub_lut/stack model) ===");
        let l1_schemes = [Scheme::U32B10K3, Scheme::U32B9K3, Scheme::U16A, Scheme::U16BNoAnd];
        for &sc in &l1_schemes {
            let mut tr_list = Vec::new();
            let pairs = blocks.len().min(40) / 2;
            for i in 0..(pairs * 2) {
                let mut tr = Vec::new();
                let mut st = Stats::default();
                replay_block(&data, &blocks[i], &all_canons[i], sc, &mut st, Some(&mut tr));
                tr_list.push(tr);
            }
            let eb = sc.entry_bytes() as u64;
            let b0_multi = blocks[0].n_sel >= 64 && all_canons[0].iter().any(|c| 2 * c.min_len <= sc.root_bits(true));
            let stride = (1u64 << sc.root_bits(b0_multi)) * eb;

            // Single-stream L1d misses
            let mut s1 = L1dSim::new();
            let mut acc1 = 0u64;
            for tr in &tr_list {
                for &(g, idx) in tr {
                    s1.access((g as u64) * stride + (idx as u64) * eb);
                    acc1 += 1;
                }
            }
            // Two-stream interleaved L1d misses (lane 0 base 0, lane 1 base 6*stride + 64B pad)
            let mut s2 = L1dSim::new();
            let mut acc2 = 0u64;
            let lane_stride = 6 * stride;
            for p in 0..pairs {
                let t0 = &tr_list[2 * p];
                let t1 = &tr_list[2 * p + 1];
                let m = t0.len().max(t1.len());
                // Also touch 2 KiB of hot stack/chunk state every 16 lookups to model realistic eviction
                for k in 0..m {
                    if k < t0.len() {
                        let (g, idx) = t0[k];
                        s2.access((g as u64) * stride + (idx as u64) * eb);
                        acc2 += 1;
                    }
                    if k < t1.len() {
                        let (g, idx) = t1[k];
                        s2.access(lane_stride + (g as u64) * stride + (idx as u64) * eb);
                        acc2 += 1;
                    }
                    if (k & 15) == 0 {
                        let c = ((k >> 4) & 31) as u64;
                        s2.access(0x10_0000 + c * 64);
                    }
                }
            }
            // Also check active-table footprint with 2 KiB stack pressure in 1-stream
            let _ = acc1;
            println!(
                "  {:<22} 1-stream L1d miss: {:>5.2}% ({}/{})  |  2-stream L1d miss: {:>5.2}% ({}/{})",
                sc.name(),
                100.0 * s1.misses as f64 / acc1.max(1) as f64,
                s1.misses,
                acc1,
                100.0 * s2.misses as f64 / acc2.max(1) as f64,
                s2.misses,
                acc2,
            );
        }
    }

    // 3. Exhaustive check of unused/zero-entry and high-code stats
    let mut g_counts: HashMap<usize, u64> = HashMap::new();
    for b in &blocks {
        *g_counts.entry(b.used_groups.count_ones() as usize).or_insert(0) += 1;
    }
    let mut keys: Vec<_> = g_counts.into_iter().collect();
    keys.sort();
    println!("\nused_groups_hist: {:?}", keys);
}
