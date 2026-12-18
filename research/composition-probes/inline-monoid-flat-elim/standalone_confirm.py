#!/usr/bin/env python3
"""Clean 2-binary standalone confirmation: unmodified stock OSF vs clean ord_regw_pre (ordered_lists + regword ordered_reduce + put_short16 + precopy LONG dedup)."""
import math
import os
import shutil
import statistics
import subprocess
import sys
import time
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE_DIR = ROOT / "target" / "probe-standalone"
CORPUS = ROOT / "target" / "corpora" / "wikidata.bz2"
RESULTS = HERE / "results"

T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365,
    8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145,
    15: 2.131, 16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086,
}

STANDALONE_DRIVER = r"""
#![forbid(unsafe_code)]
use std::hint::black_box;
use std::io::{BufRead, Read};
use std::sync::Arc;
use std::time::Instant;

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn decode_borrowed_pool(data: Arc<[u8]>, threads: usize, workers: usize) -> (usize, u64) {
    let mut r = mibz2::BzReader::parallel_in_memory_as(data, threads, Some(workers));
    let mut total = 0usize;
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    loop {
        let buf = r.fill_buf().expect("pool read");
        if buf.is_empty() {
            break;
        }
        let n = buf.len();
        total += n;
        h ^= n as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        h ^= u64::from(buf[0]);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        h ^= u64::from(buf[n - 1]);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        black_box(buf);
        r.consume(n);
    }
    (total, h)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args[1].as_str();
    let path = &args[2];
    let data: Arc<[u8]> = Arc::from(std::fs::read(path).expect("read corpus"));

    if mode == "verify" {
        let seq = mibz2::decode(&data).expect("seq");
        let h_seq = fnv1a64(&seq);
        let mut r = mibz2::BzReader::parallel_in_memory_as(Arc::clone(&data), 3, Some(2));
        let mut pool = Vec::new();
        r.read_to_end(&mut pool).expect("pool");
        assert_eq!(pool, seq, "pool mismatch");
        let whole = mibz2::decode_parallel(&data, 2).expect("whole");
        assert_eq!(whole, seq, "whole mismatch");
        assert!(mibz2::decode(&data[..data.len() / 2]).is_err(), "trunc accepted");
        let mut bad = data.to_vec();
        let last = bad.len() - 1;
        bad[last] ^= 0xFF;
        assert!(mibz2::decode(&bad).is_err(), "bad crc accepted");
        println!("VERIFY\t{}\t{:#018x}", seq.len(), h_seq);
        return;
    }

    let route = args[3].as_str();
    let copies: usize = args[4].parse().unwrap();
    let mut buf = Vec::with_capacity(data.len() * copies);
    for _ in 0..copies {
        buf.extend_from_slice(&data);
    }
    let input: Arc<[u8]> = Arc::from(buf);
    let expected = 209_700_196 * copies;
    let t0 = Instant::now();
    match route {
        "seq" => {
            let out = mibz2::decode(&input).expect("seq");
            assert_eq!(out.len(), expected);
            black_box(out);
        }
        "pool2" => {
            let (n, h) = decode_borrowed_pool(Arc::clone(&input), 3, 2);
            assert_eq!(n, expected);
            black_box(h);
        }
        "whole2" => {
            let out = mibz2::decode_parallel(&input, 2).expect("whole");
            assert_eq!(out.len(), expected);
            black_box(out);
        }
        _ => panic!("bad route {route}"),
    }
    let wall_ns = t0.elapsed().as_nanos() as u64;
    println!("ONE\t{route}\t{copies}\t{wall_ns}");
}
"""

