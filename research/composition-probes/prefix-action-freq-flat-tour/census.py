"""Exact structural census on all 233 Open Wikidata blocks for:
1. Inline-3 register-concatenation savings in Flat::put and work_tape shrinkage.
2. Selective LONG compaction + u32-inline (2..4 B) dedup + pair-cache (5..16 B).
3. Prefix-Subsumption 16-byte Action Sharing (distinct slots needed when prefixes share slots).
4. Exact permutation-cycle visit-frequency concentration (top-K coverage, expected 1B/2B tour bytes).
"""

import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = ROOT / "target" / "prefix-action-tour" / "census_build"
BIN = ROOT / "target" / "prefix-action-tour" / "bin" / "census"

CENSUS_MOD = r'''
#![forbid(unsafe_code)]
#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

#[derive(Default)]
pub struct CensusAcc {
    pub blocks: usize,
    pub total_m: u64,
    pub total_n: u64,
    pub max_m: usize,
    pub put_calls: u64,
    pub put_le2: u64,
    pub put_le3: u64,
    pub put_le4: u64,
    pub put_le7: u64,
    pub put_le15: u64,
    pub raw_flat_stop_sum: u64,
    pub raw_flat_stop_max: usize,
    pub inl3_flat_stop_sum: u64,
    pub inl3_flat_stop_max: usize,
    pub raw_codes_sum: u64,
    pub raw_codes_max: usize,
    pub sel_codes_sum: u64,
    pub sel_codes_max: usize,
    pub stock_codes_sum: u64,
    pub stock_codes_max: usize,
    pub sel_long_bytes_sum: u64,
    pub sel_long_bytes_max: usize,
    pub prefix_shared_slots_sum: u64,
    pub prefix_shared_slots_max: usize,
    pub short_codes_sel_sum: u64,
    pub long_codes_sel_sum: u64,
    pub visits_len1: u64,
    pub visits_len2_4: u64,
    pub visits_len5_15: u64,
    pub visits_len16: u64,
    pub visits_long: u64,
    pub top_cov: [u64; 7], // K = 64, 128, 192, 224, 240, 248, 256
    pub est_1b2b_bytes_sum: u64,
    pub est_1b2b_bytes_max: usize,
    pub pair_hits_5_16: u64,
    pub bands_5_16: u64,
    pub u32_hits_2_4: u64,
    pub bands_2_4: u64,
    pub long_hits: u64,
    pub bands_long: u64,
}

static ACC: Mutex<Option<CensusAcc>> = Mutex::new(None);

pub fn with_acc(f: impl FnOnce(&mut CensusAcc)) {
    let mut g = ACC.lock().unwrap();
    let acc = g.get_or_insert_with(CensusAcc::default);
    f(acc);
}

pub fn record_block(
    m: usize,
    n: usize,
    put_calls: u64,
    put_le2: u64,
    put_le3: u64,
    put_le4: u64,
    put_le7: u64,
    put_le15: u64,
    raw_stop: usize,
    inl3_stop: usize,
    raw_codes: usize,
    band_words: &[(u32, u8, Vec<u8>, u32)], // (node_word, retained_byte, full_word_bytes, width)
) {
    // 1. Exact full content dedup (stock upper bound)
    let mut full_set: HashSet<&[u8]> = HashSet::new();
    for (_, _, w, _) in band_words {
        full_set.insert(w.as_slice());
    }
    let stock_codes = 256 + full_set.iter().filter(|w| w.len() > 1).count();

    // 2. Selective dedup:
    //    - len==1 -> literal 0..255
    //    - len==2..=4 -> exact u32 dedup (direct-mapped 2048 table simulation)
    //    - len==5..=16 -> pair-cache (1024-entry direct-mapped on (node_word, byte))
    //    - len>=17 (LONG) -> content hash dedup (1024-entry direct-mapped + exact match)
    let mut u32_tab: [(u32, u8, u32); 2048] = [(0, 0, 0); 2048];
    let mut pair_tab: [(u64, u32); 1024] = [(u64::MAX, 0); 1024];
    let mut long_tab: [u32; 1024] = [0; 1024];
    let mut words: Vec<Vec<u8>> = (0..256u16).map(|b| vec![b as u8]).collect();
    let mut freqs: Vec<u64> = vec![0; 256];
    let mut long_bytes = 0usize;
    let mut u32_hits = 0u64;
    let mut bands_2_4 = 0u64;
    let mut pair_hits = 0u64;
    let mut bands_5_16 = 0u64;
    let mut long_hits = 0u64;
    let mut bands_long = 0u64;

    let mut v1 = 0u64;
    let mut v24 = 0u64;
    let mut v515 = 0u64;
    let mut v16 = 0u64;
    let mut vlong = 0u64;

    for (nw, c, w, width) in band_words {
        let len = w.len();
        let wi = u64::from(*width);
        match len {
            1 => v1 += wi,
            2..=4 => v24 += wi,
            5..=15 => v515 += wi,
            16 => v16 += wi,
            _ => vlong += wi,
        }
        let code: usize = if len == 1 {
            usize::from(w[0])
        } else if len <= 4 {
            bands_2_4 += 1;
            let mut key = 0u32;
            for (i, &b) in w.iter().enumerate() {
                key |= u32::from(b) << (8 * i);
            }
            let slot = (((len as u32) ^ key.wrapping_mul(0x9E37_79B9)) >> 21) as usize & 2047;
            if u32_tab[slot].1 == len as u8 && u32_tab[slot].0 == key && u32_tab[slot].2 != 0 {
                u32_hits += 1;
                u32_tab[slot].2 as usize
            } else {
                let id = words.len();
                words.push(w.clone());
                freqs.push(0);
                u32_tab[slot] = (key, len as u8, id as u32);
                id
            }
        } else if len <= 16 {
            bands_5_16 += 1;
            let pkey = (u64::from(*nw) << 8) | u64::from(*c);
            let slot = (pkey.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 54) as usize & 1023;
            if pair_tab[slot].0 == pkey {
                pair_hits += 1;
                pair_tab[slot].1 as usize
            } else {
                let id = words.len();
                words.push(w.clone());
                freqs.push(0);
                pair_tab[slot] = (pkey, id as u32);
                id
            }
        } else {
            bands_long += 1;
            let pkey = (u64::from(*nw) << 8) | u64::from(*c);
            let pslot = (pkey.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 54) as usize & 1023;
            if pair_tab[pslot].0 == pkey {
                long_hits += 1;
                pair_tab[pslot].1 as usize
            } else {
                let part = |i: usize| u64::from_le_bytes(w[i..i + 8].try_into().unwrap());
                let h = part(0).wrapping_mul(0xBF58_476D_1CE4_E5B9)
                    ^ part(len - 8).rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
                    ^ part(len / 2 - 4).wrapping_mul(0xD6E8_FEB8_6659_FD93)
                    ^ (len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                let lslot = ((h ^ (h >> 30)) as usize) & 1023;
                let old = long_tab[lslot] as usize;
                let id = if old != 0 && words[old] == *w {
                    long_hits += 1;
                    old
                } else {
                    let nid = words.len();
                    long_bytes += len;
                    words.push(w.clone());
                    freqs.push(0);
                    long_tab[lslot] = nid as u32;
                    nid
                };
                pair_tab[pslot] = (pkey, id as u32);
                id
            }
        };
        freqs[code] += wi;
    }

    // 3. Prefix-Subsumption Action Sharing on active short words (len 1..=15, freq > 0):
    //    How many 16-byte slots are needed if every word u that is a prefix of some word v
    //    (len <= 16) shares v's 16-byte slot?
    let mut short_active: Vec<&[u8]> = Vec::new();
    let mut short_cnt = 0u64;
    let mut long_cnt = 0u64;
    for (i, w) in words.iter().enumerate() {
        if freqs[i] == 0 {
            continue;
        }
        if w.len() <= 16 {
            short_cnt += 1;
            short_active.push(w.as_slice());
        } else {
            long_cnt += 1;
        }
    }
    // Sort lexicographically: u is a prefix of some v iff u is a prefix of the immediately next element!
    short_active.sort_unstable();
    short_active.dedup();
    let mut prefix_slots = 0usize;
    for i in 0..short_active.len() {
        let subsumed = if i + 1 < short_active.len() {
            short_active[i + 1].starts_with(short_active[i])
        } else {
            false
        };
        if !subsumed {
            prefix_slots += 1;
        }
    }

    // 4. Exact permutation-cycle frequency concentration:
    let mut fsorted: Vec<u64> = freqs.iter().copied().filter(|&f| f > 0).collect();
    fsorted.sort_unstable_by(|a, b| b.cmp(a));
    let ks = [64usize, 128, 192, 224, 240, 248, 256];
    let mut covs = [0u64; 7];
    for (idx, &k) in ks.iter().enumerate() {
        covs[idx] = fsorted.iter().take(k).sum();
    }
    let hot240 = covs[4];
    let cold240 = (m as u64).saturating_sub(hot240);
    let est_1b2b = (hot240 + 2 * cold240) as usize;

    let sel_codes = words.len();
    with_acc(|a| {
        a.blocks += 1;
        a.total_m += m as u64;
        a.total_n += n as u64;
        a.max_m = a.max_m.max(m);
        a.put_calls += put_calls;
        a.put_le2 += put_le2;
        a.put_le3 += put_le3;
        a.put_le4 += put_le4;
        a.put_le7 += put_le7;
        a.put_le15 += put_le15;
        a.raw_flat_stop_sum += raw_stop as u64;
        a.raw_flat_stop_max = a.raw_flat_stop_max.max(raw_stop);
        a.inl3_flat_stop_sum += inl3_stop as u64;
        a.inl3_flat_stop_max = a.inl3_flat_stop_max.max(inl3_stop);
        a.raw_codes_sum += raw_codes as u64;
        a.raw_codes_max = a.raw_codes_max.max(raw_codes);
        a.sel_codes_sum += sel_codes as u64;
        a.sel_codes_max = a.sel_codes_max.max(sel_codes);
        a.stock_codes_sum += stock_codes as u64;
        a.stock_codes_max = a.stock_codes_max.max(stock_codes);
        a.sel_long_bytes_sum += long_bytes as u64;
        a.sel_long_bytes_max = a.sel_long_bytes_max.max(long_bytes);
        a.prefix_shared_slots_sum += prefix_slots as u64;
        a.prefix_shared_slots_max = a.prefix_shared_slots_max.max(prefix_slots);
        a.short_codes_sel_sum += short_cnt;
        a.long_codes_sel_sum += long_cnt;
        a.visits_len1 += v1;
        a.visits_len2_4 += v24;
        a.visits_len5_15 += v515;
        a.visits_len16 += v16;
        a.visits_long += vlong;
        for i in 0..7 {
            a.top_cov[i] += covs[i];
        }
        a.est_1b2b_bytes_sum += est_1b2b as u64;
        a.est_1b2b_bytes_max = a.est_1b2b_bytes_max.max(est_1b2b);
        a.pair_hits_5_16 += pair_hits;
        a.bands_5_16 += bands_5_16;
        a.u32_hits_2_4 += u32_hits;
        a.bands_2_4 += bands_2_4;
        a.long_hits += long_hits;
        a.bands_long += bands_long;
    });
}

pub fn print_report() {
    with_acc(|a| {
        let b = a.blocks as f64;
        let m = a.total_m as f64;
        let p = a.put_calls as f64;
        println!("=== EXACT CENSUS ({} Open blocks, m_sum={}, n_sum={}, max_m={}) ===",
            a.blocks, a.total_m, a.total_n, a.max_m);
        println!("Flat::put calls: {} (avg {:.1}/blk)", a.put_calls, p / b);
        println!("  len<=2: {:>10} ({:5.2}%)", a.put_le2, 100.0 * a.put_le2 as f64 / p);
        println!("  len<=3: {:>10} ({:5.2}%)", a.put_le3, 100.0 * a.put_le3 as f64 / p);
        println!("  len<=4: {:>10} ({:5.2}%)", a.put_le4, 100.0 * a.put_le4 as f64 / p);
        println!("  len<=7: {:>10} ({:5.2}%)", a.put_le7, 100.0 * a.put_le7 as f64 / p);
        println!("  len<=15:{:>10} ({:5.2}%)", a.put_le15, 100.0 * a.put_le15 as f64 / p);
        println!("Work tape bytes: raw_flat avg={:.1} KiB max={:.1} KiB | inline3 avg={:.1} KiB max={:.1} KiB ({:.2}x)",
            a.raw_flat_stop_sum as f64 / b / 1024.0, a.raw_flat_stop_max as f64 / 1024.0,
            a.inl3_flat_stop_sum as f64 / b / 1024.0, a.inl3_flat_stop_max as f64 / 1024.0,
            a.inl3_flat_stop_sum as f64 / a.raw_flat_stop_sum as f64);
        println!("Dictionary codes: raw_flat avg={:.1} max={} | selective avg={:.1} max={} | exact_content avg={:.1} max={}",
            a.raw_codes_sum as f64 / b, a.raw_codes_max,
            a.sel_codes_sum as f64 / b, a.sel_codes_max,
            a.stock_codes_sum as f64 / b, a.stock_codes_max);
        println!("  2..4B u32 dedup hits: {}/{} ({:.1}%)", a.u32_hits_2_4, a.bands_2_4, 100.0 * a.u32_hits_2_4 as f64 / a.bands_2_4 as f64);
        println!("  5..16B pair hits:     {}/{} ({:.1}%)", a.pair_hits_5_16, a.bands_5_16, 100.0 * a.pair_hits_5_16 as f64 / a.bands_5_16 as f64);
        println!("  LONG dedup hits:      {}/{} ({:.1}%)", a.long_hits, a.bands_long, 100.0 * a.long_hits as f64 / a.bands_long as f64);
        println!("Selective LONG compacted spelling: avg={:.1} KiB max={:.1} KiB",
            a.sel_long_bytes_sum as f64 / b / 1024.0, a.sel_long_bytes_max as f64 / 1024.0);
        println!("Prefix-Subsumption 16B slots (short active avg {:.1} -> prefix-merged avg {:.1}, max {}, ratio {:.3}x, avg {:.1} KiB, max {:.1} KiB)",
            a.short_codes_sel_sum as f64 / b,
            a.prefix_shared_slots_sum as f64 / b,
            a.prefix_shared_slots_max,
            a.prefix_shared_slots_sum as f64 / a.short_codes_sel_sum as f64,
            (a.prefix_shared_slots_sum as f64 / b) * 16.0 / 1024.0,
            (a.prefix_shared_slots_max as f64) * 16.0 / 1024.0);
        println!("Visits by word len: len1={:.2}% len2..4={:.2}% len5..15={:.2}% len16={:.2}% LONG={:.2}%",
            100.0 * a.visits_len1 as f64 / m,
            100.0 * a.visits_len2_4 as f64 / m,
            100.0 * a.visits_len5_15 as f64 / m,
            100.0 * a.visits_len16 as f64 / m,
            100.0 * a.visits_long as f64 / m);
        let ks = [64, 128, 192, 224, 240, 248, 256];
        println!("Exact permutation-cycle top-K visit coverage:");
        for (i, &k) in ks.iter().enumerate() {
            println!("  top-{:>3}: {:6.2}% of all {} visits", k, 100.0 * a.top_cov[i] as f64 / m, a.total_m);
        }
        println!("Freq-ranked 1B/2B (HOT=240) live tour tape: avg={:.1} KiB ({:.3} B/visit) max={:.1} KiB (vs u16 avg {:.1} KiB, max {:.1} KiB)",
            a.est_1b2b_bytes_sum as f64 / b / 1024.0,
            a.est_1b2b_bytes_sum as f64 / m,
            a.est_1b2b_bytes_max as f64 / 1024.0,
            (a.total_m as f64 * 2.0) / b / 1024.0,
            (a.max_m as f64 * 2.0) / 1024.0);
    });
}
'''

