#!/usr/bin/env python3
"""Stage v2 multi-arm causal ablation benchmark & verifier into target/regword-stage/bench."""
from pathlib import Path
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
STAGE = ROOT / "target" / "regword-stage" / "bench"

INPUTS = [
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "README.md",
    "src",
]

MODE_MOD = r"""
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

/// 0 = stock (shipped OSF)
/// 1 = ordered_only (Persistent II §248 ordered_lists/reduce + put_short, stock OSF tour)
/// 2 = reg32_only (RegWord32 on stock eliminate, stock OSF tour)
/// 3 = reg32_ord (RegWord32 + ordered_lists/reduce, stock OSF tour)
/// 4 = reg64_ord (RegWord64 + ordered_lists/reduce, stock OSF tour)
/// 5 = reg32_split_v2 (RegWord32 + ordered_reduce + FlatDict + SplitTourV2)
/// 6 = reg32_flat_spell (RegWord32 + ordered_reduce + FlatDict + StockTapeFlatSpell)
/// 7 = reg64_flat_spell (RegWord64 + ordered_reduce + FlatDict + StockTapeFlatSpell)
pub static MODE: AtomicU8 = AtomicU8::new(0);
pub static PROFILE: AtomicU8 = AtomicU8::new(0);

pub static T_PASS1_NS: AtomicU64 = AtomicU64::new(0);
pub static T_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
pub static T_WIRE_NS: AtomicU64 = AtomicU64::new(0);
pub static T_PHASE1_NS: AtomicU64 = AtomicU64::new(0);
pub static T_PHASE2_NS: AtomicU64 = AtomicU64::new(0);

#[inline(always)]
pub fn mode() -> u8 {
    MODE.load(Ordering::Relaxed)
}

pub fn set_mode(m: u8) {
    MODE.store(m, Ordering::SeqCst);
}

pub fn set_profile(on: bool) {
    PROFILE.store(u8::from(on), Ordering::SeqCst);
}

pub fn reset_timers() {
    T_PASS1_NS.store(0, Ordering::Relaxed);
    T_INDUCE_NS.store(0, Ordering::Relaxed);
    T_WIRE_NS.store(0, Ordering::Relaxed);
    T_PHASE1_NS.store(0, Ordering::Relaxed);
    T_PHASE2_NS.store(0, Ordering::Relaxed);
}

pub fn timers_ms() -> (f64, f64, f64, f64, f64) {
    (
        T_PASS1_NS.load(Ordering::Relaxed) as f64 / 1e6,
        T_INDUCE_NS.load(Ordering::Relaxed) as f64 / 1e6,
        T_WIRE_NS.load(Ordering::Relaxed) as f64 / 1e6,
        T_PHASE1_NS.load(Ordering::Relaxed) as f64 / 1e6,
        T_PHASE2_NS.load(Ordering::Relaxed) as f64 / 1e6,
    )
}
"""