CAND_PATCH_HELPERS = r"""
/// Pre-copy hash of `(prefix || a)` where `prefix.len() >= 16`, bit-identical to `long_hash`.
#[inline(always)]
fn long_hash_plus(prefix: &[u8], a: u8) -> u64 {
    let wlen = prefix.len();
    debug_assert!(wlen >= INLINE);
    let full_len = wlen + 1;
    let low = u64::from_le_bytes(prefix[0..8].try_into().unwrap());
    let tail8 = u64::from_le_bytes(prefix[wlen - 8..wlen].try_into().unwrap());
    let high = (tail8 >> 8) | (u64::from(a) << 56);
    let mid_off = full_len / 2 - 4;
    let middle = u64::from_le_bytes(prefix[mid_off..mid_off + 8].try_into().unwrap());
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (full_len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

fn ordered_lists_narrow(
    raw: &[u32],
    order: &[u32],
    n: u32,
    arena: &mut [u32],
    most: usize,
) -> (u32, u32) {
    let (a, ids) = arena.split_at_mut(4 * most);
    let (mut t, mut prev, mut y, mut start, mut widest) = (0usize, 0u32, 0usize, 0, 0);
    macro_rules! node {
        ($w:expr,$word:expr) => {{
            t += 1;
            let w = $w;
            widest = widest.max(w);
            let here = 4 * t;
            let data = [((t as u32 + 1) << 16) | (t as u32 - 1), 0, w, $word];
            a[here..here + 4].copy_from_slice(&data);
        }};
    }
    macro_rules! bottom {
        ($b:expr) => {{
            let b = $b;
            a[4 * y + 1] = ((b as u32) << 16) | prev;
            prev = y as u32;
            y = b;
        }};
    }
    for (i, sw) in raw.chunks_exact(3).enumerate() {
        let s = Strip::unpack(sw);
        if start < s.from {
            node!(s.from - start, 0);
            bottom!(t);
        }
        node!(s.width, flat_atom(s.byte));
        ids[i] = t as u32;
        start = s.from + s.width;
    }
    if start < n {
        node!(n - start, 0);
        bottom!(t);
    }
    let x = t;
    start = 0;
    for &j in order {
        let i = j as usize;
        let s = Strip::unpack(&raw[3 * i..3 * i + 3]);
        if start < s.to {
            node!(s.to - start, 0);
            bottom!(t);
        }
        bottom!(ids[i] as usize);
        start = s.to + s.width;
    }
    if start < n {
        node!(n - start, 0);
        bottom!(t);
    }
    a[4 * y + 1] = prev;
    a[1] |= y as u32;
    a[4 * x] &= 65535;
    let mut first = 1;
    if x < t {
        a[4 * (x + 1)] &= 0xffff_0000;
        a[4 * t] = (a[4 * t] & 65535) | (1 << 16);
        a[4] |= t as u32;
        first = x + 1;
    }
    a[0] = ((first as u32) << 16) | x as u32;
    a[2] = 0;
    a[3] = 0;
    ((t + 1) as u32, widest)
}

impl FlatSlice<'_> {
    #[inline(always)]
    fn put_short(&mut self, x: u32, y: u32) -> u32 {
        let m = (x >> 19) as usize;
        let n = (y >> 19) as usize;
        let p = self.stop;
        let len = m + n;
        if (m | n) >= INLINE || p + len > self.limit {
            return self.put(x, y);
        }
        let a = (x & FLAT_MASK) as usize;
        let b = (y & FLAT_MASK) as usize;
        let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
        let v: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
        self.v[p..p + INLINE].copy_from_slice(&u);
        self.v[p + m..p + m + INLINE].copy_from_slice(&v);
        self.stop = p + len;
        if len == 0 {
            0
        } else {
            ((len as u32) << 19) | (p as u32)
        }
    }
}

impl<L: Links> FlatSliceElim<'_, '_, L> {
    #[inline(always)]
    fn shift_narrow(&mut self, i: u32, at: u32, side: usize) -> u32 {
        let p = Narrow::prev(self.a, i, side);
        let next = Narrow::next(self.a, at, side);
        self.a[4 * i as usize + side] = (next << 16) | at;
        Narrow::set_next(self.a, at, side, i);
        if p != at {
            Narrow::set_prev(self.a, next, side, i);
            p
        } else {
            i
        }
    }

    #[inline(always)]
    fn merge_narrow(&mut self, x: u32, y: u32) -> (u32, u32) {
        let p = Narrow::prev(self.a, x, 0);
        let q = Narrow::prev(self.a, y, 1);
        if x == y {
            return (p, q);
        }
        let ay = self.a[y as usize * 4];
        let b = ay & 65535;
        let d = ay >> 16;
        self.a[x as usize * 4] = ay;
        Narrow::set_next(self.a, b, 0, x);
        if p == y {
            (x, q)
        } else {
            Narrow::set_prev(self.a, d, 0, x);
            (p, q)
        }
    }

    #[inline(never)]
    fn ordered_reduce_regword(&mut self, left: &mut u32, steps: &mut usize) {
        debug_assert_eq!(L::STRIDE, Narrow::STRIDE);
        let mut x = Narrow::prev(self.a, 0, 0);
        let mut y = Narrow::prev(self.a, 0, 1);
        let mut wx = self.width(x);
        let mut wy = self.width(y);
        let mut word_x = self.word(x);
        let mut word_y = self.word(y);
        let mut n = *left;
        let mut s = 0;
        while n != 0 {
            let z = wx.min(wy);
            assert!(z > 0 && z <= n);
            n -= z;
            s += 1;
            let w = if x == y {
                0
            } else {
                self.tape.put_short(word_x, word_y)
            };
            if self.tape.failed {
                return;
            }
            let m = if wx <= wy { x } else { y };
            self.set_word(m, w);
            self.set_width(m, z);
            if wx < wy {
                let next_x = self.shift_narrow(x, y, 0);
                wy -= wx;
                if next_x == x {
                    word_x = w;
                } else {
                    x = next_x;
                    wx = self.width(x);
                    word_x = self.word(x);
                }
            } else if wx > wy {
                let next_y = self.shift_narrow(y, x, 1);
                wx -= wy;
                if next_y == y {
                    word_y = w;
                } else {
                    y = next_y;
                    wy = self.width(y);
                    word_y = self.word(y);
                }
            } else {
                (x, y) = self.merge_narrow(x, y);
                wx = self.width(x);
                wy = self.width(y);
                word_x = self.word(x);
                word_y = self.word(y);
            }
        }
        Narrow::set_next(self.a, x, 0, 0);
        Narrow::set_next(self.a, y, 1, 0);
        Narrow::set_prev(self.a, 0, 0, x);
        Narrow::set_prev(self.a, 0, 1, y);
        self.set_width(x, wx);
        self.set_width(y, wy);
        *left = n;
        *steps = s;
    }
}
"""


