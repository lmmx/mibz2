//! Exact safe-Rust Huffman census (`A1` & `A3`) over all 431 blocks of `corpora/wikidata.bz2`.
//! Parses bzip2 block headers, canonical Huffman tables, and selectors directly from the bitstream.
//! Measures exact `syms/lookup`, pair hit rate, slow-path rate, and table-build entries for:
//!   - `B=10 u32` (shipped)
//!   - `B=9  u32` (24 KiB for 2 blocks)
//!   - `B=10 u16` (s1<32, s2<16 pairs; 24 KiB for 2 blocks)
//!   - `B=9  u16` (12 KiB for 2 blocks)
//! Plus `A3` selector-run length histogram (`>= 200, 300, 500` syms).

use std::path::Path;

struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: u64,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }
    fn remaining(&self) -> u64 {
        (self.data.len() as u64 * 8).saturating_sub(self.bit_pos)
    }
    fn read(&mut self, n: u32) -> Option<u64> {
        if n == 0 {
            return Some(0);
        }
        if self.remaining() < n as u64 {
            return None;
        }
        let mut out = 0u64;
        for _ in 0..n {
            let byte = self.data[(self.bit_pos >> 3) as usize];
            let bit = (byte >> (7 - (self.bit_pos & 7))) & 1;
            out = (out << 1) | bit as u64;
            self.bit_pos += 1;
        }
        Some(out)
    }
    fn peek(&self, n: u32) -> u64 {
        let mut out = 0u64;
        for i in 0..n {
            let p = self.bit_pos + i as u64;
            let bit = if (p >> 3) < self.data.len() as u64 {
                (self.data[(p >> 3) as usize] >> (7 - (p & 7))) & 1
            } else {
                0
            };
            out = (out << 1) | bit as u64;
        }
        out
    }
    fn skip(&mut self, n: u32) {
        self.bit_pos += n as u64;
    }
}

#[derive(Clone)]
struct CanonTable {
    lens: Vec<u8>,
    perm: Vec<u16>,
    base: [i32; 24],
    limit: [i32; 24],
    min_l: u32,
    max_l: u32,
    eob: u16,
    lut_cnt: Vec<u8>,
    lut_len: Vec<u8>,
    lut_s1: Vec<u16>,
    lut_bits: u32,
    build_entries: usize,
    pair_hits: u64,
    single_hits: u64,
    slow_hits: u64,
    lookups: u64,
    syms: u64,
}

impl CanonTable {
    fn build(lens: Vec<u8>, lut_bits: u32, u16_pack: bool) -> Self {
        let alpha = lens.len();
        let eob = (alpha - 1) as u16;
        let mut counts = [0i32; 24];
        let mut min_l = 23u32;
        let mut max_l = 0u32;
        for &l in &lens {
            let lu = l as usize;
            counts[lu] += 1;
            min_l = min_l.min(l as u32);
            max_l = max_l.max(l as u32);
        }
        let mut base = [0i32; 24];
        let mut pos = [0usize; 24];
        let mut acc = 0i32;
        for i in 1..24 {
            base[i] = acc;
            pos[i] = acc as usize;
            acc += counts[i];
        }
        let mut perm = vec![0u16; alpha];
        for (j, &l) in lens.iter().enumerate() {
            let lu = l as usize;
            perm[pos[lu]] = j as u16;
            pos[lu] += 1;
        }
        let mut limit = [0i32; 24];
        let mut v = 0i32;
        for i in min_l as usize..=max_l as usize {
            v += counts[i];
            limit[i] = v - 1;
            v <<= 1;
        }
        for i in min_l as usize + 1..=max_l as usize {
            base[i] = ((limit[i - 1] + 1) << 1) - base[i];
        }
        let lut_size = 1usize << lut_bits;
        let mut lut_cnt = vec![0u8; lut_size];
        let mut lut_len = vec![0u8; lut_size];
        let mut lut_s1 = vec![0u16; lut_size];
        let mut a = 0i64;
        let mut filled = 0usize;
        for zn in min_l..=max_l.min(lut_bits) {
            let hi = (limit[zn as usize] as i64).min((1i64 << zn) - 1);
            let sh = (lut_bits - zn) as usize;
            for p in a..=hi {
                let idx = (p as i32) - base[zn as usize];
                let sym = perm[idx as usize];
                let lo_i = (p as usize) << sh;
                let hi_i = ((p + 1) as usize) << sh;
                if sym <= 255 && sym != eob {
                    lut_cnt[lo_i..hi_i].fill(1);
                    lut_len[lo_i..hi_i].fill(zn as u8);
                    lut_s1[lo_i..hi_i].fill(sym);
                }
                filled = hi_i;
            }
            a = 2 * a.max(hi + 1);
        }
        // Build pairs
        let mask = lut_size - 1;
        let mut build_entries = lut_size;
        let max_l1 = lut_bits.saturating_sub(min_l);
        if max_l1 >= min_l {
            for w in 0..filled {
                if lut_cnt[w] != 1 {
                    continue;
                }
                let s1 = lut_s1[w];
                let l1 = lut_len[w] as u32;
                if l1 > max_l1 {
                    continue;
                }
                if u16_pack && s1 >= 32 {
                    continue;
                }
                let idx2 = (w << l1) & mask;
                if lut_cnt[idx2] != 1 {
                    continue;
                }
                let s2 = lut_s1[idx2];
                let l2 = lut_len[idx2] as u32;
                if l1 + l2 > lut_bits {
                    continue;
                }
                if u16_pack && s2 >= 16 {
                    continue;
                }
                lut_cnt[w] = 2;
                lut_len[w] = (l1 + l2) as u8;
                build_entries += 1;
            }
        }
        Self {
            lens,
            perm,
            base,
            limit,
            min_l,
            max_l,
            eob,
            lut_cnt,
            lut_len,
            lut_s1,
            lut_bits,
            build_entries,
            pair_hits: 0,
            single_hits: 0,
            slow_hits: 0,
            lookups: 0,
            syms: 0,
        }
    }

