#!/usr/bin/env python3
"""Exact census of FlatSliceElim monoid operations, ownership, tape footprint, and seal anatomy on pinned Wikidata."""
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
STAGE = ROOT / "target" / "probe-census"
CORPUS = ROOT / "target" / "corpora" / "wikidata.bz2"

CENSUS_PATCH_TOP = r"""
use std::sync::atomic::{AtomicU64, Ordering};

pub struct MonoidCensus {
    pub blocks: AtomicU64,
    pub narrow_blocks: AtomicU64,
    pub wide_blocks: AtomicU64,
    pub spiral_blocks: AtomicU64,
    pub fallbacks: AtomicU64,
    pub steps: AtomicU64,
    pub same_x_next: AtomicU64,
    pub same_y_next: AtomicU64,
    pub tie_steps: AtomicU64,
    pub self_steps: AtomicU64,
    pub put_calls: AtomicU64,
    pub put_id_x0: AtomicU64,
    pub put_id_y0: AtomicU64,
    pub put_real: AtomicU64,
    pub put_len_le3: AtomicU64,
    pub put_len_4_7: AtomicU64,
    pub put_len_8_15: AtomicU64,
    pub put_len_16_31: AtomicU64,
    pub put_len_ge32: AtomicU64,
    pub put_both_le3: AtomicU64,
    pub put_both_le7: AtomicU64,
    pub put_both_le15: AtomicU64,
    pub tape_bytes_stock: AtomicU64,
    pub tape_bytes_k3: AtomicU64,
    pub tape_bytes_k3_own: AtomicU64,
    pub tape_bytes_k7: AtomicU64,
    pub tape_bytes_k7_own: AtomicU64,
    pub tape_bytes_k15: AtomicU64,
    pub tape_bytes_k15_own: AtomicU64,
    pub own_hits_k0: AtomicU64,
    pub own_saved_k0: AtomicU64,
    pub own_hits_k3: AtomicU64,
    pub own_saved_k3: AtomicU64,
    pub own_hits_k7: AtomicU64,
    pub own_saved_k7: AtomicU64,
    pub own_hits_k15: AtomicU64,
    pub own_saved_k15: AtomicU64,
    pub pages_stock: AtomicU64,
    pub pages_k3_own: AtomicU64,
    pub pages_k7_own: AtomicU64,
    pub pages_k15_own: AtomicU64,
    pub max_stop_stock: AtomicU64,
    pub max_stop_k3_own: AtomicU64,
    pub max_stop_k7_own: AtomicU64,
    pub max_stop_k15_own: AtomicU64,
    pub bands_total: AtomicU64,
    pub bands_lit: AtomicU64,
    pub bands_1_3: AtomicU64,
    pub bands_4_7: AtomicU64,
    pub bands_8_15: AtomicU64,
    pub bands_long: AtomicU64,
    pub bands_long_dedup_hit: AtomicU64,
    pub bands_long_dedup_bytes: AtomicU64,
    pub bands_long_unique_bytes: AtomicU64,
    pub bands_same_node_split: AtomicU64,
    pub short_unique_estimate: AtomicU64,
}

impl MonoidCensus {
    const fn new() -> Self {
        Self {
            blocks: AtomicU64::new(0),
            narrow_blocks: AtomicU64::new(0),
            wide_blocks: AtomicU64::new(0),
            spiral_blocks: AtomicU64::new(0),
            fallbacks: AtomicU64::new(0),
            steps: AtomicU64::new(0),
            same_x_next: AtomicU64::new(0),
            same_y_next: AtomicU64::new(0),
            tie_steps: AtomicU64::new(0),
            self_steps: AtomicU64::new(0),
            put_calls: AtomicU64::new(0),
            put_id_x0: AtomicU64::new(0),
            put_id_y0: AtomicU64::new(0),
            put_real: AtomicU64::new(0),
            put_len_le3: AtomicU64::new(0),
            put_len_4_7: AtomicU64::new(0),
            put_len_8_15: AtomicU64::new(0),
            put_len_16_31: AtomicU64::new(0),
            put_len_ge32: AtomicU64::new(0),
            put_both_le3: AtomicU64::new(0),
            put_both_le7: AtomicU64::new(0),
            put_both_le15: AtomicU64::new(0),
            tape_bytes_stock: AtomicU64::new(0),
            tape_bytes_k3: AtomicU64::new(0),
            tape_bytes_k3_own: AtomicU64::new(0),
            tape_bytes_k7: AtomicU64::new(0),
            tape_bytes_k7_own: AtomicU64::new(0),
            tape_bytes_k15: AtomicU64::new(0),
            tape_bytes_k15_own: AtomicU64::new(0),
            own_hits_k0: AtomicU64::new(0),
            own_saved_k0: AtomicU64::new(0),
            own_hits_k3: AtomicU64::new(0),
            own_saved_k3: AtomicU64::new(0),
            own_hits_k7: AtomicU64::new(0),
            own_saved_k7: AtomicU64::new(0),
            own_hits_k15: AtomicU64::new(0),
            own_saved_k15: AtomicU64::new(0),
            pages_stock: AtomicU64::new(0),
            pages_k3_own: AtomicU64::new(0),
            pages_k7_own: AtomicU64::new(0),
            pages_k15_own: AtomicU64::new(0),
            max_stop_stock: AtomicU64::new(0),
            max_stop_k3_own: AtomicU64::new(0),
            max_stop_k7_own: AtomicU64::new(0),
            max_stop_k15_own: AtomicU64::new(0),
            bands_total: AtomicU64::new(0),
            bands_lit: AtomicU64::new(0),
            bands_1_3: AtomicU64::new(0),
            bands_4_7: AtomicU64::new(0),
            bands_8_15: AtomicU64::new(0),
            bands_long: AtomicU64::new(0),
            bands_long_dedup_hit: AtomicU64::new(0),
            bands_long_dedup_bytes: AtomicU64::new(0),
            bands_long_unique_bytes: AtomicU64::new(0),
            bands_same_node_split: AtomicU64::new(0),
            short_unique_estimate: AtomicU64::new(0),
        }
    }
}

pub static CENSUS: MonoidCensus = MonoidCensus::new();
fn add(a: &AtomicU64, v: u64) { a.fetch_add(v, Ordering::Relaxed); }
fn max_u64(a: &AtomicU64, v: u64) { a.fetch_max(v, Ordering::Relaxed); }

#[derive(Clone, Copy, Default)]
struct SimHandle {
    len: usize,
    end_off: usize,
    owned: bool,
}

#[derive(Default)]
struct SimTape {
    k: usize,
    use_own: bool,
    stop: usize,
    bytes_written: u64,
    own_hits: u64,
    own_saved: u64,
}

impl SimTape {
    fn new(k: usize, use_own: bool) -> Self {
        Self { k, use_own, stop: if k == 0 { 256 } else { 0 }, bytes_written: 0, own_hits: 0, own_saved: 0 }
    }
    fn step(&mut self, hx: &mut SimHandle, hy: &mut SimHandle, aw: u32, bw: u32) {
        if hx.len == 0 {
            if aw <= bw {
                if aw < bw {
                    hy.owned = false; // aliased!
                }
                *hx = *hy;
            }
            return;
        }
        if hy.len == 0 {
            if aw > bw {
                hx.owned = false; // aliased!
                *hy = *hx;
            }
            return;
        }
        let len = hx.len + hy.len;
        let x_overwritten = aw <= bw;
        if len <= self.k {
            let res = SimHandle { len, end_off: 0, owned: false };
            if x_overwritten { *hx = res; } else { *hy = res; }
            return;
        }
        // Check linear-ownership top-of-tape append when x is overwritten!
        if self.use_own && x_overwritten && hx.owned && hx.len > self.k && hx.end_off == self.stop {
            self.stop += hy.len;
            self.bytes_written += hy.len as u64;
            self.own_hits += 1;
            self.own_saved += hx.len as u64;
            *hx = SimHandle { len, end_off: self.stop, owned: true };
            return;
        }
        let prefix = if len >= FLAT_ESC { 4 } else { 0 };
        self.stop += prefix + len;
        self.bytes_written += (prefix + len) as u64;
        let res = SimHandle { len, end_off: self.stop, owned: true };
        if x_overwritten { *hx = res; } else { *hy = res; }
    }
}
"""