def stage_tree(dest: Path, apply_cand: bool):
    dest.mkdir(parents=True, exist_ok=True)
    for sub in ("src", "examples"):
        p = dest / sub
        if p.exists():
            shutil.rmtree(p)
    shutil.copytree(ROOT / "src", dest / "src")
    shutil.copy2(ROOT / "Cargo.toml", dest / "Cargo.toml")
    shutil.copy2(ROOT / "Cargo.lock", dest / "Cargo.lock")
    (dest / "examples").mkdir()
    (dest / "examples" / "standalone_driver.rs").write_text(STANDALONE_DRIVER)

    cargo_lines = (dest / "Cargo.toml").read_text().splitlines()
    out_lines = []
    skip = False
    for ln in cargo_lines:
        if ln.startswith(("[[example]]", "[[bench]]", "[[test]]")):
            skip = True
        elif ln.startswith("["):
            skip = False
        if not skip:
            out_lines.append(ln)
    out_lines.append(
        '\n[[example]]\nname = "standalone_driver"\npath = "examples/standalone_driver.rs"\n'
    )
    (dest / "Cargo.toml").write_text("\n".join(out_lines) + "\n")

    if apply_cand:
        osf = dest / "src" / "open" / "endpoint" / "out_scratch_flat.rs"
        txt = osf.read_text()
        old_form = """        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, flat_atom(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                widest = widest.max(s.from - x);
                let id = e.node(s.from - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[0], id, 0);
            e.append_to(&mut terminals[1], id, 1);
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = e.node(s.to - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            e.append_to(&mut order[1], i + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[1], id, 1);
            e.append_to(&mut terminals[0], id, 0);
        }
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }"""
        new_form = """        let ordered = L::STRIDE == Narrow::STRIDE && ns > 0 && n > 0 && e.a.len() >= 4 * most + ns;
        let widest = if ordered {
            let (nodes, w) = ordered_lists_narrow(strips_raw, image_order, n, e.a, most);
            e.nodes = nodes;
            stats.open_nodes = nodes as usize - 1;
            w
        } else {
            e.node(0, 0);
            let mut widest = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                e.node(s.width, flat_atom(s.byte));
                widest = widest.max(s.width);
            }
            let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
            let mut x = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                if x < s.from {
                    widest = widest.max(s.from - x);
                    let id = e.node(s.from - x, 0);
                    e.append_to(&mut order[0], id, 0);
                    e.append_to(&mut terminals[1], id, 1);
                }
                e.append_to(&mut order[0], i as u32 + 1, 0);
                x = s.from + s.width;
            }
            if x < n {
                widest = widest.max(n - x);
                let id = e.node(n - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            x = 0;
            for &i in image_order.iter() {
                let idx = i as usize;
                let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
                if x < s.to {
                    widest = widest.max(s.to - x);
                    let id = e.node(s.to - x, 0);
                    e.append_to(&mut order[1], id, 1);
                    e.append_to(&mut terminals[0], id, 0);
                }
                e.append_to(&mut order[1], i + 1, 1);
                x = s.to + s.width;
            }
            if x < n {
                widest = widest.max(n - x);
                let id = e.node(n - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            stats.open_nodes = e.nodes as usize - 1;
            for side in 0..2 {
                e.close(side, terminals[side], order[side]);
            }
            widest
        };
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else if ordered {
            e.ordered_reduce_regword(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }"""
        assert old_form in txt
        txt = txt.replace(old_form, new_form, 1)

        old_seal = """                } else {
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
                    } else {
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        code
                    }
                };"""
        new_seal = """                } else {
                    let prefix = tape.bytes(p, wlen);
                    if !long_table.is_empty() {
                        let idx = long_hash_plus(prefix, a as u8) as usize & (LONG_TABLE - 1);
                        let old = long_table[idx] as usize;
                        if old != 0 && lens[old] == LONG {
                            let ob = super::super::long_word(&inline16[old], spelling);
                            if ob.len() == wlen + 1 && ob[wlen] == a as u8 && &ob[..wlen] == prefix {
                                old as u32
                            } else {
                                let start = spelling.len();
                                spelling.extend_from_slice(prefix);
                                spelling.push(a as u8);
                                let code = lens.len() as u32;
                                inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                                lens.push(LONG);
                                long_table[idx] = code;
                                code
                            }
                        } else {
                            let start = spelling.len();
                            spelling.extend_from_slice(prefix);
                            spelling.push(a as u8);
                            let code = lens.len() as u32;
                            inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        }
                    } else {
                        let start = spelling.len();
                        spelling.extend_from_slice(prefix);
                        spelling.push(a as u8);
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        code
                    }
                };"""
        assert old_seal in txt
        txt = txt.replace(old_seal, new_seal, 1)
        txt += "\n" + CAND_PATCH_HELPERS + "\n"
        osf.write_text(txt)