ORDERED_ONLY_APPEND = r"""
pub(super) fn long_hash_pub(bytes: &[u8]) -> u64 { long_hash(bytes) }
pub(super) fn begin_inline_reset_pub(reserve: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    begin_inline_reset(reserve, inline16, lens)
}

fn ordered_lists_stock(raw: &[u32], order: &[u32], n: u32, arena: &mut [u32], most: usize) -> (u32, u32) {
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
    fn put_short_stock(&mut self, x: u32, y: u32) -> u32 {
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
        if len == 0 { 0 } else { ((len as u32) << 19) | (p as u32) }
    }
}

impl<L: Links> FlatSliceElim<'_, '_, L> {
    #[inline(always)]
    fn shift_narrow_stock(&mut self, i: u32, at: u32, side: usize) -> u32 {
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
    fn merge_narrow_stock(&mut self, x: u32, y: u32) -> (u32, u32) {
        let p = Narrow::prev(self.a, x, 0);
        let q = Narrow::prev(self.a, y, 1);
        if x == y { return (p, q); }
        let ay = self.a[y as usize * 4];
        let b = ay & 65535;
        let d = ay >> 16;
        self.a[x as usize * 4] = ay;
        Narrow::set_next(self.a, b, 0, x);
        if p == y { (x, q) } else { Narrow::set_prev(self.a, d, 0, x); (p, q) }
    }
    #[inline(never)]
    fn ordered_reduce_stock(&mut self, left: &mut u32, steps: &mut usize) {
        let mut x = Narrow::prev(self.a, 0, 0);
        let mut y = Narrow::prev(self.a, 0, 1);
        let mut wx = self.width(x);
        let mut wy = self.width(y);
        let mut n = *left;
        let mut s = 0;
        while n != 0 {
            let z = wx.min(wy);
            assert!(z > 0 && z <= n);
            n -= z;
            s += 1;
            let w = if x == y { 0 } else { self.tape.put_short_stock(self.word(x), self.word(y)) };
            if self.tape.failed { return; }
            let m = if wx <= wy { x } else { y };
            self.set_word(m, w);
            self.set_width(m, z);
            if wx < wy {
                x = self.shift_narrow_stock(x, y, 0);
                wy -= wx;
                wx = self.width(x);
            } else if wx > wy {
                y = self.shift_narrow_stock(y, x, 1);
                wx -= wy;
                wy = self.width(y);
            } else {
                (x, y) = self.merge_narrow_stock(x, y);
                wx = self.width(x);
                wy = self.width(y);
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

impl Kernel {
    pub(super) fn induced_out_scratch_flat_with_ordered<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        let tape = FlatSlice::create(scratch_out)?;
        let Kernel { bands, spelling, edges, inline16, lens, .. } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = FlatSliceElim::<L> { a: arena, tape, nodes: 0, _links: std::marker::PhantomData };
        let ordered = L::STRIDE == Narrow::STRIDE && ns > 0 && n > 0 && e.a.len() >= 4 * most + ns;
        let widest = if ordered {
            let (nodes, w) = ordered_lists_stock(strips_raw, image_order, n, e.a, most);
            e.nodes = nodes;
            stats.open_nodes = nodes as usize - 1;
            w
        } else {
            return None;
        };
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.ordered_reduce_stock(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        if e.tape.failed { return None; }
        e.assign_bottom(stats.retained as u32);
        let live_nodes_words = L::STRIDE * e.nodes as usize;
        let tape = e.tape;
        const LONG_TABLE: usize = 1024;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(live_nodes_words);
        let long_table = if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else {
            &mut [][..]
        };
        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = live[id as usize * L::STRIDE + L::STRIDE - 2];
                let node_word = live[id as usize * L::STRIDE + L::STRIDE - 1];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                let (p, wlen) = tape.get(node_word);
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
                        if old != 0 && lens[old] == LONG && super::super::long_word(&inline16[old], spelling) == bytes {
                            spelling.truncate(start);
                            old as u32
                        } else {
                            let code = lens.len() as u32;
                            inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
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
                };
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(live, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        Some(cursors)
    }
}
"""