DRIVER_RS = r"""
use std::sync::atomic::Ordering;

fn main() {
    let path = std::env::args().nth(1).expect("wikidata.bz2 path");
    let data = std::fs::read(&path).expect("read corpus");
    let out = mibz2::decode(&data).expect("decode");
    assert_eq!(out.len(), 209_700_196);
    mibz2::open::print_monoid_census();
}
"""


def stage_and_run():
    if STAGE.exists():
        shutil.rmtree(STAGE)
    STAGE.mkdir(parents=True)
    shutil.copytree(ROOT / "src", STAGE / "src")
    shutil.copy2(ROOT / "Cargo.toml", STAGE / "Cargo.toml")
    shutil.copy2(ROOT / "Cargo.lock", STAGE / "Cargo.lock")
    # Remove examples/tests from Cargo.toml or just add our census example
    (STAGE / "examples").mkdir()
    (STAGE / "examples" / "monoid_census.rs").write_text(DRIVER_RS)

    # Patch Cargo.toml to strip [[example]]/[[bench]]/[[test]] entries except our new example
    cargo_lines = (STAGE / "Cargo.toml").read_text().splitlines()
    out_lines = []
    skip = False
    for ln in cargo_lines:
        if ln.startswith(("[[example]]", "[[bench]]", "[[test]]")):
            skip = True
        elif ln.startswith("["):
            skip = False
        if not skip:
            out_lines.append(ln)
    out_lines.append('\n[[example]]\nname = "monoid_census"\npath = "examples/monoid_census.rs"\n')
    (STAGE / "Cargo.toml").write_text("\n".join(out_lines) + "\n")

    # Expose print_monoid_census from src/open.rs and src/lib.rs
    lib_rs = STAGE / "src" / "lib.rs"
    lib_txt = lib_rs.read_text()
    lib_txt = lib_txt.replace("mod open;", "pub mod open;")
    lib_rs.write_text(lib_txt)

    open_rs = STAGE / "src" / "open.rs"
    open_txt = open_rs.read_text()
    open_txt += "\npub fn print_monoid_census() { endpoint::print_monoid_census(); }\n"
    open_rs.write_text(open_txt)

    ep_rs = STAGE / "src" / "open" / "endpoint.rs"
    ep_txt = ep_rs.read_text()
    ep_txt += "\npub(super) fn print_monoid_census() { out_scratch_flat::print_monoid_census(); }\n"
    ep_rs.write_text(ep_txt)

    osf_rs = STAGE / "src" / "open" / "endpoint" / "out_scratch_flat.rs"
    osf_txt = osf_rs.read_text()

    # Instrument induced_out_scratch_flat and FlatSliceElim::eliminate and seal
    osf_txt = osf_txt.replace("use super::*;", "use super::*;\n" + CENSUS_PATCH_TOP, 1)

    # 1. Track fallback & narrow/wide in induced_out_scratch_flat
    old_match = """        match res {
            Some(cursors) => cursors,
            None => {
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        }"""
    new_match = """        add(&CENSUS.blocks, 1);
        if self.wide(ns) { add(&CENSUS.wide_blocks, 1); } else { add(&CENSUS.narrow_blocks, 1); }
        match res {
            Some(cursors) => cursors,
            None => {
                add(&CENSUS.fallbacks, 1);
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        }"""
    assert old_match in osf_txt
    osf_txt = osf_txt.replace(old_match, new_match, 1)

    # 2. Instrument eliminate loop in FlatSliceElim
    old_elim = """        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }"""
    new_elim = """        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            add(&CENSUS.spiral_blocks, 1);
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate_census(&mut remaining, &mut steps);
        }"""
    assert old_elim in osf_txt
    osf_txt = osf_txt.replace(old_elim, new_elim, 1)

    # 3. Instrument seal loop for band length & LONG dedup hit stats
    old_seal_start = """        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;"""
    new_seal_start = """        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        let mut short_set = std::collections::HashSet::<([u8; INLINE], u8)>::new();"""
    assert old_seal_start in osf_txt
    osf_txt = osf_txt.replace(old_seal_start, new_seal_start, 1)

    old_seal_body = """                let (p, wlen) = tape.get(node_word);
                let code = if wlen == 0 {
                    a as u32
                } else if wlen < INLINE {
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    let code = lens.len() as u32;
                    inline16.push(arr);
                    lens.push((wlen + 1) as u8);
                    code
                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));
                    spelling.push(a as u8);
                    if !long_table.is_empty() {
                        let bytes = &spelling[start..];
                        let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                        let old = long_table[idx] as usize;
                        if old != 0
                            && lens[old] == LONG
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            spelling.truncate(start);
                            old as u32
                        } else {
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        }
                    } else {"""
    new_seal_body = """                if in_node > 0 { add(&CENSUS.bands_same_node_split, 1); }
                add(&CENSUS.bands_total, 1);
                let (p, wlen) = tape.get(node_word);
                let code = if wlen == 0 {
                    add(&CENSUS.bands_lit, 1);
                    a as u32
                } else if wlen < INLINE {
                    if wlen <= 3 { add(&CENSUS.bands_1_3, 1); }
                    else if wlen <= 7 { add(&CENSUS.bands_4_7, 1); }
                    else { add(&CENSUS.bands_8_15, 1); }
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    let mut clean = [0u8; INLINE];
                    clean[..wlen + 1].copy_from_slice(&arr[..wlen + 1]);
                    if short_set.insert((clean, (wlen + 1) as u8)) {
                        add(&CENSUS.short_unique_estimate, 1);
                    }
                    let code = lens.len() as u32;
                    inline16.push(arr);
                    lens.push((wlen + 1) as u8);
                    code
                } else {
                    add(&CENSUS.bands_long, 1);
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));
                    spelling.push(a as u8);
                    if !long_table.is_empty() {
                        let bytes = &spelling[start..];
                        let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                        let old = long_table[idx] as usize;
                        if old != 0
                            && lens[old] == LONG
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            add(&CENSUS.bands_long_dedup_hit, 1);
                            add(&CENSUS.bands_long_dedup_bytes, (wlen + 1) as u64);
                            spelling.truncate(start);
                            old as u32
                        } else {
                            add(&CENSUS.bands_long_unique_bytes, (wlen + 1) as u64);
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        }
                    } else {"""
    assert old_seal_body in osf_txt
    osf_txt = osf_txt.replace(old_seal_body, new_seal_body, 1)

    # 4. Append eliminate_census and print_monoid_census
    extra_fn = r"""
impl<'a, 'b, L: Links> FlatSliceElim<'a, 'b, L> {
    fn eliminate_census(&mut self, remaining: &mut u32, steps: &mut usize) {
        let nn = self.nodes as usize;
        let mut h0 = vec![SimHandle::default(); nn];
        let mut h3 = vec![SimHandle::default(); nn];
        let mut h3o = vec![SimHandle::default(); nn];
        let mut h7 = vec![SimHandle::default(); nn];
        let mut h7o = vec![SimHandle::default(); nn];
        let mut h15 = vec![SimHandle::default(); nn];
        let mut h15o = vec![SimHandle::default(); nn];
        for id in 1..nn {
            let w = self.word(id as u32);
            let len = if w == 0 { 0 } else { 1 };
            let sh = SimHandle { len, end_off: 0, owned: false };
            h0[id] = sh; h3[id] = sh; h3o[id] = sh; h7[id] = sh; h7o[id] = sh; h15[id] = sh; h15o[id] = sh;
        }
        let mut t0 = SimTape::new(0, true);
        let mut t3 = SimTape::new(3, false);
        let mut t3o = SimTape::new(3, true);
        let mut t7 = SimTape::new(7, false);
        let mut t7o = SimTape::new(7, true);
        let mut t15 = SimTape::new(15, false);
        let mut t15o = SimTape::new(15, true);

        let (mut left, mut taken) = (*remaining, *steps);
        let mut prev_x = u32::MAX;
        let mut prev_y = u32::MAX;
        while left != 0 && !self.tape.failed {
            let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));
            if x == prev_x { add(&CENSUS.same_x_next, 1); }
            if y == prev_y { add(&CENSUS.same_y_next, 1); }
            prev_x = x; prev_y = y;
            let (aw, bw) = (self.width(x), self.width(y));
            let w = aw.min(bw);
            assert!(w > 0 && w <= left);
            left -= w;
            taken += 1;
            add(&CENSUS.steps, 1);
            if x == y {
                add(&CENSUS.self_steps, 1);
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                continue;
            }
            if aw == bw { add(&CENSUS.tie_steps, 1); }
            let wx = self.word(x);
            let wy = self.word(y);
            add(&CENSUS.put_calls, 1);
            if wx == 0 { add(&CENSUS.put_id_x0, 1); }
            else if wy == 0 { add(&CENSUS.put_id_y0, 1); }
            else {
                add(&CENSUS.put_real, 1);
                let (_, m) = self.tape.get(wx);
                let (_, n) = self.tape.get(wy);
                let tot = m + n;
                if tot <= 3 { add(&CENSUS.put_len_le3, 1); }
                else if tot <= 7 { add(&CENSUS.put_len_4_7, 1); }
                else if tot <= 15 { add(&CENSUS.put_len_8_15, 1); }
                else if tot <= 31 { add(&CENSUS.put_len_16_31, 1); }
                else { add(&CENSUS.put_len_ge32, 1); }
                if m <= 3 && n <= 3 { add(&CENSUS.put_both_le3, 1); }
                if m <= 7 && n <= 7 { add(&CENSUS.put_both_le7, 1); }
                if m <= 15 && n <= 15 { add(&CENSUS.put_both_le15, 1); }
            }
            let (xi, yi) = (x as usize, y as usize);
            macro_rules! sim {
                ($t:expr, $h:expr) => {{
                    let mut hx = $h[xi];
                    let mut hy = $h[yi];
                    $t.step(&mut hx, &mut hy, aw, bw);
                    $h[xi] = hx;
                    $h[yi] = hy;
                }};
            }
            sim!(t0, h0); sim!(t3, h3); sim!(t3o, h3o);
            sim!(t7, h7); sim!(t7o, h7o); sim!(t15, h15); sim!(t15o, h15o);

            let word = self.tape.put(wx, wy);
            if aw <= bw {
                self.pop_tail(x, 0);
                self.insert(y, x, 0);
                self.set_word(x, word);
                if aw == bw {
                    self.cut(y, 0);
                    self.pop_tail(y, 1);
                } else {
                    self.set_width(y, bw - w);
                }
            } else {
                self.pop_tail(y, 1);
                self.insert(x, y, 1);
                self.set_word(y, word);
                self.set_width(x, aw - w);
            }
        }
        (*remaining, *steps) = (left, taken);
        let stock_stop = self.tape.stop;
        add(&CENSUS.tape_bytes_stock, (stock_stop - 256) as u64);
        add(&CENSUS.tape_bytes_k3, t3.bytes_written);
        add(&CENSUS.tape_bytes_k3_own, t3o.bytes_written);
        add(&CENSUS.tape_bytes_k7, t7.bytes_written);
        add(&CENSUS.tape_bytes_k7_own, t7o.bytes_written);
        add(&CENSUS.tape_bytes_k15, t15.bytes_written);
        add(&CENSUS.tape_bytes_k15_own, t15o.bytes_written);
        add(&CENSUS.own_hits_k0, t0.own_hits);
        add(&CENSUS.own_saved_k0, t0.own_saved);
        add(&CENSUS.own_hits_k3, t3o.own_hits);
        add(&CENSUS.own_saved_k3, t3o.own_saved);
        add(&CENSUS.own_hits_k7, t7o.own_hits);
        add(&CENSUS.own_saved_k7, t7o.own_saved);
        add(&CENSUS.own_hits_k15, t15o.own_hits);
        add(&CENSUS.own_saved_k15, t15o.own_saved);
        add(&CENSUS.pages_stock, stock_stop.div_ceil(4096) as u64);
        add(&CENSUS.pages_k3_own, t3o.stop.div_ceil(4096) as u64);
        add(&CENSUS.pages_k7_own, t7o.stop.div_ceil(4096) as u64);
        add(&CENSUS.pages_k15_own, t15o.stop.div_ceil(4096) as u64);
        max_u64(&CENSUS.max_stop_stock, stock_stop as u64);
        max_u64(&CENSUS.max_stop_k3_own, t3o.stop as u64);
        max_u64(&CENSUS.max_stop_k7_own, t7o.stop as u64);
        max_u64(&CENSUS.max_stop_k15_own, t15o.stop as u64);
    }
}

pub(super) fn print_monoid_census() {
    let g = |a: &AtomicU64| a.load(Ordering::Relaxed);
    let steps = g(&CENSUS.steps);
    let put_calls = g(&CENSUS.put_calls);
    let put_real = g(&CENSUS.put_real);
    let stock_b = g(&CENSUS.tape_bytes_stock);
    println!("=== MONOID CENSUS (Wikidata x1) ===");
    println!("blocks={} narrow={} wide={} spiral={} fallbacks={}",
        g(&CENSUS.blocks), g(&CENSUS.narrow_blocks), g(&CENSUS.wide_blocks), g(&CENSUS.spiral_blocks), g(&CENSUS.fallbacks));
    println!("steps={} self={} ({:.2}%) ties={} ({:.2}%) same_x_next={} ({:.2}%) same_y_next={} ({:.2}%)",
        steps, g(&CENSUS.self_steps), 100.0 * g(&CENSUS.self_steps) as f64 / steps as f64,
        g(&CENSUS.tie_steps), 100.0 * g(&CENSUS.tie_steps) as f64 / steps as f64,
        g(&CENSUS.same_x_next), 100.0 * g(&CENSUS.same_x_next) as f64 / steps as f64,
        g(&CENSUS.same_y_next), 100.0 * g(&CENSUS.same_y_next) as f64 / steps as f64);
    println!("put_calls={} id_x0={} ({:.2}%) id_y0={} ({:.2}%) real={} ({:.2}%)",
        put_calls, g(&CENSUS.put_id_x0), 100.0 * g(&CENSUS.put_id_x0) as f64 / put_calls as f64,
        g(&CENSUS.put_id_y0), 100.0 * g(&CENSUS.put_id_y0) as f64 / put_calls as f64,
        put_real, 100.0 * put_real as f64 / put_calls as f64);
    println!("real put len: <=3: {} ({:.2}%) | 4..7: {} ({:.2}%) | 8..15: {} ({:.2}%) | 16..31: {} ({:.2}%) | >=32: {} ({:.2}%)",
        g(&CENSUS.put_len_le3), 100.0 * g(&CENSUS.put_len_le3) as f64 / put_real as f64,
        g(&CENSUS.put_len_4_7), 100.0 * g(&CENSUS.put_len_4_7) as f64 / put_real as f64,
        g(&CENSUS.put_len_8_15), 100.0 * g(&CENSUS.put_len_8_15) as f64 / put_real as f64,
        g(&CENSUS.put_len_16_31), 100.0 * g(&CENSUS.put_len_16_31) as f64 / put_real as f64,
        g(&CENSUS.put_len_ge32), 100.0 * g(&CENSUS.put_len_ge32) as f64 / put_real as f64);
    println!("real put zero-tape-read: both<=3: {} ({:.2}%) | both<=7: {} ({:.2}%) | both<=15: {} ({:.2}%)",
        g(&CENSUS.put_both_le3), 100.0 * g(&CENSUS.put_both_le3) as f64 / put_real as f64,
        g(&CENSUS.put_both_le7), 100.0 * g(&CENSUS.put_both_le7) as f64 / put_real as f64,
        g(&CENSUS.put_both_le15), 100.0 * g(&CENSUS.put_both_le15) as f64 / put_real as f64);
    println!("tape_bytes: stock={} ({:.2} KiB/blk, max {} B, pages={})",
        stock_b, stock_b as f64 / 233.0 / 1024.0, g(&CENSUS.max_stop_stock), g(&CENSUS.pages_stock));
    println!("  K=0+own:  own_hits={} saved={} B ({:.2}% of stock)",
        g(&CENSUS.own_hits_k0), g(&CENSUS.own_saved_k0), 100.0 * g(&CENSUS.own_saved_k0) as f64 / stock_b as f64);
    println!("  K=3:      {} B ({:.2}% of stock) | K=3+own:  {} B ({:.2}% of stock, own_hits={}, saved={} B, max {} B, pages={})",
        g(&CENSUS.tape_bytes_k3), 100.0 * g(&CENSUS.tape_bytes_k3) as f64 / stock_b as f64,
        g(&CENSUS.tape_bytes_k3_own), 100.0 * g(&CENSUS.tape_bytes_k3_own) as f64 / stock_b as f64,
        g(&CENSUS.own_hits_k3), g(&CENSUS.own_saved_k3), g(&CENSUS.max_stop_k3_own), g(&CENSUS.pages_k3_own));
    println!("  K=7:      {} B ({:.2}% of stock) | K=7+own:  {} B ({:.2}% of stock, own_hits={}, saved={} B, max {} B, pages={})",
        g(&CENSUS.tape_bytes_k7), 100.0 * g(&CENSUS.tape_bytes_k7) as f64 / stock_b as f64,
        g(&CENSUS.tape_bytes_k7_own), 100.0 * g(&CENSUS.tape_bytes_k7_own) as f64 / stock_b as f64,
        g(&CENSUS.own_hits_k7), g(&CENSUS.own_saved_k7), g(&CENSUS.max_stop_k7_own), g(&CENSUS.pages_k7_own));
    println!("  K=15:     {} B ({:.2}% of stock) | K=15+own: {} B ({:.2}% of stock, own_hits={}, saved={} B, max {} B, pages={})",
        g(&CENSUS.tape_bytes_k15), 100.0 * g(&CENSUS.tape_bytes_k15) as f64 / stock_b as f64,
        g(&CENSUS.tape_bytes_k15_own), 100.0 * g(&CENSUS.tape_bytes_k15_own) as f64 / stock_b as f64,
        g(&CENSUS.own_hits_k15), g(&CENSUS.own_saved_k15), g(&CENSUS.max_stop_k15_own), g(&CENSUS.pages_k15_own));
    let bt = g(&CENSUS.bands_total);
    let bs = g(&CENSUS.bands_1_3) + g(&CENSUS.bands_4_7) + g(&CENSUS.bands_8_15);
    println!("bands={} same_node_split={} | lit={} ({:.2}%) | 1..3={} ({:.2}%) | 4..7={} ({:.2}%) | 8..15={} ({:.2}%) | LONG={} ({:.2}%)",
        bt, g(&CENSUS.bands_same_node_split),
        g(&CENSUS.bands_lit), 100.0 * g(&CENSUS.bands_lit) as f64 / bt as f64,
        g(&CENSUS.bands_1_3), 100.0 * g(&CENSUS.bands_1_3) as f64 / bt as f64,
        g(&CENSUS.bands_4_7), 100.0 * g(&CENSUS.bands_4_7) as f64 / bt as f64,
        g(&CENSUS.bands_8_15), 100.0 * g(&CENSUS.bands_8_15) as f64 / bt as f64,
        g(&CENSUS.bands_long), 100.0 * g(&CENSUS.bands_long) as f64 / bt as f64);
    println!("short bands total={} unique_short_words={} (dup ratio {:.2}x) | LONG hits={}/{} ({:.2}%) wasted_copy={} B unique_bytes={} B",
        bs, g(&CENSUS.short_unique_estimate), bs as f64 / g(&CENSUS.short_unique_estimate).max(1) as f64,
        g(&CENSUS.bands_long_dedup_hit), g(&CENSUS.bands_long),
        100.0 * g(&CENSUS.bands_long_dedup_hit) as f64 / g(&CENSUS.bands_long).max(1) as f64,
        g(&CENSUS.bands_long_dedup_bytes), g(&CENSUS.bands_long_unique_bytes));
}
"""
    osf_txt += extra_fn
    osf_rs.write_text(osf_txt)

    subprocess.run(
        ["cargo", "run", "--release", "--locked", "--example", "monoid_census", "--", str(CORPUS)],
        cwd=STAGE,
        check=True,
    )


if __name__ == "__main__":
    stage_and_run()