def run_one(bin_path: Path, route: str, copies: int):
    t0 = time.monotonic_ns()
    p = subprocess.Popen(
        [str(bin_path), "one", str(CORPUS), route, str(copies)],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    _, status, ru = os.wait4(p.pid, 0)
    proc_wall_ns = time.monotonic_ns() - t0
    out = p.stdout.read().decode()
    err = p.stderr.read().decode()
    p.stdout.close()
    p.stderr.close()
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"failed: status={status} stderr={err}")
    line = [l for l in out.splitlines() if l.startswith("ONE\t")][-1]
    decode_wall_ns = int(line.split("\t")[3])
    cpu_ns = int((ru.ru_utime + ru.ru_stime) * 1e9)
    return {
        "cpu_ns": cpu_ns,
        "decode_wall_ns": decode_wall_ns,
        "proc_wall_ns": proc_wall_ns,
        "maxrss_kib": ru.ru_maxrss,
        "minflt": ru.ru_minflt,
    }


def gmean_ci(ratios):
    logs = [math.log(r) for r in ratios]
    n = len(logs)
    mean = sum(logs) / n
    sd = math.sqrt(sum((x - mean) ** 2 for x in logs) / (n - 1))
    t = T95.get(n - 1, 2.0)
    half = t * sd / math.sqrt(n)
    return math.exp(mean), math.exp(mean - half), math.exp(mean + half)