BENCH_MAIN = r"""
use std::hint::black_box;
use std::io::Read;
use std::time::Instant;

const ALL_ARMS: [&str; 6] = [
    "stock",
    "ordered_only",
    "v4_avx2_full",
    "ord_v4_safe",
    "ord_v4_avx2_pshufb",
    "ord_v4_avx2_full",
];

fn mode_id(name: &str) -> u8 {
    match name {
        "stock" => 0,
        "ordered_only" => 1,
        "reg32_only" => 2,
        "reg32_ord" => 3,
        "reg64_ord" => 4,
        "reg32_split_v2" => 5,
        "reg32_flat_spell" => 6,
        "reg64_flat_spell" => 7,
        "dual_page" => 8,
        "ord_dual_page" => 9,
        "reg32_dual_page" => 10,
        "dual_swar" => 11,
        "dual_avx2" => 12,
        "ord_dual_swar" => 13,
        "ord_dual_avx2" => 14,
        "packed_safe_512" => 15,
        "packed_avx2_512" => 16,
        "packed_avx2_1024" => 17,
        "ord_packed_safe_512" => 18,
        "ord_packed_avx2_512" => 19,
        "ord_packed_avx2_1024" => 20,
        "v4_avx2_full" => 21,
        "ord_v4_safe" => 22,
        "ord_v4_avx2_pshufb" => 23,
        "ord_v4_avx2_full" => 24,
        _ => panic!("unknown arm: {name}"),
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for chunk in bytes.chunks_exact(8) {
        h ^= u64::from_le_bytes(chunk.try_into().unwrap());
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    for &b in bytes.chunks_exact(8).remainder() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn run_malformed_parity(valid_bz2: &[u8]) {
    let mut cases: Vec<(&str, Vec<u8>)> = Vec::new();
    cases.push(("empty", Vec::new()));
    cases.push(("short_magic", b"BZh9".to_vec()));
    cases.push(("bad_magic", b"BZh0123456".to_vec()));
    cases.push(("trunc_100", valid_bz2[..100.min(valid_bz2.len())].to_vec()));
    cases.push(("trunc_half", valid_bz2[..valid_bz2.len() / 2].to_vec()));
    let mut bad_crc = valid_bz2.to_vec();
    bad_crc[12] ^= 0xFF;
    cases.push(("corrupt_block_crc", bad_crc));
    let mut trailing = valid_bz2.to_vec();
    trailing.extend_from_slice(b"GARBAGE");
    cases.push(("trailing_garbage", trailing));
    let mut bad_end_crc = valid_bz2.to_vec();
    let l = bad_end_crc.len();
    bad_end_crc[l - 2] ^= 0x55;
    cases.push(("corrupt_end_crc", bad_end_crc));
    let mut bad_payload = valid_bz2.to_vec();
    bad_payload[500] ^= 0x80;
    cases.push(("corrupt_payload", bad_payload));

    for (name, input) in &cases {
        mibz2::probe_mode::set_mode(0);
        let ref_par = mibz2::decode_parallel(input, 2).map_err(|e| format!("{:?}", e.kind));
        let ref_pool = {
            let mut out = Vec::new();
            mibz2::pooled::decode_pooled_with(input, 2, 1, |c| out.extend_from_slice(c))
                .map(|()| out)
                .map_err(|e| format!("{:?}", e.kind))
        };
        for &arm in &ALL_ARMS[1..] {
            mibz2::probe_mode::set_mode(mode_id(arm));
            let got_par = mibz2::decode_parallel(input, 2).map_err(|e| format!("{:?}", e.kind));
            let got_pool = {
                let mut out = Vec::new();
                mibz2::pooled::decode_pooled_with(input, 2, 1, |c| out.extend_from_slice(c))
                    .map(|()| out)
                    .map_err(|e| format!("{:?}", e.kind))
            };
            assert_eq!(got_par, ref_par, "decode_parallel mismatch on {name} arm={arm}");
            assert_eq!(got_pool, ref_pool, "decode_pooled mismatch on {name} arm={arm}");
        }
    }
    println!("MALFORMED_PARITY: {}/{} cases x 7 arms x 2 APIs PASS", cases.len(), cases.len());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("help");
    match cmd {
        "verify" => {
            let bz2 = std::fs::read(&args[2]).expect("read bz2");
            let raw = std::fs::read(&args[3]).expect("read raw");
            for &arm in &ALL_ARMS {
                mibz2::probe_mode::set_mode(mode_id(arm));
                mibz2::probe_mode::set_profile(false);
                for w in [1usize, 2] {
                    let mut got = Vec::with_capacity(raw.len());
                    mibz2::pooled::decode_pooled_with(&bz2, w + 1, w, |c| got.extend_from_slice(c))
                        .expect("pooled");
                    assert_eq!(got.len(), raw.len(), "pooled len mismatch arm={arm} w={w}");
                    assert_eq!(got, raw, "pooled byte mismatch arm={arm} w={w}");
                }
                let got_par = mibz2::decode_parallel(&bz2, 2).expect("parallel");
                assert_eq!(got_par, raw, "decode_parallel mismatch arm={arm}");
                let mut rdr = mibz2::BzReader::new(std::io::Cursor::new(&bz2));
                let mut got_seq = Vec::with_capacity(raw.len());
                rdr.read_to_end(&mut got_seq).expect("seq");
                assert_eq!(got_seq, raw, "BzReader::new mismatch arm={arm}");
                println!("VERIFY PASS: {arm}");
            }
            run_malformed_parity(&bz2);
        }
        "profile" => {
            let bz2 = std::fs::read(&args[2]).expect("read bz2");
            let raw = std::fs::read(&args[3]).expect("read raw");
            let rounds: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(5);
            mibz2::probe_mode::set_profile(true);
            println!("round\tarm\twall_ms\tpass1_ms\tinduce_ms\twire_ms\tphase1_ms\tphase2_ms\tinv_sum_ms");
            // Warmup once
            mibz2::probe_mode::set_mode(0);
            mibz2::pooled::decode_pooled_with(&bz2, 2, 1, |c| { black_box(c[0]); }).unwrap();
            for r in 0..rounds {
                let mut order: Vec<usize> = (0..ALL_ARMS.len()).collect();
                if r % 2 == 1 { order.reverse(); }
                for idx in order {
                    let arm = ALL_ARMS[idx];
                    mibz2::probe_mode::set_mode(mode_id(arm));
                    mibz2::probe_mode::reset_timers();
                    let t0 = Instant::now();
                    let mut total = 0usize;
                    let mut acc = 0u64;
                    mibz2::pooled::decode_pooled_with(&bz2, 2, 1, |c| {
                        total += c.len();
                        acc ^= black_box(c[0] as u64);
                    })
                    .expect("pooled");
                    let wall = t0.elapsed().as_secs_f64() * 1e3;
                    assert_eq!(total, raw.len());
                    black_box(acc);
                    let (p1, ind, w, ph1, ph2) = mibz2::probe_mode::timers_ms();
                    let inv = p1 + ind + w + ph1 + ph2;
                    println!("{r}\t{arm}\t{wall:.2}\t{p1:.2}\t{ind:.2}\t{w:.2}\t{ph1:.2}\t{ph2:.2}\t{inv:.2}");
                }
            }
        }
        "bench" => {
            let bz2_1 = std::fs::read(&args[2]).expect("read bz2");
            let copies: usize = args[3].parse().expect("copies");
            let workers: usize = args[4].parse().expect("workers");
            let rounds: usize = args[5].parse().expect("rounds");
            let contract = args[6].as_str();
            let arms: Vec<&str> = args[7..].iter().map(|s| s.as_str()).collect();
            let mut bz2 = Vec::with_capacity(bz2_1.len() * copies);
            for _ in 0..copies {
                bz2.extend_from_slice(&bz2_1);
            }
            mibz2::probe_mode::set_profile(false);

            mibz2::probe_mode::set_mode(0);
            let mut ref_len = 0usize;
            let mut ref_hash = 0u64;
            if contract == "pool" {
                mibz2::pooled::decode_pooled_with(&bz2, workers + 1, workers, |c| {
                    ref_len += c.len();
                    ref_hash = ref_hash.wrapping_add(fnv1a(c));
                })
                .expect("warmup");
            } else {
                let v = mibz2::decode_parallel(&bz2, workers).expect("warmup");
                ref_len = v.len();
                ref_hash = fnv1a(&v);
            }

            println!("round\tarm\tcontract\tworkers\twall_ms\tbytes\thash");
            for r in 0..rounds {
                let mut order: Vec<usize> = (0..arms.len()).collect();
                if r % 2 == 1 { order.reverse(); }
                for &idx in &order {
                    let arm = arms[idx];
                    mibz2::probe_mode::set_mode(mode_id(arm));
                    let t0 = Instant::now();
                    let (got_len, got_hash) = if contract == "pool" {
                        let mut len = 0usize;
                        let mut h = 0u64;
                        mibz2::pooled::decode_pooled_with(&bz2, workers + 1, workers, |c| {
                            len += c.len();
                            h = h.wrapping_add(fnv1a(c));
                        })
                        .expect("decode");
                        (len, h)
                    } else {
                        let v = mibz2::decode_parallel(&bz2, workers).expect("decode");
                        let len = v.len();
                        let h = fnv1a(&v);
                        black_box(v);
                        (len, h)
                    };
                    let dt = t0.elapsed().as_secs_f64() * 1e3;
                    assert_eq!(got_len, ref_len, "len mismatch arm={arm}");
                    assert_eq!(got_hash, ref_hash, "hash mismatch arm={arm}");
                    println!("{r}\t{arm}\t{contract}\t{workers}\t{dt:.3}\t{got_len}\t{got_hash:016x}");
                }
            }
        }
        _ => panic!("usage: bench_run verify|profile|bench ..."),
    }
}
"""