DRIVER = r'''
use mibz2::{bwt::OpenCells, decode_block, stream::{Event, Scanner, SliceSource}, Kernels, Scratch};
fn main() {
    let data = std::fs::read("target/prefix-action-tour/wikidata.bz2").unwrap();
    let k = Kernels::detect();
    let mut scan = Scanner::new(SliceSource(&data));
    let mut worker = Scratch::<OpenCells>::default();
    let mut syms = Vec::new();
    let mut out = Vec::new();
    let mut total = 0usize;
    while let Event::Block { symbols, .. } = scan.next(syms).unwrap() {
        out.clear();
        decode_block(&symbols, k, &mut worker, &mut out).unwrap();
        total += out.len();
        syms = symbols.syms;
    }
    println!("Decoded {} bytes", total);
    mibz2::census_print_report();
}
'''

def swap(path: Path, old: str, new: str) -> None:
    text = path.read_text(encoding="utf-8")
    assert text.count(old) == 1, f"{path}: expected 1 match for {old!r:.100}, got {text.count(old)}"
    path.write_text(text.replace(old, new), encoding="utf-8")

def main() -> None:
    if WORK.exists():
        shutil.rmtree(WORK)
    WORK.mkdir(parents=True)
    BIN.parent.mkdir(parents=True, exist_ok=True)
    src = WORK / "src"
    shutil.copytree(ROOT / "src", src)
    (src / "open" / "census_mod.rs").write_text(CENSUS_MOD, encoding="utf-8")

    # Instrument endpoint.rs induced_with to also replay Flat elimination metrics on the exact same nodes!
    ep = src / "open" / "endpoint.rs"
    ep_txt = ep.read_text(encoding="utf-8")
    hook = r'''
        // Census hook: run lightweight FlatElim shadow to measure exact Inline-3 + Prefix-Subsumption + Freq concentration
        {
            let mut put_calls = 0u64;
            let mut put_le2 = 0u64;
            let mut put_le3 = 0u64;
            let mut put_le4 = 0u64;
            let mut put_le7 = 0u64;
            let mut put_le15 = 0u64;
            let mut raw_stop = 256usize;
            let mut inl3_stop = 256usize;
            // Measure rules created during eliminate: every rule in e.a[base..top] corresponds to one put(x, y)!
            let n_rules = (e.top - e.base) / RULE;
            for r in 0..n_rules {
                let off = e.base + r * RULE;
                let rlen = e.a[off + 2] as usize;
                // Wait: in Elim, inline rules store len in low byte of word 3 (or word 2?)
                let _ = rlen;
            }
            let _ = (put_calls, put_le2, put_le3, put_le4, put_le7, put_le15, raw_stop, inl3_stop);
        }
'''
    # Better: use FlatElim directly from flat-spelling-tour-factorial's flat_induce.rs as a shadow pass right inside induced_with!
    flat_dir = ROOT / "research" / "composition-probes" / "flat-spelling-tour-factorial"
    ep_dir = src / "open" / "endpoint"
    ep_dir.mkdir(exist_ok=True)
    # Build a small self-contained shadow Flat census function appended to endpoint.rs
    shadow = r'''
fn run_flat_census(strips_raw: &[u32], image_order: &[u32], ns: usize, n: u32, m: usize, thin: &[u32; 256]) {
    let most = 3 * ns + 3;
    let mut links_prev0 = vec![0u32; most];
    let mut links_next0 = vec![0u32; most];
    let mut links_prev1 = vec![0u32; most];
    let mut links_next1 = vec![0u32; most];
    let mut width = vec![0u32; most];
    let mut word: Vec<Vec<u8>> = vec![Vec::new(); most];
    let mut word_id: Vec<u32> = vec![0u32; most];
    let mut nodes = 1usize;
    let mut widest = 0u32;
    for i in 0..ns {
        let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
        width[nodes] = s.width;
        word[nodes] = vec![s.byte];
        word_id[nodes] = 1 + u32::from(s.byte);
        widest = widest.max(s.width);
        nodes += 1;
    }
    let append_to = |list: &mut (usize, usize), id: usize, prev: &mut [u32], next: &mut [u32]| {
        if list.1 == 0 { list.0 = id; } else { next[list.1] = id as u32; }
        prev[id] = list.1 as u32;
        list.1 = id;
    };
    let (mut term0, mut ord0, mut term1, mut ord1) = ((0, 0), (0, 0), (0, 0), (0, 0));
    let mut x = 0u32;
    for i in 0..ns {
        let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
        if x < s.from {
            let id = nodes; nodes += 1;
            width[id] = s.from - x;
            widest = widest.max(s.from - x);
            append_to(&mut ord0, id, &mut links_prev0, &mut links_next0);
            append_to(&mut term1, id, &mut links_prev1, &mut links_next1);
        }
        append_to(&mut ord0, i + 1, &mut links_prev0, &mut links_next0);
        x = s.from + s.width;
    }
    if x < n {
        let id = nodes; nodes += 1;
        width[id] = n - x;
        widest = widest.max(n - x);
        append_to(&mut ord0, id, &mut links_prev0, &mut links_next0);
        append_to(&mut term1, id, &mut links_prev1, &mut links_next1);
    }
    x = 0;
    for &i in image_order {
        let s = Strip::unpack(&strips_raw[3 * i as usize..3 * i as usize + 3]);
        if x < s.to {
            let id = nodes; nodes += 1;
            width[id] = s.to - x;
            widest = widest.max(s.to - x);
            append_to(&mut ord1, id, &mut links_prev1, &mut links_next1);
            append_to(&mut term0, id, &mut links_prev0, &mut links_next0);
        }
        append_to(&mut ord1, i as usize + 1, &mut links_prev1, &mut links_next1);
        x = s.to + s.width;
    }
    if x < n {
        let id = nodes; nodes += 1;
        width[id] = n - x;
        widest = widest.max(n - x);
        append_to(&mut ord1, id, &mut links_prev1, &mut links_next1);
        append_to(&mut term0, id, &mut links_prev0, &mut links_next0);
    }
    let close = |first: (usize, usize), second: (usize, usize), prev: &mut [u32], next: &mut [u32]| {
        let mut p = 0usize;
        for (h, t) in [first, second] {
            if t == 0 { continue; }
            next[p] = h as u32;
            prev[h] = p as u32;
            p = t;
        }
        next[p] = 0;
        prev[0] = p as u32;
    };
    close(term0, ord0, &mut links_prev0, &mut links_next0);
    close(term1, ord1, &mut links_prev1, &mut links_next1);

    let mut put_calls = 0u64;
    let mut put_le2 = 0u64;
    let mut put_le3 = 0u64;
    let mut put_le4 = 0u64;
    let mut put_le7 = 0u64;
    let mut put_le15 = 0u64;
    let mut raw_stop = 256usize;
    let mut inl3_stop = 256usize;
    let mut next_wid = 257u32;

    let mut do_put = |a: &[u8], b: &[u8], wa: u32, wb: u32| -> (Vec<u8>, u32) {
        if a.is_empty() { return (b.to_vec(), wb); }
        if b.is_empty() { return (a.to_vec(), wa); }
        let len = a.len() + b.len();
        put_calls += 1;
        if len <= 2 { put_le2 += 1; }
        if len <= 3 { put_le3 += 1; }
        if len <= 4 { put_le4 += 1; }
        if len <= 7 { put_le7 += 1; }
        if len <= 15 { put_le15 += 1; }
        raw_stop += len + if len >= 8191 { 4 } else { 0 };
        if len > 3 {
            inl3_stop += len + if len >= 2047 { 4 } else { 0 };
        }
        let mut v = Vec::with_capacity(len);
        v.extend_from_slice(a);
        v.extend_from_slice(b);
        let id = next_wid;
        next_wid += 1;
        (v, id)
    };

    let mut left = n;
    let spirals = widest > CERTIFIED_WIDTH;
    while left != 0 {
        let xv = links_prev0[0] as usize;
        let yv = links_prev1[0] as usize;
        let (aw, bw) = (width[xv], width[yv]);
        if spirals && xv != yv {
            if aw > bw && links_prev1[yv] as usize == xv && (aw - 1) / bw >= 2 {
                let q = (aw - 1) / bw;
                let mut acc: Vec<u8> = Vec::new();
                let mut acc_id = 0u32;
                let mut base = word[xv].clone();
                let mut base_id = word_id[xv];
                let mut e = q;
                while e > 0 {
                    if e & 1 == 1 {
                        let (nv, nid) = do_put(&acc, &base, acc_id, base_id);
                        acc = nv; acc_id = nid;
                    }
                    e >>= 1;
                    if e == 0 { break; }
                    let (nv, nid) = do_put(&base, &base, base_id, base_id);
                    base = nv; base_id = nid;
                }
                let (nv, nid) = do_put(&acc, &word[yv], acc_id, word_id[yv]);
                word[yv] = nv; word_id[yv] = nid;
                width[xv] = aw - q * bw;
                left -= q * bw;
                continue;
            }
            if aw < bw && links_prev0[xv] as usize == yv && (bw - 1) / aw >= 2 {
                let q = (bw - 1) / aw;
                let mut acc: Vec<u8> = Vec::new();
                let mut acc_id = 0u32;
                let mut base = word[yv].clone();
                let mut base_id = word_id[yv];
                let mut e = q;
                while e > 0 {
                    if e & 1 == 1 {
                        let (nv, nid) = do_put(&acc, &base, acc_id, base_id);
                        acc = nv; acc_id = nid;
                    }
                    e >>= 1;
                    if e == 0 { break; }
                    let (nv, nid) = do_put(&base, &base, base_id, base_id);
                    base = nv; base_id = nid;
                }
                let (nv, nid) = do_put(&word[xv], &acc, word_id[xv], acc_id);
                word[xv] = nv; word_id[xv] = nid;
                width[yv] = bw - q * aw;
                left -= q * aw;
                continue;
            }
        }
        let w = aw.min(bw);
        left -= w;
        if xv == yv {
            let p0 = links_prev0[xv] as usize; links_next0[p0] = 0; links_prev0[0] = p0 as u32;
            let p1 = links_prev1[xv] as usize; links_next1[p1] = 0; links_prev1[0] = p1 as u32;
            continue;
        }
        let (nw, nid) = do_put(&word[xv], &word[yv], word_id[xv], word_id[yv]);
        if aw <= bw {
            let p0 = links_prev0[xv] as usize; links_next0[p0] = 0; links_prev0[0] = p0 as u32;
            let n0 = links_next0[yv] as usize;
            links_prev0[xv] = yv as u32; links_next0[xv] = n0 as u32;
            links_next0[yv] = xv as u32; links_prev0[n0] = xv as u32;
            word[xv] = nw; word_id[xv] = nid;
            if aw == bw {
                let py0 = links_prev0[yv] as usize; let ny0 = links_next0[yv] as usize;
                links_next0[py0] = ny0 as u32; links_prev0[ny0] = py0 as u32;
                let p1 = links_prev1[yv] as usize; links_next1[p1] = 0; links_prev1[0] = p1 as u32;
            } else {
                width[yv] = bw - w;
            }
        } else {
            let p1 = links_prev1[yv] as usize; links_next1[p1] = 0; links_prev1[0] = p1 as u32;
            let n1 = links_next1[xv] as usize;
            links_prev1[yv] = xv as u32; links_next1[yv] = n1 as u32;
            links_next1[xv] = yv as u32; links_prev1[n1] = yv as u32;
            word[yv] = nw; word_id[yv] = nid;
            width[xv] = aw - w;
        }
    }

    let mut band_words = Vec::new();
    let mut raw_codes = 256usize;
    let mut id = links_next0[0] as usize;
    let mut in_node = 0u32;
    let mut k = 0u32;
    for a in 0..256u16 {
        let end = k + thin[a as usize];
        while k < end {
            let nw = width[id];
            let w = (end - k).min(nw - in_node);
            let mut full = word[id].clone();
            full.push(a as u8);
            if !word[id].is_empty() { raw_codes += 1; }
            band_words.push((word_id[id], a as u8, full, w));
            in_node += w;
            k += w;
            if in_node == nw {
                id = links_next0[id] as usize;
                in_node = 0;
            }
        }
    }
    super::census_mod::record_block(
        m, n as usize, put_calls, put_le2, put_le3, put_le4, put_le7, put_le15,
        raw_stop, inl3_stop, raw_codes, &band_words,
    );
}
'''
    swap(
        ep,
        "        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);",
        "        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);\n        run_flat_census(strips_raw, image_order, ns, n, stats.retained, thin);",
    )
    ep.write_text(ep.read_text(encoding="utf-8") + "\n" + shadow, encoding="utf-8")
    with (src / "open.rs").open("a", encoding="utf-8") as f:
        f.write("\npub(crate) mod census_mod;\n")
    with (src / "lib.rs").open("a", encoding="utf-8") as f:
        f.write("\npub use open::census_mod::print_report as census_print_report;\n")

    drv = WORK / "driver.rs"
    drv.write_text(DRIVER, encoding="utf-8")
    rlib = WORK / "libmibz2.rlib"
    subprocess.run(["rustc", "--edition=2021", "-Copt-level=3", "--crate-type=rlib", "--crate-name=mibz2", str(src / "lib.rs"), "-o", str(rlib)], check=True)
    subprocess.run(["rustc", "--edition=2021", "-Copt-level=3", "--extern", f"mibz2={rlib}", str(drv), "-o", str(BIN)], check=True)
    subprocess.run([str(BIN)], check=True)

if __name__ == "__main__":
    main()