    fn decode_slow(&self, br: &mut BitReader) -> u16 {
        let mut zn = self.min_l as usize;
        let mut zvec = br.read(zn as u32).unwrap() as i32;
        while zvec > self.limit[zn] {
            zn += 1;
            zvec = (zvec << 1) | (br.read(1).unwrap() as i32);
        }
        self.perm[(zvec - self.base[zn]) as usize]
    }
}

#[derive(Default)]
struct ModeStats {
    syms: u64,
    lookups: u64,
    pairs: u64,
    singles: u64,
    slow: u64,
    build_entries: u64,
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

fn main() {
    let data = std::fs::read("corpora/wikidata.bz2").expect("read wikidata.bz2");
    let open_ids = load_open_ids(Path::new("research/cost-map/results/block-costs.tsv"));
    let mut br = BitReader::new(&data);

    let magic = br.read(32).unwrap();
    assert_eq!(magic & 0xFFFF_FF00, 0x425A_6800);

    let mut modes = [
        ModeStats::default(), // 0: B=10 u32
        ModeStats::default(), // 1: B=9  u32
        ModeStats::default(), // 2: B=10 u16
        ModeStats::default(), // 3: B=9  u16
    ];
    let configs = [(10u32, false), (9, false), (10, true), (9, true)];

    let mut blk_id = 0usize;
    let mut sel_runs_total = 0u64;
    let mut sel_groups_total = 0u64;
    let mut sel_ge200_runs = 0u64;
    let mut sel_ge200_syms = 0u64;
    let mut sel_ge300_runs = 0u64;
    let mut sel_ge300_syms = 0u64;
    let mut sel_ge500_runs = 0u64;
    let mut sel_ge500_syms = 0u64;
    let mut total_syms_open = 0u64;
    let mut open_blks = 0usize;

    loop {
        if br.remaining() < 48 {
            break;
        }
        let hdr = br.read(48).unwrap();
        if hdr == 0x1772_4538_5090 {
            br.skip(32); // stream crc
            let rem = (8 - (br.bit_pos & 7)) & 7;
            br.skip(rem as u32);
            if br.remaining() >= 32 {
                let next_m = br.peek(32);
                if (next_m & 0xFFFF_FF00) == 0x425A_6800 {
                    br.skip(32);
                    continue;
                }
            }
            break;
        }
        assert_eq!(hdr, 0x3141_5926_5359, "bad block magic at blk {blk_id}");
        br.skip(32); // crc
        let _rand = br.read(1).unwrap();
        let _orig = br.read(24).unwrap();
        let in_use_16 = br.read(16).unwrap();
        let mut n_in_use = 0usize;
        for i in 0..16 {
            if (in_use_16 & (1 << (15 - i))) != 0 {
                let m = br.read(16).unwrap();
                n_in_use += m.count_ones() as usize;
            }
        }
        let alpha = n_in_use + 2;
        let eob = (alpha - 1) as u16;
        let n_groups = br.read(3).unwrap() as usize;
        let n_sel = br.read(15).unwrap() as usize;
        let mut mtf_pos = [0u8, 1, 2, 3, 4, 5];
        let mut sels = Vec::with_capacity(n_sel);
        for _ in 0..n_sel {
            let mut j = 0usize;
            while br.read(1).unwrap() == 1 {
                j += 1;
            }
            let v = mtf_pos[j];
            for k in (1..=j).rev() {
                mtf_pos[k] = mtf_pos[k - 1];
            }
            mtf_pos[0] = v;
            sels.push(v as usize);
        }
        let mut all_lens = Vec::with_capacity(n_groups);
        for _ in 0..n_groups {
            let mut curr = br.read(5).unwrap() as i32;
            let mut lens = Vec::with_capacity(alpha);
            for _ in 0..alpha {
                loop {
                    if br.read(1).unwrap() == 0 {
                        break;
                    }
                    if br.read(1).unwrap() == 0 {
                        curr += 1;
                    } else {
                        curr -= 1;
                    }
                }
                lens.push(curr as u8);
            }
            all_lens.push(lens);
        }

        let start_bit = br.bit_pos;
        let is_open = blk_id < open_ids.len() && open_ids[blk_id];
        if is_open {
            open_blks += 1;
        }

        let mut end_bit = start_bit;
        for (mi, &(lb, u16p)) in configs.iter().enumerate() {
            br.bit_pos = start_bit;
            let mut tables: Vec<CanonTable> = all_lens
                .iter()
                .map(|l| CanonTable::build(l.clone(), lb, u16p))
                .collect();
            for t in &tables {
                modes[mi].build_entries += t.build_entries as u64;
            }
            let mut group_idx = 0usize;
            let mut cur_t = sels[0];
            let mut left = 50usize;
            let mut blk_syms = 0u64;
            let mut run_syms = 0u64;
            let mut prev_t = cur_t;
            loop {
                if left == 0 {
                    group_idx += 1;
                    if group_idx >= sels.len() {
                        break;
                    }
                    cur_t = sels[group_idx];
                    left = 50;
                    if mi == 0 && is_open {
                        sel_groups_total += 1;
                        if cur_t != prev_t {
                            sel_runs_total += 1;
                            if run_syms >= 200 { sel_ge200_runs += 1; sel_ge200_syms += run_syms; }
                            if run_syms >= 300 { sel_ge300_runs += 1; sel_ge300_syms += run_syms; }
                            if run_syms >= 500 { sel_ge500_runs += 1; sel_ge500_syms += run_syms; }
                            run_syms = 0;
                            prev_t = cur_t;
                        }
                    }
                }
                let t = &mut tables[cur_t];
                let pk = br.peek(t.lut_bits) as usize;
                let c = t.lut_cnt[pk] as usize;
                if c != 0 && c <= left && (c == 1 || t.lut_len[pk] <= 10) {
                    br.skip(t.lut_len[pk] as u32);
                    modes[mi].lookups += 1;
                    if c == 2 {
                        modes[mi].pairs += 1;
                    } else {
                        modes[mi].singles += 1;
                    }
                    modes[mi].syms += c as u64;
                    blk_syms += c as u64;
                    run_syms += c as u64;
                    left -= c;
                } else {
                    let s = t.decode_slow(&mut br);
                    modes[mi].lookups += 1;
                    modes[mi].slow += 1;
                    modes[mi].syms += 1;
                    blk_syms += 1;
                    run_syms += 1;
                    left -= 1;
                    if s == eob {
                        break;
                    }
                }
            }
            if mi == 0 {
                end_bit = br.bit_pos;
                if is_open {
                    total_syms_open += blk_syms;
                    sel_groups_total += 1;
                    sel_runs_total += 1;
                    if run_syms >= 200 { sel_ge200_runs += 1; sel_ge200_syms += run_syms; }
                    if run_syms >= 300 { sel_ge300_runs += 1; sel_ge300_syms += run_syms; }
                    if run_syms >= 500 { sel_ge500_runs += 1; sel_ge500_syms += run_syms; }
                }
            } else {
                assert_eq!(br.bit_pos, end_bit, "bit pos mismatch mode {mi} blk {blk_id}");
            }
        }
        br.bit_pos = end_bit;
        blk_id += 1;
    }

    let names = ["B10_u32", "B9_u32", "B10_u16", "B9_u16"];
    println!("{{");
    println!("  \"blocks_total\": {blk_id},");
    println!("  \"blocks_open\": {open_blks},");
    println!("  \"total_syms_open\": {total_syms_open},");
    println!("  \"a1_modes\": {{");
    for (i, m) in modes.iter().enumerate() {
        let comma = if i + 1 < modes.len() { "," } else { "" };
        println!(
            "    \"{}\": {{\"syms\": {}, \"lookups\": {}, \"syms_per_lookup\": {:.4}, \"pair_frac\": {:.4}, \"single_frac\": {:.4}, \"slow_frac\": {:.4}, \"build_entries\": {}}}{comma}",
            names[i],
            m.syms,
            m.lookups,
            m.syms as f64 / m.lookups as f64,
            m.pairs as f64 / m.lookups as f64,
            m.singles as f64 / m.lookups as f64,
            m.slow as f64 / m.lookups as f64,
            m.build_entries
        );
    }
    println!("  }},");
    println!("  \"a3_selector_runs_open\": {{");
    println!("    \"sel_groups\": {sel_groups_total},");
    println!("    \"sel_runs\": {sel_runs_total},");
    println!("    \"mean_syms_per_run\": {:.2},", total_syms_open as f64 / sel_runs_total as f64);
    println!("    \"ge_200_runs\": {sel_ge200_runs}, \"ge_200_syms_frac\": {:.4},", sel_ge200_syms as f64 / total_syms_open as f64);
    println!("    \"ge_300_runs\": {sel_ge300_runs}, \"ge_300_syms_frac\": {:.4},", sel_ge300_syms as f64 / total_syms_open as f64);
    println!("    \"ge_500_runs\": {sel_ge500_runs}, \"ge_500_syms_frac\": {:.4}", sel_ge500_syms as f64 / total_syms_open as f64);
    println!("  }}");
    println!("}}");
}