def stage():
    if STAGE.exists():
        for child in list(STAGE.iterdir()):
            if child.name == "target":
                continue
            if child.is_dir():
                shutil.rmtree(child)
            else:
                child.unlink()
    else:
        STAGE.mkdir(parents=True)

    for item in INPUTS:
        src = ROOT / item
        dst = STAGE / item
        if src.is_dir():
            shutil.copytree(src, dst)
        else:
            shutil.copy2(src, dst)

    shutil.copy2(HERE / "src" / "regword_flat.rs", STAGE / "src" / "open" / "endpoint" / "regword_flat.rs")
    shutil.copy2(HERE / "src" / "split_tour.rs", STAGE / "src" / "open" / "split_tour.rs")
    shutil.copy2(HERE / "src" / "dual_page_tour.rs", STAGE / "src" / "open" / "dual_page_tour.rs")
    shutil.copy2(HERE / "src" / "dual_page_v2.rs", STAGE / "src" / "open" / "dual_page_v2.rs")
    shutil.copy2(HERE / "src" / "packed_quantum_v3.rs", STAGE / "src" / "open" / "packed_quantum_v3.rs")
    shutil.copy2(HERE / "src" / "packed_quantum_v4.rs", STAGE / "src" / "open" / "packed_quantum_v4.rs")

    cargo_toml = (STAGE / "Cargo.toml").read_text()
    cut = cargo_toml.find("\n[[bench]]")
    if cut == -1:
        cut = cargo_toml.find("\n[[example]]")
    if cut != -1:
        cargo_toml = cargo_toml[:cut]
    cargo_toml += '\n[[bin]]\nname = "bench_run"\npath = "src/bin/bench_run.rs"\n'
    (STAGE / "Cargo.toml").write_text(cargo_toml)

    (STAGE / "src" / "probe_mode.rs").write_text(MODE_MOD)
    (STAGE / "src" / "bin").mkdir(exist_ok=True)
    (STAGE / "src" / "bin" / "bench_run.rs").write_text(BENCH_MAIN)

    lib_rs = (STAGE / "src" / "lib.rs").read_text()
    lib_rs = lib_rs.replace("pub mod bits;\n", "pub mod bits;\npub mod probe_mode;\n", 1)
    (STAGE / "src" / "lib.rs").write_text(lib_rs)

    osf_path = STAGE / "src" / "open" / "endpoint" / "out_scratch_flat.rs"
    osf_path.write_text(osf_path.read_text() + ORDERED_ONLY_APPEND)

    # Gate Phase 1 / Phase 2 timers in stock out_tail_tour.rs too (zero overhead when PROFILE == 0)
    ott_path = STAGE / "src" / "open" / "out_tail_tour.rs"
    ott = ott_path.read_text()
    ott = ott.replace(
        "        let phase1 = self.run_out_u16_v2(",
        "        let _t_p1 = if crate::probe_mode::PROFILE.load(std::sync::atomic::Ordering::Relaxed) != 0 { Some(std::time::Instant::now()) } else { None };\n        let phase1 = self.run_out_u16_v2(",
        1,
    )
    ott = ott.replace(
        "        for (a, e) in at.into_iter().zip(initial) {",
        "        if let Some(t) = _t_p1 { crate::probe_mode::T_PHASE1_NS.fetch_add(t.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed); }\n        for (a, e) in at.into_iter().zip(initial) {",
        1,
    )
    ott = ott.replace(
        "        let ok = self.spell_out_u16_v2::<FLAT_LONG>(",
        "        let _t_p2 = if crate::probe_mode::PROFILE.load(std::sync::atomic::Ordering::Relaxed) != 0 { Some(std::time::Instant::now()) } else { None };\n        let ok = self.spell_out_u16_v2::<FLAT_LONG>(",
        1,
    )
    ott = ott.replace(
        "        if !ok {",
        "        if let Some(t) = _t_p2 { crate::probe_mode::T_PHASE2_NS.fetch_add(t.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed); }\n        if !ok {",
        1,
    )
    ott_path.write_text(ott)

    ep_path = STAGE / "src" / "open" / "endpoint.rs"
    ep = ep_path.read_text()
    ep_anchor = '#[cfg(feature = "out-scratch-flat")]\nmod out_scratch_flat;'
    assert ep_anchor in ep
    ep = ep.replace(
        ep_anchor,
        ep_anchor + '\n#[cfg(feature = "out-scratch-flat")]\npub(in crate::open) mod regword_flat;',
        1,
    )
    ep_path.write_text(ep)

    open_path = STAGE / "src" / "open.rs"
    open_rs = open_path.read_text()

    mod_anchor = '#[cfg(feature = "out-scratch-flat")]\nmod out_tail_tour;'
    assert mod_anchor in open_rs
    open_rs = open_rs.replace(
        mod_anchor,
        mod_anchor
        + '\n#[cfg(feature = "out-scratch-flat")]\nmod split_tour;'
        + '\n#[cfg(feature = "out-scratch-flat")]\nmod dual_page_tour;'
        + '\n#[cfg(feature = "out-scratch-flat")]\nmod dual_page_v2;'
        + '\n#[cfg(feature = "out-scratch-flat")]\nmod packed_quantum_v3;'
        + '\n#[cfg(feature = "out-scratch-flat")]\nmod packed_quantum_v4;',
        1,
    )

    k_anchor = '    #[cfg(feature = "out-scratch-flat")]\n    tour: out_tail_tour::Arena,'
    assert k_anchor in open_rs
    open_rs = open_rs.replace(
        k_anchor,
        k_anchor
            + '\n    #[cfg(feature = "out-scratch-flat")]\n    split_tour: split_tour::SplitArena,'
            + '\n    #[cfg(feature = "out-scratch-flat")]\n    dual_tour: dual_page_tour::DualPageArena,'
            + '\n    #[cfg(feature = "out-scratch-flat")]\n    dual_v2: dual_page_v2::DualPageV2Arena,'
            + '\n    #[cfg(feature = "out-scratch-flat")]\n    packed_v3: packed_quantum_v3::PackedQuantumArena,'
            + '\n    #[cfg(feature = "out-scratch-flat")]\n    packed_v4: packed_quantum_v4::PackedQuantumV4Arena,'
            + '\n    #[cfg(feature = "out-scratch-flat")]\n    part: endpoint::regword_flat::FlatDict,'
            + '\n    #[cfg(feature = "out-scratch-flat")]\n    word64: Vec<u64>,',
        1,
    )

    ind_anchor = '        #[cfg(feature = "out-scratch-flat")]\n        return self.induced_out_scratch_flat(ns, n, thin, stats, tail);'
    assert ind_anchor in open_rs
    ind_new = """        #[cfg(feature = "out-scratch-flat")]
        {
            return match crate::probe_mode::mode() {
                0 | 8 | 11 | 12 | 15 | 16 | 17 | 21 => {
                    self.part.active = false;
                    self.induced_out_scratch_flat(ns, n, thin, stats, tail)
                }
                1 | 9 | 13 | 14 | 18 | 19 | 20 | 22 | 23 | 24 => self.induced_ordered_only(ns, n, thin, stats, tail),
                2 => self.induced_regword::<false, false, false>(ns, n, thin, stats, tail),
                3 | 10 => self.induced_regword::<false, true, false>(ns, n, thin, stats, tail),
                4 => self.induced_regword::<true, true, false>(ns, n, thin, stats, tail),
                5 | 6 => self.induced_regword::<false, true, true>(ns, n, thin, stats, tail),
                _ => self.induced_regword::<true, true, true>(ns, n, thin, stats, tail),
            };
        }"""
    open_rs = open_rs.replace(ind_anchor, ind_new, 1)

    wide_anchor = '        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;'
    assert wide_anchor in open_rs
    open_rs = open_rs.replace(
        wide_anchor,
        '        #[cfg(feature = "out-scratch-flat")]\n'
        '        let total_codes = if self.part.active { self.part.total_codes() } else { self.lens.len() };\n'
        '        #[cfg(not(feature = "out-scratch-flat"))]\n'
        '        let total_codes = self.lens.len();\n'
        '        let wide = total_codes - 1 > (u32::MAX >> bits) as usize;',
        1,
    )
    xor_anchor = '        let xor = !lanes::fits(wide, self.lens.len(), m, bits);'
    assert xor_anchor in open_rs
    open_rs = open_rs.replace(
        xor_anchor,
        '        let xor = !lanes::fits(wide, total_codes, m, bits);',
        1,
    )

    walk_anchor = '        #[cfg(feature = "out-scratch-flat")]\n        if self.tour.try_walk('
    assert walk_anchor in open_rs
    walk_new = """        #[cfg(feature = "out-scratch-flat")]
        match crate::probe_mode::mode() {
            21 | 24 => {
                if self.packed_v4.try_walk::<true, true>(
                    &mut self.edges[..m],
                    self.predecessor.is_none() && self.extra.is_empty(),
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                ) {
                    return;
                }
            }
            22 => {
                if self.packed_v4.try_walk::<false, false>(
                    &mut self.edges[..m],
                    self.predecessor.is_none() && self.extra.is_empty(),
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                ) {
                    return;
                }
            }
            23 => {
                if self.packed_v4.try_walk::<true, false>(
                    &mut self.edges[..m],
                    self.predecessor.is_none() && self.extra.is_empty(),
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                ) {
                    return;
                }
            }
            15 | 18 => {
                if self.packed_v3.try_walk::<false, 512>(
                    &mut self.edges[..m],
                    self.predecessor.is_none() && self.extra.is_empty(),
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                ) {
                    return;
                }
            }
            16 | 19 => {
                if self.packed_v3.try_walk::<true, 512>(
                    &mut self.edges[..m],
                    self.predecessor.is_none() && self.extra.is_empty(),
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                ) {
                    return;
                }
            }
            17 | 20 => {
                if self.packed_v3.try_walk::<true, 1024>(
                    &mut self.edges[..m],
                    self.predecessor.is_none() && self.extra.is_empty(),
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                ) {
                    return;
                }
            }
            11 | 13 => {
                if self.dual_v2.try_walk::<false>(
                    &mut self.edges[..m],
                    self.predecessor.is_none() && self.extra.is_empty(),
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                ) {
                    return;
                }
            }
            12 | 14 => {
                if self.dual_v2.try_walk::<true>(
                    &mut self.edges[..m],
                    self.predecessor.is_none() && self.extra.is_empty(),
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                ) {
                    return;
                }
            }
            8..=10 => {
                if self.dual_tour.try_walk(
                    &mut self.edges[..m],
                    self.predecessor.is_none() && self.extra.is_empty(),
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                ) {
                    return;
                }
            }
            _ => {}
        }
        #[cfg(feature = "out-scratch-flat")]
        if self.part.active {
            let ok = if crate::probe_mode::mode() == 5 {
                self.split_tour.try_walk_split_v2(
                    &mut self.edges[..m],
                    self.predecessor.is_none() && self.extra.is_empty(),
                    mark,
                    bits,
                    &self.part,
                    &self.spelling,
                    n,
                    out,
                )
            } else {
                self.split_tour.try_walk_stock_tape_flat(
                    &mut self.edges[..m],
                    self.predecessor.is_none() && self.extra.is_empty(),
                    mark,
                    bits,
                    &self.part,
                    &self.spelling,
                    n,
                    out,
                )
            };
            if ok {
                return;
            }
            self.part.materialize_stock(&mut self.inline16, &mut self.lens);
            self.part.active = false;
        }
        #[cfg(feature = "out-scratch-flat")]
        if self.tour.try_walk("""
    open_rs = open_rs.replace(walk_anchor, walk_new, 1)

    p1_a = '        out.resize(n as usize + INLINE, 0);'
    open_rs = open_rs.replace(
        p1_a,
        '        let _t_p1 = if crate::probe_mode::PROFILE.load(std::sync::atomic::Ordering::Relaxed) != 0 { Some(std::time::Instant::now()) } else { None };\n        out.resize(n as usize + INLINE, 0);',
        1,
    )
    p1_b = '        if over || f.m > cap.m || ns > cap.strips {'
    open_rs = open_rs.replace(
        p1_b,
        '        if let Some(t) = _t_p1 { crate::probe_mode::T_PASS1_NS.fetch_add(t.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed); }\n        if over || f.m > cap.m || ns > cap.strips {',
        1,
    )
    ind_a = '        let mut cursors = if INDUCE {'
    open_rs = open_rs.replace(
        ind_a,
        '        let _t_ind = if crate::probe_mode::PROFILE.load(std::sync::atomic::Ordering::Relaxed) != 0 { Some(std::time::Instant::now()) } else { None };\n        let mut cursors = if INDUCE {',
        1,
    )
    ind_b = '        stats.bands = self.bands.len();'
    open_rs = open_rs.replace(
        ind_b,
        '        if let Some(t) = _t_ind { crate::probe_mode::T_INDUCE_NS.fetch_add(t.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed); }\n        stats.bands = self.bands.len();',
        1,
    )
    wire_a = '        } else if QUEUE {\n            wire_fwd_edges::<CHUNK, STRIDE>('
    open_rs = open_rs.replace(
        wire_a,
        '        } else if QUEUE {\n            let _t_w = if crate::probe_mode::PROFILE.load(std::sync::atomic::Ordering::Relaxed) != 0 { Some(std::time::Instant::now()) } else { None };\n            wire_fwd_edges::<CHUNK, STRIDE>(',
        1,
    )
    wire_b = '                &mut self.extra,\n            );\n        } else {'
    open_rs = open_rs.replace(
        wire_b,
        '                &mut self.extra,\n            );\n            if let Some(t) = _t_w { crate::probe_mode::T_WIRE_NS.fetch_add(t.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed); }\n        } else {',
        1,
    )
    open_path.write_text(open_rs)
    print("Staged v2 causal ablation bench into", STAGE)

if __name__ == "__main__":
    stage()