def bench_route(bins, route, copies, rounds, out_tsv: Path):
    for _, bp in bins:
        run_one(bp, route, copies)
    recs = []
    for r in range(rounds):
        order = list(bins)
        if r % 2 == 1:
            order.reverse()
        for name, bp in order:
            d = run_one(bp, route, copies)
            d["round"] = r
            d["arm"] = name
            recs.append(d)
    out_tsv.parent.mkdir(parents=True, exist_ok=True)
    cols = ["round", "arm", "cpu_ns", "decode_wall_ns", "proc_wall_ns", "maxrss_kib", "minflt"]
    with out_tsv.open("w") as f:
        f.write("\t".join(cols) + "\n")
        for d in recs:
            f.write("\t".join(str(d[c]) for c in cols) + "\n")

    by_arm = defaultdict(list)
    by_round = defaultdict(dict)
    for d in recs:
        by_arm[d["arm"]].append(d)
        by_round[d["round"]][d["arm"]] = d
    s_cpu = statistics.median(x["cpu_ns"] for x in by_arm["stock"]) / 1e6
    c_cpu = statistics.median(x["cpu_ns"] for x in by_arm["cand"]) / 1e6
    s_w = statistics.median(x["decode_wall_ns"] for x in by_arm["stock"]) / 1e6
    c_w = statistics.median(x["decode_wall_ns"] for x in by_arm["cand"]) / 1e6
    s_rss = statistics.median(x["maxrss_kib"] for x in by_arm["stock"]) / 1024.0
    c_rss = statistics.median(x["maxrss_kib"] for x in by_arm["cand"]) / 1024.0
    s_flt = statistics.median(x["minflt"] for x in by_arm["stock"])
    c_flt = statistics.median(x["minflt"] for x in by_arm["cand"])
    cr = [by_round[r]["cand"]["cpu_ns"] / by_round[r]["stock"]["cpu_ns"] for r in range(rounds)]
    wr = [by_round[r]["cand"]["decode_wall_ns"] / by_round[r]["stock"]["decode_wall_ns"] for r in range(rounds)]
    cg, clo, chi = gmean_ci(cr)
    wg, wlo, whi = gmean_ci(wr)
    wins = sum(1 for x in cr if x < 1.0)
    print(
        f"STANDALONE {route:<6} x{copies} ({rounds}r): "
        f"cpu {s_cpu:.1f}->{c_cpu:.1f} ms ({cg:.4f} [{clo:.4f}, {chi:.4f}], {wins}/{rounds} wins) | "
        f"wall {s_w:.1f}->{c_w:.1f} ms ({wg:.4f} [{wlo:.4f}, {whi:.4f}]) | "
        f"rss {s_rss:.1f}->{c_rss:.1f} MiB | minflt {s_flt:.0f}->{c_flt:.0f}"
    )


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else "all"
    stock_dir = BASE_DIR / "stock"
    cand_dir = BASE_DIR / "cand"
    if mode in ("build", "all"):
        stage_tree(stock_dir, apply_cand=False)
        stage_tree(cand_dir, apply_cand=True)
        # Share Cargo.lock; build standalone_driver in both
        subprocess.run(["cargo", "build", "--release", "--locked", "--example", "standalone_driver"], cwd=stock_dir, check=True)
        subprocess.run(["cargo", "build", "--release", "--locked", "--example", "standalone_driver"], cwd=cand_dir, check=True)
        # Run full lib test suite on cand!
        subprocess.run(["cargo", "test", "--release", "--locked", "--lib"], cwd=cand_dir, check=True)
    stock_bin = stock_dir / "target" / "release" / "examples" / "standalone_driver"
    cand_bin = cand_dir / "target" / "release" / "examples" / "standalone_driver"
    if mode in ("verify", "all"):
        v0 = subprocess.check_output([str(stock_bin), "verify", str(CORPUS)], text=True).strip()
        v1 = subprocess.check_output([str(cand_bin), "verify", str(CORPUS)], text=True).strip()
        print("STOCK:", v0)
        print("CAND: ", v1)
        assert v0 == v1, f"verify mismatch: {v0} vs {v1}"
    if mode in ("bench", "all"):
        bins = [("stock", stock_bin), ("cand", cand_bin)]
        bench_route(bins, "seq", 1, 12, RESULTS / "standalone_seq_x1.tsv")
        bench_route(bins, "pool2", 2, 12, RESULTS / "standalone_pool2_x2.tsv")
        bench_route(bins, "whole2", 2, 12, RESULTS / "standalone_whole2_x2.tsv")


if __name__ == "__main__":
    main()
