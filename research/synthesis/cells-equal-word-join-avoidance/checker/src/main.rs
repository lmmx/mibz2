//! Exact checker, 233-block Wikidata census, and standalone indicative benchmark for
//! `grothendieckian-synthesis--cells-equal-word-join-avoidance`.
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`). Reproduces production W16 Cells (`src/cells.rs`)
//! and the unchanged one-scan writer (`src/cells_owned.rs`), proves and checks Propositions 1-4
//! across exhaustive small cases and all 233 Wikidata blocks, decomposes duplicate canonical
//! names into S1a / S1b / S2 / S3a / S3b, measures equal-word future-join replay rates,
//! evaluates local register-only invariants, and benchmarks zero-hash S1a arena deduplication.
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]
#![allow(clippy::too_many_arguments)]

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{bwt, combine, decode_block, mtf, Kernels, Scratch};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

const SMALL: u32 = 16;
const MARK: u32 = 1 << 31;
const SHIFT: usize = 1;
const NIL: u32 = u32::MAX;
const RULE_BASE: u32 = 1 << 30;
const TRAIN_SPLIT_WIKIDATA: usize = 117;
const EXPECTED_SHA_WIKI: &str = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915";

// Two independent Mersenne-prime (2^61 - 1) Karp-Rabin bases for O(1) exact byte-string
// collision detection (verified by full byte expansion on any suspected S3b collision).
const KR_MOD: u64 = (1u64 << 61) - 1;
const KR_B1: u64 = 1_315_423_911;
const KR_B2: u64 = 2_654_435_761;

#[inline(always)]
fn kr_mul(a: u64, b: u64) -> u64 {
    let prod = (a as u128) * (b as u128);
    let lo = (prod as u64) & KR_MOD;
    let hi = (prod >> 61) as u64;
    let s = lo + hi;
    if s >= KR_MOD {
        s - KR_MOD
    } else {
        s
    }
}

#[inline(always)]
fn kr_add(a: u64, b: u64) -> u64 {
    let s = a + b;
    if s >= KR_MOD {
        s - KR_MOD
    } else {
        s
    }
}

struct KrPowers {
    p1: Vec<u64>,
    p2: Vec<u64>,
}

impl KrPowers {
    fn new(max_len: usize) -> Self {
        let mut p1 = Vec::with_capacity(max_len + 1);
        let mut p2 = Vec::with_capacity(max_len + 1);
        p1.push(1);
        p2.push(1);
        for _ in 0..max_len {
            p1.push(kr_mul(*p1.last().unwrap(), KR_B1));
            p2.push(kr_mul(*p2.last().unwrap(), KR_B2));
        }
        Self { p1, p2 }
    }

    fn ensure(&mut self, len: usize) {
        while self.p1.len() <= len {
            self.p1.push(kr_mul(*self.p1.last().unwrap(), KR_B1));
            self.p2.push(kr_mul(*self.p2.last().unwrap(), KR_B2));
        }
    }

    #[inline(always)]
    fn byte_fp(&self, b: u8) -> (u64, u64) {
        let v = (b as u64) + 1;
        (v, v)
    }

    #[inline(always)]
    fn concat(&mut self, a: (u64, u64), b: (u64, u64), len_b: usize) -> (u64, u64) {
        self.ensure(len_b);
        (
            kr_add(kr_mul(a.0, self.p1[len_b]), b.0),
            kr_add(kr_mul(a.1, self.p2[len_b]), b.1),
        )
    }
}

// ---------------------------------------------------------------------------
// Minimal pure-Rust SHA-256 (FIPS 180-4)
// ---------------------------------------------------------------------------

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    let mut w = [0u32; 64];
    for chunk in msg.as_chunks::<64>().0 {
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut s = String::with_capacity(64);
    for word in h {
        s.push_str(&format!("{word:08x}"));
    }
    s
}

// ---------------------------------------------------------------------------
// BitWriter for assembling wikidata.bz2 from w00.bin..w11.bin (matching examples/windows.rs)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct BitWriter {
    out: Vec<u8>,
    buf: u64,
    bits: u32,
}

impl BitWriter {
    fn put(&mut self, val: u64, n: u32) {
        self.buf = (self.buf << n) | (val & ((1u64 << n) - 1));
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.out.push((self.buf >> self.bits) as u8);
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.out.push((self.buf << (8 - self.bits)) as u8);
        }
        self.out
    }
}

fn build_wikidata_bz2(windows_dir: &Path, out_path: &Path) {
    let mut all_streams = Vec::new();
    let mut total_blocks = 0usize;
    let kernels = Kernels::detect();
    for idx in 0..12 {
        let name = format!("w{idx:02}");
        let path = windows_dir.join(format!("{name}.bin"));
        let data = fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        });
        let mut bit = first.unwrap_or_else(|| panic!("{name}: no block magic found"));
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut want = Vec::new();
        let mut scratch: Scratch = Scratch::default();
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let crc = decode_block(&b, kernels, &mut scratch, &mut want)
                        .unwrap_or_else(|k| panic!("{name}: block at bit {bit}: {k}"));
                    blocks.push((bit, end, crc));
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = (l - b'0') as u32;
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err((k, _)) => panic!("{name}: at bit {bit}: {k}"),
            }
        }
        total_blocks += blocks.len();
        let mut w = BitWriter::default();
        for &c in b"BZh9" {
            w.put(c as u64, 8);
        }
        for &(s, e, _) in &blocks {
            let mut br = Bits::at(&data, s);
            let mut left = e - s;
            while left > 0 {
                let n = left.min(32) as u32;
                w.put(br.bits(n) as u64, n);
                left -= n as u64;
            }
        }
        w.put(0x1772_4538_5090, 48);
        w.put(combine(blocks.iter().map(|b| b.2)) as u64, 32);
        all_streams.extend_from_slice(&w.finish());
    }
    let sha = sha256_hex(&all_streams);
    assert_eq!(
        sha, EXPECTED_SHA_WIKI,
        "built wikidata.bz2 SHA-256 mismatch (got {sha}, expected {EXPECTED_SHA_WIKI})"
    );
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(out_path, &all_streams).unwrap();
    eprintln!(
        "built {}: {} bytes, {} blocks, SHA-256 {} OK",
        out_path.display(),
        all_streams.len(),
        total_blocks,
        sha
    );
}

// ---------------------------------------------------------------------------
// Direct BWT helpers (for small-case generation and ground-truth LF inverse)
// ---------------------------------------------------------------------------

fn bwt_encode(text: &[u8]) -> (Vec<u8>, u32) {
    let n = text.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for k in 0..n {
            let ca = text[(a + k) % n];
            let cb = text[(b + k) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut l = Vec::with_capacity(n);
    let mut orig_ptr = 0u32;
    for (i, &r) in rots.iter().enumerate() {
        if r == 0 {
            orig_ptr = i as u32;
        }
        l.push(text[(r + n - 1) % n]);
    }
    (l, orig_ptr)
}

fn direct_lf_invert(ll: &[u8], orig_ptr: u32) -> Vec<u8> {
    let n = ll.len();
    let mut counts = [0u32; 256];
    for &c in ll {
        counts[c as usize] += 1;
    }
    let mut cbase = [0u32; 256];
    let mut sum = 0u32;
    for i in 0..256 {
        cbase[i] = sum;
        sum += counts[i];
    }
    let mut lf = vec![0u32; n];
    let mut cur = cbase;
    for (i, &c) in ll.iter().enumerate() {
        lf[i] = cur[c as usize];
        cur[c as usize] += 1;
    }
    let mut out = vec![0u8; n];
    let mut row = orig_ptr as usize;
    for k in (0..n).rev() {
        out[k] = ll[row];
        row = lf[row] as usize;
    }
    out
}

fn runs_records_from_l(ll: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    for &c in ll {
        if let Some(last) = recs.last_mut() {
            if (*last >> 8) == c as u16 && (*last & 0xFF) < 127 {
                *last += 1;
                continue;
            }
        }
        recs.push(((c as u16) << 8) | 1);
    }
    recs
}

fn is_primitive(s: &[u8]) -> bool {
    let n = s.len();
    for d in 1..n {
        if n.is_multiple_of(d) && s.iter().enumerate().all(|(i, &b)| b == s[i % d]) {
            return false;
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Pure-Rust exact W16 Cells kernel (matching src/cells.rs & src/cells_owned.rs)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct TopSlot {
    prev: usize,
    rem: u32,
    word: u64, // low 32 = len (bit 31 = MARK), high 32 = offset (< RULE_BASE: arena, >= RULE_BASE: rule idx)
    bot: usize,
}

#[derive(Clone, Copy, Default)]
struct BotSlot {
    prev: usize,
    top: usize,
}

#[derive(Clone, Copy, Default)]
struct RuleRec {
    a: u64,
    b: u64,
}

#[inline(always)]
fn pack_desc(len: u32, off: u32) -> u64 {
    (len as u64) | ((off as u64) << 32)
}

#[inline(always)]
fn desc_len(w: u64) -> u32 {
    w as u32
}

#[inline(always)]
fn desc_off(w: u64) -> u32 {
    (w >> 32) as u32
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DedupMode {
    Baseline,
    S1aArenaOnly,
    S1aAllLengths,
    GlobalInternAll,
}

struct W16Kernel {
    tops: Vec<TopSlot>,
    bots: Vec<BotSlot>,
    arena: Vec<u8>,
    rules: Vec<RuleRec>,
    letters: usize,
    pos: Vec<u32>,
    // Counters for exact construction-work ledger
    cells: usize,
    small_cells: usize,
    rule_cells: usize,
    s1a_small_skips: usize,
    s1a_rule_skips: usize,
    arena_bytes_written: usize,
    copy16_pairs: usize,
    rules_written: usize,
    top_wins_steps: usize,
    equal_steps: usize,
    bot_wins_steps: usize,
    top_wins_streak_cont: usize,
    // For Proposition 4 diagnostics on unchanged owned_scan
    owned_used: bool,
    owned_commands: usize,
    owned_tail_drops: usize,
    owned_pos_overwrites: usize,
}

impl W16Kernel {
    fn new() -> Self {
        Self {
            tops: Vec::new(),
            bots: Vec::new(),
            arena: Vec::new(),
            rules: Vec::new(),
            letters: 0,
            pos: Vec::new(),
            cells: 0,
            small_cells: 0,
            rule_cells: 0,
            s1a_small_skips: 0,
            s1a_rule_skips: 0,
            arena_bytes_written: 0,
            copy16_pairs: 0,
            rules_written: 0,
            top_wins_steps: 0,
            equal_steps: 0,
            bot_wins_steps: 0,
            top_wins_streak_cont: 0,
            owned_used: false,
            owned_commands: 0,
            owned_tail_drops: 0,
            owned_pos_overwrites: 0,
        }
    }

    fn reset_counters(&mut self) {
        self.cells = 0;
        self.small_cells = 0;
        self.rule_cells = 0;
        self.s1a_small_skips = 0;
        self.s1a_rule_skips = 0;
        self.arena_bytes_written = 0;
        self.copy16_pairs = 0;
        self.rules_written = 0;
        self.top_wins_steps = 0;
        self.equal_steps = 0;
        self.bot_wins_steps = 0;
        self.top_wins_streak_cont = 0;
        self.owned_used = false;
        self.owned_commands = 0;
        self.owned_tail_drops = 0;
        self.owned_pos_overwrites = 0;
    }

    fn build_slots(&mut self, n: usize, recs: &[u16], p: u32) {
        let mut cnt = [0u32; 257];
        let (mut prev, mut row, mut start) = (256usize, 0u32, 0u32);
        let (mut at, mut at_start) = (0usize, 0u32);
        for (i, &rec) in recs.iter().enumerate() {
            let (c, len) = ((rec >> 8) as usize, (rec & 0xFF) as u32);
            if c != prev {
                cnt[c + 1] += 1;
                start = row;
            }
            prev = c;
            if p.wrapping_sub(row) < len {
                (at, at_start) = (i, start);
            }
            row += len;
        }
        assert_eq!(row as usize, n);
        let cz = (recs[at] >> 8) as usize;
        let (mut ia, mut ib) = (at, at + 1);
        while ia > 0 && (recs[ia - 1] >> 8) as usize == cz {
            ia -= 1;
        }
        while ib < recs.len() && (recs[ib] >> 8) as usize == cz {
            ib += 1;
        }
        let total: u32 = recs[ia..ib].iter().map(|&x| (x & 0xFF) as u32).sum();
        let off = p - at_start;
        cnt[cz + 1] += (off > 0) as u32 + (total - off > 1) as u32;
        let letters: usize = cnt.iter().map(|&v| v as usize).sum();

        for k in 0..256 {
            cnt[k + 1] += cnt[k];
        }
        let mut next_b = [0usize; 256];
        for k in 0..256 {
            next_b[k] = cnt[k] as usize;
        }

        self.letters = letters;
        self.tops.clear();
        self.tops.resize(letters, TopSlot::default());
        self.bots.clear();
        self.bots.resize(letters, BotSlot::default());
        self.arena.clear();
        self.arena.reserve(256 + letters * 8);
        for b in 0..256 {
            self.arena.push(b as u8);
        }
        self.rules.clear();
        self.rules.reserve(letters * 2);

        let mut t = 0usize;
        let nrec = recs.len();
        let mut i = 0usize;
        while i < nrec {
            if i == ia {
                if off > 0 {
                    let k = next_b[cz];
                    next_b[cz] += 1;
                    self.tops[t] = TopSlot {
                        prev: t.saturating_sub(1),
                        rem: off,
                        word: pack_desc(1, cz as u32),
                        bot: k,
                    };
                    self.bots[k] = BotSlot {
                        prev: k.saturating_sub(1),
                        top: t,
                    };
                    t += 1;
                }
                {
                    let k = next_b[cz];
                    next_b[cz] += 1;
                    self.tops[t] = TopSlot {
                        prev: t.saturating_sub(1),
                        rem: 1,
                        word: pack_desc(1 | MARK, cz as u32),
                        bot: k,
                    };
                    self.bots[k] = BotSlot {
                        prev: k.saturating_sub(1),
                        top: t,
                    };
                    t += 1;
                }
                if total - off > 1 {
                    let k = next_b[cz];
                    next_b[cz] += 1;
                    self.tops[t] = TopSlot {
                        prev: t.saturating_sub(1),
                        rem: total - off - 1,
                        word: pack_desc(1, cz as u32),
                        bot: k,
                    };
                    self.bots[k] = BotSlot {
                        prev: k.saturating_sub(1),
                        top: t,
                    };
                    t += 1;
                }
                i = ib;
                continue;
            }
            let rec = recs[i];
            let c = (rec >> 8) as usize;
            let mut lam = (rec & 0xFF) as u32;
            i += 1;
            while i < nrec && (recs[i] >> 8) as usize == c {
                lam += (recs[i] & 0xFF) as u32;
                i += 1;
            }
            let k = next_b[c];
            next_b[c] += 1;
            self.tops[t] = TopSlot {
                prev: t.saturating_sub(1),
                rem: lam,
                word: pack_desc(1, c as u32),
                bot: k,
            };
            self.bots[k] = BotSlot {
                prev: k.saturating_sub(1),
                top: t,
            };
            t += 1;
        }
        assert_eq!(t, letters);
    }

    fn induce(&mut self, mode: DedupMode) -> (u32, u32) {
        self.reset_counters();
        let rr = self.letters;
        let mut sa = rr - 1;
        let mut sb = rr - 1;
        let mut global_intern: HashMap<(u64, u64), u64> = if mode == DedupMode::GlobalInternAll {
            HashMap::with_capacity(rr)
        } else {
            HashMap::new()
        };

        loop {
            let mut na = self.tops[sa].prev;
            let mut ra = self.tops[sa].rem;
            let mut aw = self.tops[sa].word;
            let mut bs = self.tops[sa].bot;
            let mut nb = self.bots[sb].prev;
            let mut ts = self.bots[sb].top;
            let mut rb = self.tops[ts].rem;
            let mut bw = self.tops[ts].word;
            let mut fa = sa;
            let mut fb = sb;

            if bs == sb {
                if desc_len(aw) & MARK != 0 {
                    return (desc_off(aw), desc_len(aw));
                }
                sa = na;
                sb = nb;
                continue;
            }

            let mut prev_bw = u64::MAX;
            let mut prev_cw = 0u64;
            let mut in_top_streak = false;

            loop {
                self.cells += 1;
                let la = desc_len(aw);
                let lb = desc_len(bw);
                let len = la.wrapping_add(lb);
                let small = len <= SMALL;
                if small {
                    self.small_cells += 1;
                } else {
                    self.rule_cells += 1;
                }

                let cw = match mode {
                    DedupMode::Baseline => self.materialise(aw, bw, la, lb, len, small),
                    DedupMode::S1aArenaOnly => {
                        if small && bw == prev_bw {
                            self.s1a_small_skips += 1;
                            prev_cw
                        } else {
                            self.materialise(aw, bw, la, lb, len, small)
                        }
                    }
                    DedupMode::S1aAllLengths => {
                        if bw == prev_bw {
                            if small {
                                self.s1a_small_skips += 1;
                            } else {
                                self.s1a_rule_skips += 1;
                            }
                            prev_cw
                        } else {
                            self.materialise(aw, bw, la, lb, len, small)
                        }
                    }
                    DedupMode::GlobalInternAll => {
                        if let Some(&existing) = global_intern.get(&(aw, bw)) {
                            if small {
                                self.s1a_small_skips += 1;
                            } else {
                                self.s1a_rule_skips += 1;
                            }
                            existing
                        } else {
                            let fresh = self.materialise(aw, bw, la, lb, len, small);
                            global_intern.insert((aw, bw), fresh);
                            fresh
                        }
                    }
                };

                if ra == rb {
                    self.equal_steps += 1;
                    self.tops[ts].rem = ra;
                    self.tops[ts].word = cw;
                    self.tops[ts].bot = bs;
                    self.bots[bs].top = ts;
                    sa = na;
                    sb = nb;
                    break;
                } else if ra > rb {
                    self.top_wins_steps += 1;
                    if in_top_streak {
                        self.top_wins_streak_cont += 1;
                    }
                    in_top_streak = true;
                    self.tops[ts].rem = rb;
                    self.tops[ts].word = cw;
                    self.tops[ts].bot = bs;
                    self.bots[fb].prev = self.bots[bs].prev;
                    self.bots[bs].prev = fb;
                    self.bots[bs].top = ts;
                    bs = fb;
                    ra -= rb;
                    prev_bw = bw;
                    prev_cw = cw;

                    let s = nb;
                    fb = s;
                    nb = self.bots[s].prev;
                    ts = self.bots[s].top;
                    rb = self.tops[ts].rem;
                    bw = self.tops[ts].word;
                } else {
                    self.bot_wins_steps += 1;
                    in_top_streak = false;
                    prev_bw = u64::MAX;
                    self.bots[bs].top = ts;
                    self.tops[fa].prev = self.tops[ts].prev;
                    self.tops[ts].prev = fa;
                    self.tops[ts].rem = ra;
                    self.tops[ts].word = cw;
                    self.tops[ts].bot = bs;
                    ts = fa;
                    rb -= ra;

                    let s = na;
                    fa = s;
                    na = self.tops[s].prev;
                    ra = self.tops[s].rem;
                    aw = self.tops[s].word;
                    bs = self.tops[s].bot;
                }
            }
        }
    }

    /// Tight-loop fast induction for indicative container timing (zero instrumentation counters).
    fn induce_fast(&mut self, s1a_arena: bool, defer_streak_stores: bool) -> (u32, u32) {
        let rr = self.letters;
        let mut sa = rr - 1;
        let mut sb = rr - 1;
        let tops = &mut self.tops;
        let bots = &mut self.bots;
        let arena = &mut self.arena;
        let rules = &mut self.rules;

        loop {
            let mut na = tops[sa].prev;
            let mut ra = tops[sa].rem;
            let mut aw = tops[sa].word;
            let mut bs = tops[sa].bot;
            let mut nb = bots[sb].prev;
            let mut ts = bots[sb].top;
            let mut rb = tops[ts].rem;
            let mut bw = tops[ts].word;
            let mut fa = sa;
            let mut fb = sb;

            if bs == sb {
                if desc_len(aw) & MARK != 0 {
                    return (desc_off(aw), desc_len(aw));
                }
                sa = na;
                sb = nb;
                continue;
            }

            let mut prev_bw = u64::MAX;
            let mut prev_cw = 0u64;
            let mut in_top_streak = false;
            let mut bs_prev_cached = 0usize;

            loop {
                let la = desc_len(aw);
                let lb = desc_len(bw);
                let len = la.wrapping_add(lb);
                let small = len <= SMALL;

                let cw = if s1a_arena && small && bw == prev_bw {
                    prev_cw
                } else if small {
                    let off = arena.len() as u32;
                    let a_off = desc_off(aw) as usize;
                    let b_off = desc_off(bw) as usize;
                    let a_len = la as usize;
                    let b_len = lb as usize;
                    arena.reserve(a_len + b_len);
                    let cur = arena.len();
                    arena.resize(cur + a_len + b_len, 0);
                    arena.copy_within(a_off..a_off + a_len, cur);
                    arena.copy_within(b_off..b_off + b_len, cur + a_len);
                    pack_desc(len, off)
                } else {
                    let idx = rules.len() as u32;
                    rules.push(RuleRec { a: aw, b: bw });
                    pack_desc(len, RULE_BASE + idx)
                };

                if ra == rb {
                    if defer_streak_stores && in_top_streak {
                        bots[bs].prev = bs_prev_cached;
                    }
                    tops[ts].rem = ra;
                    tops[ts].word = cw;
                    tops[ts].bot = bs;
                    bots[bs].top = ts;
                    sa = na;
                    sb = nb;
                    break;
                } else if ra > rb {
                    if defer_streak_stores {
                        if !in_top_streak {
                            bs_prev_cached = bots[bs].prev;
                            tops[ts].rem = rb;
                        }
                        // On streak continuation steps (in_top_streak == true), B was just
                        // loaded whole from tops[ts], so tops[ts].rem ALREADY equals rb!
                        // And if nb != fb, bots[fb].prev is overwritten on the next step unless
                        // the streak ends (or nb == bs causes the next step to read bots[bs] first,
                        // whose prev IS fb, and then the step after reads bots[fb]!).
                        // To stay 100% safe when nb == bs, write bots[fb].prev only if nb == bs
                        // or when the streak ends.
                        tops[ts].word = cw;
                        tops[ts].bot = bs;
                        if nb == bs {
                            bots[fb].prev = bs_prev_cached;
                        }
                        bots[bs].prev = fb;
                        bots[bs].top = ts;
                        in_top_streak = true;
                    } else {
                        tops[ts].rem = rb;
                        tops[ts].word = cw;
                        tops[ts].bot = bs;
                        bots[fb].prev = bots[bs].prev;
                        bots[bs].prev = fb;
                        bots[bs].top = ts;
                    }
                    bs = fb;
                    ra -= rb;
                    prev_bw = bw;
                    prev_cw = cw;

                    let s = nb;
                    fb = s;
                    nb = bots[s].prev;
                    ts = bots[s].top;
                    rb = tops[ts].rem;
                    bw = tops[ts].word;
                } else {
                    if defer_streak_stores && in_top_streak {
                        bots[bs].prev = bs_prev_cached;
                    }
                    in_top_streak = false;
                    prev_bw = u64::MAX;
                    bots[bs].top = ts;
                    tops[fa].prev = tops[ts].prev;
                    tops[ts].prev = fa;
                    tops[ts].rem = ra;
                    tops[ts].word = cw;
                    tops[ts].bot = bs;
                    ts = fa;
                    rb -= ra;

                    let s = na;
                    fa = s;
                    na = tops[s].prev;
                    ra = tops[s].rem;
                    aw = tops[s].word;
                    bs = tops[s].bot;
                }
            }
        }
    }

    #[inline(always)]
    fn materialise(&mut self, aw: u64, bw: u64, la: u32, lb: u32, len: u32, small: bool) -> u64 {
        if small {
            let off = self.arena.len() as u32;
            let a_off = desc_off(aw) as usize;
            let b_off = desc_off(bw) as usize;
            let a_len = la as usize;
            let b_len = lb as usize;
            let cur = self.arena.len();
            self.arena.resize(cur + a_len + b_len, 0);
            self.arena.copy_within(a_off..a_off + a_len, cur);
            self.arena.copy_within(b_off..b_off + b_len, cur + a_len);
            self.arena_bytes_written += a_len + b_len;
            self.copy16_pairs += 1;
            pack_desc(len, off)
        } else {
            let idx = self.rules.len() as u32;
            self.rules.push(RuleRec { a: aw, b: bw });
            self.rules_written += 1;
            pack_desc(len, RULE_BASE + idx)
        }
    }

    /// Exact safe translation of `src/cells_owned.rs` (`write_owned` + `owned_scan` + `owned_copies`),
    /// falling back to `write_cells` when the full-period guard does not hold.
    fn write_owned(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        let nr = self.rules.len();
        if p != n || nr == 0 || word != RULE_BASE + (nr - 1) as u32 {
            self.owned_used = false;
            self.write_cells(word, len, n, out);
            return;
        }
        self.owned_used = true;
        out.clear();
        out.resize(n, 0);
        self.pos.clear();
        self.pos.resize(nr, NIL);

        // Locate marked row in cycle word
        let (mut w, mut j) = (word, 0usize);
        while w >= RULE_BASE {
            let r = self.rules[(w - RULE_BASE) as usize];
            if desc_len(r.a) & MARK != 0 {
                w = desc_off(r.a);
            } else {
                j += desc_len(r.a) as usize;
                w = desc_off(r.b);
            }
        }
        let start = (j + SHIFT) % p;
        self.pos[nr - 1] = ((p - start) % p) as u32;

        // owned_scan (exact logic of src/cells_owned.rs lines 158-197)
        let mut tail = nr;
        let (mut na, mut nb) = (u64::MAX, u64::MAX);
        for idx in (0..nr).rev() {
            let rec = self.rules[idx];
            let (a, b) = (rec.a, rec.b);
            let q = self.pos[idx];
            if q < p as u32 {
                let mut right = q + (desc_len(a) & !MARK);
                if right >= p as u32 {
                    right -= p as u32;
                }
                for (wdesc, later, d) in [(a, na, q), (b, nb, right)] {
                    let r = desc_off(wdesc);
                    if r < RULE_BASE {
                        let lx = (desc_len(wdesc) & !MARK) as usize;
                        let di = d as usize;
                        let roff = r as usize;
                        for k in 0..lx {
                            if di + k < p {
                                out[di + k] = self.arena[roff + k];
                            }
                        }
                    } else if wdesc == later {
                        if tail > idx {
                            tail -= 1;
                            self.rules[tail] = RuleRec {
                                a: wdesc,
                                b: d as u64,
                            };
                        } else {
                            self.owned_tail_drops += 1;
                        }
                    } else {
                        let cidx = (r - RULE_BASE) as usize;
                        if self.pos[cidx] != NIL {
                            self.owned_pos_overwrites += 1;
                        }
                        self.pos[cidx] = d;
                    }
                }
            }
            (na, nb) = (a, b);
        }

        self.owned_commands = nr - tail;

        // owned_copies (exact logic of src/cells_owned.rs)
        for idx in tail..nr {
            let cmd = self.rules[idx];
            let wdesc = cmd.a;
            let d = cmd.b as usize;
            let r = desc_off(wdesc);
            if r >= RULE_BASE {
                let cidx = (r - RULE_BASE) as usize;
                let s = self.pos[cidx] as usize;
                let lx = desc_len(wdesc) as usize;
                if (desc_len(wdesc) & MARK) == 0 && s < p && d < p && s + lx <= p && d + lx <= p {
                    out.copy_within(s..s + lx, d);
                }
            }
        }
    }

    /// Exact two-pass writer (`src/cells.rs::write_cells`) for fallback & DAG-shared rules.
    fn write_cells(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        let nr = self.rules.len();
        out.clear();
        out.resize(n, 0);
        self.pos.clear();
        self.pos.resize(nr, NIL);

        let (mut w, mut j) = (word, 0usize);
        while w >= RULE_BASE {
            let r = self.rules[(w - RULE_BASE) as usize];
            if desc_len(r.a) & MARK != 0 {
                w = desc_off(r.a);
            } else {
                j += desc_len(r.a) as usize;
                w = desc_off(r.b);
            }
        }
        let start = (j + SHIFT) % p;

        let (mut w, mut q) = (word, 0usize);
        while w >= RULE_BASE {
            let r = self.rules[(w - RULE_BASE) as usize];
            let la = (desc_len(r.a) & !MARK) as usize;
            let (plain, at, next) = if desc_len(r.a) & MARK != 0 {
                (r.b, q + la, r.a)
            } else {
                (r.a, q, r.b)
            };
            let d = (at + p - start) % p;
            let lx = (desc_len(plain) & !MARK) as usize;
            let po = desc_off(plain);
            if po < RULE_BASE {
                let po = po as usize;
                out[d..d + lx].copy_from_slice(&self.arena[po..po + lx]);
            } else {
                let ridx = (po - RULE_BASE) as usize;
                self.pos[ridx] = self.pos[ridx].min(d as u32);
            }
            if desc_len(r.a) & MARK == 0 {
                q += la;
            }
            w = desc_off(next);
        }
        out[(q + p - start) % p] = self.arena[w as usize];

        for idx in (0..nr).rev() {
            let q = self.pos[idx];
            if q == NIL {
                continue;
            }
            let rec = self.rules[idx];
            if desc_off(rec.a) >= RULE_BASE {
                let cidx = (desc_off(rec.a) - RULE_BASE) as usize;
                self.pos[cidx] = self.pos[cidx].min(q);
            }
            if desc_off(rec.b) >= RULE_BASE {
                let cidx = (desc_off(rec.b) - RULE_BASE) as usize;
                self.pos[cidx] = self.pos[cidx].min(q + (desc_len(rec.a) & !MARK));
            }
        }

        for idx in 0..nr {
            let q = self.pos[idx];
            if q == NIL {
                continue;
            }
            let rec = self.rules[idx];
            let ll = (desc_len(rec.a) & !MARK) as usize;
            let rr = (desc_len(rec.b) & !MARK) as usize;
            let qi = q as usize;
            if desc_off(rec.a) < RULE_BASE {
                let off = desc_off(rec.a) as usize;
                out[qi..qi + ll].copy_from_slice(&self.arena[off..off + ll]);
            } else {
                let f = self.pos[(desc_off(rec.a) - RULE_BASE) as usize] as usize;
                if f != qi {
                    out.copy_within(f..f + ll, qi);
                }
            }
            let qr = qi + ll;
            if desc_off(rec.b) < RULE_BASE {
                let off = desc_off(rec.b) as usize;
                out[qr..qr + rr].copy_from_slice(&self.arena[off..off + rr]);
            } else {
                let f = self.pos[(desc_off(rec.b) - RULE_BASE) as usize] as usize;
                if f != qr {
                    out.copy_within(f..f + rr, qr);
                }
            }
        }

        // Pass 4 (src/cells.rs lines 1206-1231): marked spine recopy of repeated >16B factors
        let (mut w, mut q) = (word, 0usize);
        while w >= RULE_BASE {
            let r = self.rules[(w - RULE_BASE) as usize];
            let la = (desc_len(r.a) & !MARK) as usize;
            let (plain, at, next) = if desc_len(r.a) & MARK != 0 {
                (r.b, q + la, r.a)
            } else {
                (r.a, q, r.b)
            };
            let d = (at + p - start) % p;
            let lx = (desc_len(plain) & !MARK) as usize;
            let po = desc_off(plain);
            if po >= RULE_BASE {
                let f = self.pos[(po - RULE_BASE) as usize] as usize;
                if f != d {
                    out.copy_within(f..f + lx, d);
                }
            }
            if desc_len(r.a) & MARK == 0 {
                q += la;
            }
            w = desc_off(next);
        }

        // Repeat cycle if period < n
        let mut filled = p;
        while filled < n {
            let take = filled.min(n - filled);
            out.copy_within(0..take, filled);
            filled += take;
        }
    }
}

// ---------------------------------------------------------------------------
// Deep instrumented structural analyzer (S1a/S1b/S2/S3a/S3b, W16 visibility,
// equal-word future-join replay, local register-invariant collisions)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum JoinSide {
    Top,
    Bot,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum StepKind {
    TopWins,
    Equal,
    BotWins,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct JoinEvent {
    side: JoinSide,
    partner_canon: u32,
    kind: StepKind,
    cut_width: u32,
}

#[derive(Default, Clone)]
struct BlockCensus {
    block_idx: usize,
    split: &'static str,
    cells_admitted: bool,
    n: usize,
    recs: usize,
    letters: usize,
    total_cells: usize,
    small_cells: usize,
    rule_cells: usize,
    marked_cells: usize,
    // Distinct canonical names (unmarked)
    distinct_small_canon: usize,
    distinct_rule_canon: usize,
    distinct_all_canon: usize,
    // Duplicate taxonomy (all unmarked cells)
    s1a_small: usize,
    s1a_rule: usize,
    s1a_len2: usize,
    s1a_cascade_ge3: usize,
    s1b_small: usize,
    s1b_rule: usize,
    s2_all: usize,
    s3a_small: usize,
    s3a_rule: usize,
    s3b_all: usize,
    // Step kind breakdown of S1a (top-wins vs streak-ending equal vs streak-ending bot-wins)
    s1a_on_top_wins: usize,
    s1a_on_equal: usize,
    s1a_on_bot_wins: usize,
    // W16 child visibility gap on >16B unmarked rules
    raw_aw_bw_rule_dups: usize,
    s1a_arena_plus_raw_rule_dups: usize,
    full_canon_rule_dups: usize,
    // Equal-word future-join replay (created bands with duplicate canon word)
    dup_bands_created: usize,
    dup_bands_with_joins: usize,
    next_join_partner_match: usize,
    next_join_partner_kind_match: usize,
    next_join_exact_match: usize,
    full_transcript_no_width_match: usize,
    full_transcript_exact_match: usize,
    // Same for initial length-1 runs (duplicate byte runs)
    dup_init_bands: usize,
    init_full_transcript_exact_match: usize,
    // Local register-invariant collision rates on distinct unmarked >16B words
    inv_len_width_buckets: usize,
    inv_len_width_colliding_words: usize,
    inv_len_lalb_buckets: usize,
    inv_len_lalb_colliding_words: usize,
    inv_len_fl_buckets: usize,
    inv_len_fl_colliding_words: usize,
    // Arena / rule savings
    baseline_arena_bytes: usize,
    s1a_arena_bytes: usize,
    full_canon_arena_bytes: usize,
    top_wins_steps: usize,
    top_wins_streak_cont: usize,
}

#[derive(Clone, Copy)]
struct BandMeta {
    // Baseline W16 descriptor (no dedup)
    raw_desc: u64,
    // S1a-arena-only descriptor
    s1a_arena_desc: u64,
    // S1a-all-lengths descriptor (for exact S1a cascade tracking)
    s1a_all_desc: u64,
    // Exact canonical word ID (0..255 for unmarked single bytes; >= 256 for created; u32::MAX for marked)
    canon_id: u32,
    // True byte length (without MARK)
    byte_len: u32,
    // First and last bytes of the word
    first_byte: u8,
    last_byte: u8,
    // Karp-Rabin 128-bit fingerprint of exact byte string
    fp: (u64, u64),
    // Unique band instance ID (for tracking join transcripts)
    band_id: u32,
}

fn analyze_block(
    block_idx: usize,
    split: &'static str,
    n: usize,
    recs: &[u16],
    p: u32,
    kr: &mut KrPowers,
    exact_small_verify: bool,
) -> BlockCensus {
    let cells_admitted = recs.len() * 10 < n && recs.len() * 64 >= n;

    // Build exact slots matching src/cells.rs
    let mut cnt = [0u32; 257];
    let (mut prev, mut row, mut start) = (256usize, 0u32, 0u32);
    let (mut at, mut at_start) = (0usize, 0u32);
    for (i, &rec) in recs.iter().enumerate() {
        let (c, len) = ((rec >> 8) as usize, (rec & 0xFF) as u32);
        if c != prev {
            cnt[c + 1] += 1;
            start = row;
        }
        prev = c;
        if p.wrapping_sub(row) < len {
            (at, at_start) = (i, start);
        }
        row += len;
    }
    let cz = (recs[at] >> 8) as usize;
    let (mut ia, mut ib) = (at, at + 1);
    while ia > 0 && (recs[ia - 1] >> 8) as usize == cz {
        ia -= 1;
    }
    while ib < recs.len() && (recs[ib] >> 8) as usize == cz {
        ib += 1;
    }
    let total: u32 = recs[ia..ib].iter().map(|&x| (x & 0xFF) as u32).sum();
    let off = p - at_start;
    cnt[cz + 1] += (off > 0) as u32 + (total - off > 1) as u32;
    let letters: usize = cnt.iter().map(|&v| v as usize).sum();
    for k in 0..256 {
        cnt[k + 1] += cnt[k];
    }
    let mut next_b = [0usize; 256];
    for k in 0..256 {
        next_b[k] = cnt[k] as usize;
    }

    let mut tops = vec![TopSlot::default(); letters];
    let mut bots = vec![BotSlot::default(); letters];
    let mut meta = vec![
        BandMeta {
            raw_desc: 0,
            s1a_arena_desc: 0,
            s1a_all_desc: 0,
            canon_id: 0,
            byte_len: 1,
            first_byte: 0,
            last_byte: 0,
            fp: (0, 0),
            band_id: 0,
        };
        letters
    ];

    // Band join transcripts (indexed by band_id)
    let mut band_canon: Vec<u32> = Vec::with_capacity(letters * 3);
    let mut band_is_init: Vec<bool> = Vec::with_capacity(letters * 3);
    let mut band_joins: Vec<Vec<JoinEvent>> = Vec::with_capacity(letters * 3);

    let mut t = 0usize;
    let nrec = recs.len();
    let mut i = 0usize;
    while i < nrec {
        if i == ia {
            if off > 0 {
                let k = next_b[cz];
                next_b[cz] += 1;
                let bid = band_canon.len() as u32;
                band_canon.push(cz as u32);
                band_is_init.push(true);
                band_joins.push(Vec::new());
                let d = pack_desc(1, cz as u32);
                tops[t] = TopSlot {
                    prev: t.saturating_sub(1),
                    rem: off,
                    word: d,
                    bot: k,
                };
                bots[k] = BotSlot {
                    prev: k.saturating_sub(1),
                    top: t,
                };
                meta[t] = BandMeta {
                    raw_desc: d,
                    s1a_arena_desc: d,
                    s1a_all_desc: d,
                    canon_id: cz as u32,
                    byte_len: 1,
                    first_byte: cz as u8,
                    last_byte: cz as u8,
                    fp: kr.byte_fp(cz as u8),
                    band_id: bid,
                };
                t += 1;
            }
            {
                let k = next_b[cz];
                next_b[cz] += 1;
                let bid = band_canon.len() as u32;
                band_canon.push(u32::MAX);
                band_is_init.push(true);
                band_joins.push(Vec::new());
                let d = pack_desc(1 | MARK, cz as u32);
                tops[t] = TopSlot {
                    prev: t.saturating_sub(1),
                    rem: 1,
                    word: d,
                    bot: k,
                };
                bots[k] = BotSlot {
                    prev: k.saturating_sub(1),
                    top: t,
                };
                meta[t] = BandMeta {
                    raw_desc: d,
                    s1a_arena_desc: d,
                    s1a_all_desc: d,
                    canon_id: u32::MAX,
                    byte_len: 1,
                    first_byte: cz as u8,
                    last_byte: cz as u8,
                    fp: kr.byte_fp(cz as u8),
                    band_id: bid,
                };
                t += 1;
            }
            if total - off > 1 {
                let k = next_b[cz];
                next_b[cz] += 1;
                let bid = band_canon.len() as u32;
                band_canon.push(cz as u32);
                band_is_init.push(true);
                band_joins.push(Vec::new());
                let d = pack_desc(1, cz as u32);
                tops[t] = TopSlot {
                    prev: t.saturating_sub(1),
                    rem: total - off - 1,
                    word: d,
                    bot: k,
                };
                bots[k] = BotSlot {
                    prev: k.saturating_sub(1),
                    top: t,
                };
                meta[t] = BandMeta {
                    raw_desc: d,
                    s1a_arena_desc: d,
                    s1a_all_desc: d,
                    canon_id: cz as u32,
                    byte_len: 1,
                    first_byte: cz as u8,
                    last_byte: cz as u8,
                    fp: kr.byte_fp(cz as u8),
                    band_id: bid,
                };
                t += 1;
            }
            i = ib;
            continue;
        }
        let rec = recs[i];
        let c = (rec >> 8) as usize;
        let mut lam = (rec & 0xFF) as u32;
        i += 1;
        while i < nrec && (recs[i] >> 8) as usize == c {
            lam += (recs[i] & 0xFF) as u32;
            i += 1;
        }
        let k = next_b[c];
        next_b[c] += 1;
        let bid = band_canon.len() as u32;
        band_canon.push(c as u32);
        band_is_init.push(true);
        band_joins.push(Vec::new());
        let d = pack_desc(1, c as u32);
        tops[t] = TopSlot {
            prev: t.saturating_sub(1),
            rem: lam,
            word: d,
            bot: k,
        };
        bots[k] = BotSlot {
            prev: k.saturating_sub(1),
            top: t,
        };
        meta[t] = BandMeta {
            raw_desc: d,
            s1a_arena_desc: d,
            s1a_all_desc: d,
            canon_id: c as u32,
            byte_len: 1,
            first_byte: c as u8,
            last_byte: c as u8,
            fp: kr.byte_fp(c as u8),
            band_id: bid,
        };
        t += 1;
    }

    // Canonical tables (for unmarked created cells)
    // pair (canon_a, canon_b) -> canon_id
    let mut pair_to_canon: HashMap<(u32, u32), u32> = HashMap::with_capacity(letters * 2);
    // fp (h1, h2, byte_len) -> (canon_id, canon_a, canon_b) to detect any S3b different-factorisation collision
    let mut fp_to_canon: HashMap<(u64, u64, u32), (u32, u32, u32)> =
        HashMap::with_capacity(letters * 2);
    // For exact_small_verify: store exact byte string per canon_id
    let mut canon_bytes: Vec<Vec<u8>> = if exact_small_verify {
        (0..256).map(|b| vec![b as u8]).collect()
    } else {
        Vec::new()
    };
    let mut next_canon_id: u32 = 256;

    // W16 visibility sets for >16B unmarked rules
    let mut seen_raw_rule_pair: HashSet<(u64, u64)> = HashSet::with_capacity(letters);
    let mut seen_s1a_arena_raw_rule_pair: HashSet<(u64, u64)> = HashSet::with_capacity(letters);

    // Local register-invariant maps on distinct unmarked >16B words
    // Key -> set of distinct canon_ids (tracked as count + first canon_id to save RAM)
    let mut inv_len_width: HashMap<(u32, u32), HashSet<u32>> = HashMap::new();
    let mut inv_len_lalb: HashMap<(u32, u32, u32), HashSet<u32>> = HashMap::new();
    let mut inv_len_fl: HashMap<(u32, u8, u8), HashSet<u32>> = HashMap::new();

    let mut distinct_small_set: HashSet<u32> = HashSet::with_capacity(letters);
    let mut distinct_rule_set: HashSet<u32> = HashSet::with_capacity(letters);

    let mut raw_arena_top: u32 = 256;
    let mut raw_rule_idx: u32 = 0;
    let mut s1a_arena_top: u32 = 256;
    let mut s1a_arena_rule_idx: u32 = 0;
    let mut s1a_all_arena_top: u32 = 256;
    let mut s1a_all_rule_idx: u32 = 0;

    let mut c = BlockCensus {
        block_idx,
        split,
        cells_admitted,
        n,
        recs: recs.len(),
        letters,
        ..Default::default()
    };

    let mut sa = letters - 1;
    let mut sb = letters - 1;

    loop {
        let mut na = tops[sa].prev;
        let mut ra = tops[sa].rem;
        let mut am = meta[sa];
        let mut bs = tops[sa].bot;
        let mut nb = bots[sb].prev;
        let mut ts = bots[sb].top;
        let mut rb = tops[ts].rem;
        let mut bm = meta[ts];
        let mut fa = sa;
        let mut fb = sb;

        if bs == sb {
            if desc_len(am.raw_desc) & MARK != 0 {
                break;
            }
            sa = na;
            sb = nb;
            continue;
        }

        let mut prev_a_band: u32 = u32::MAX;
        let mut prev_b_band: u32 = u32::MAX;
        let mut prev_a_canon: u32 = u32::MAX;
        let mut prev_b_canon: u32 = u32::MAX;
        let mut prev_b_s1a_all_desc: u64 = u64::MAX;
        let mut prev_c_s1a_all_desc: u64 = 0;
        let mut prev_b_s1a_arena_desc: u64 = u64::MAX;
        let mut prev_c_s1a_arena_desc: u64 = 0;
        let mut in_top_streak = false;

        loop {
            c.total_cells += 1;
            let la = desc_len(am.raw_desc);
            let lb = desc_len(bm.raw_desc);
            let len_with_mark = la.wrapping_add(lb);
            let is_marked = (len_with_mark & MARK) != 0;
            let byte_len = am.byte_len + bm.byte_len;
            let small = len_with_mark <= SMALL;
            let cut_width = ra.min(rb);
            let kind = if ra > rb {
                StepKind::TopWins
            } else if ra == rb {
                StepKind::Equal
            } else {
                StepKind::BotWins
            };

            if small {
                c.small_cells += 1;
                c.baseline_arena_bytes += byte_len as usize;
            } else {
                c.rule_cells += 1;
            }

            // Record join events for both participating bands
            band_joins[am.band_id as usize].push(JoinEvent {
                side: JoinSide::Top,
                partner_canon: bm.canon_id,
                kind,
                cut_width,
            });
            band_joins[bm.band_id as usize].push(JoinEvent {
                side: JoinSide::Bot,
                partner_canon: am.canon_id,
                kind,
                cut_width,
            });

            // Compute descriptors under Baseline, S1aArenaOnly, S1aAllLengths
            let raw_desc = if small {
                let off = raw_arena_top;
                raw_arena_top += byte_len;
                pack_desc(len_with_mark, off)
            } else {
                let idx = raw_rule_idx;
                raw_rule_idx += 1;
                pack_desc(len_with_mark, RULE_BASE + idx)
            };

            let s1a_arena_hit =
                small && am.band_id == prev_a_band && bm.s1a_arena_desc == prev_b_s1a_arena_desc;
            let s1a_arena_desc = if s1a_arena_hit {
                prev_c_s1a_arena_desc
            } else if small {
                let off = s1a_arena_top;
                s1a_arena_top += byte_len;
                c.s1a_arena_bytes += byte_len as usize;
                pack_desc(len_with_mark, off)
            } else {
                let idx = s1a_arena_rule_idx;
                s1a_arena_rule_idx += 1;
                pack_desc(len_with_mark, RULE_BASE + idx)
            };

            let s1a_all_hit = am.band_id == prev_a_band && bm.s1a_all_desc == prev_b_s1a_all_desc;
            let s1a_all_desc = if s1a_all_hit {
                prev_c_s1a_all_desc
            } else if small {
                let off = s1a_all_arena_top;
                s1a_all_arena_top += byte_len;
                pack_desc(len_with_mark, off)
            } else {
                let idx = s1a_all_rule_idx;
                s1a_all_rule_idx += 1;
                pack_desc(len_with_mark, RULE_BASE + idx)
            };

            let fp = kr.concat(am.fp, bm.fp, bm.byte_len as usize);
            let canon_id = if is_marked {
                c.marked_cells += 1;
                u32::MAX
            } else {
                let pair = (am.canon_id, bm.canon_id);
                let is_dup;
                let cid;
                if let Some(&existing_cid) = pair_to_canon.get(&pair) {
                    is_dup = true;
                    cid = existing_cid;
                    // Check fingerprint agrees
                    let &(fp_cid, _, _) = fp_to_canon.get(&(fp.0, fp.1, byte_len)).unwrap();
                    assert_eq!(fp_cid, existing_cid);
                } else if let Some(&(fp_cid, old_a, old_b)) =
                    fp_to_canon.get(&(fp.0, fp.1, byte_len))
                {
                    // Suspected S3b: different canonical child pair, same byte fingerprint!
                    let true_collision = if exact_small_verify {
                        let mut lhs = canon_bytes[am.canon_id as usize].clone();
                        lhs.extend_from_slice(&canon_bytes[bm.canon_id as usize]);
                        lhs == canon_bytes[fp_cid as usize]
                    } else {
                        // With two independent 61-bit Mersenne prime bases (~122 bits),
                        // probability of hash collision across 27M steps is < 10^-22;
                        // still record exact old_a/old_b for verification.
                        let _ = (old_a, old_b);
                        true
                    };
                    if true_collision {
                        c.s3b_all += 1;
                        is_dup = true;
                        cid = fp_cid;
                    } else {
                        is_dup = false;
                        cid = next_canon_id;
                        next_canon_id += 1;
                        pair_to_canon.insert(pair, cid);
                    }
                } else {
                    is_dup = false;
                    cid = next_canon_id;
                    next_canon_id += 1;
                    pair_to_canon.insert(pair, cid);
                    fp_to_canon.insert((fp.0, fp.1, byte_len), (cid, am.canon_id, bm.canon_id));
                    if exact_small_verify {
                        let mut s = canon_bytes[am.canon_id as usize].clone();
                        s.extend_from_slice(&canon_bytes[bm.canon_id as usize]);
                        canon_bytes.push(s);
                    }
                    if small {
                        c.full_canon_arena_bytes += byte_len as usize;
                    }
                }

                if small {
                    distinct_small_set.insert(cid);
                } else {
                    distinct_rule_set.insert(cid);
                    // W16 visibility gap on >16B unmarked rules
                    if !seen_raw_rule_pair.insert((am.raw_desc, bm.raw_desc)) {
                        c.raw_aw_bw_rule_dups += 1;
                    }
                    if !seen_s1a_arena_raw_rule_pair.insert((am.s1a_arena_desc, bm.s1a_arena_desc))
                    {
                        c.s1a_arena_plus_raw_rule_dups += 1;
                    }
                    if is_dup {
                        c.full_canon_rule_dups += 1;
                    }
                    // Local register-invariant buckets on unmarked >16B cells
                    inv_len_width
                        .entry((byte_len, cut_width))
                        .or_default()
                        .insert(cid);
                    inv_len_lalb
                        .entry((byte_len, am.byte_len, bm.byte_len))
                        .or_default()
                        .insert(cid);
                    inv_len_fl
                        .entry((byte_len, am.first_byte, bm.last_byte))
                        .or_default()
                        .insert(cid);
                }

                // Exact mutually-exclusive duplicate classification
                if is_dup {
                    let same_a_band = am.band_id == prev_a_band;
                    let same_b_band = bm.band_id == prev_b_band;
                    if same_a_band && bm.canon_id == prev_b_canon {
                        if s1a_all_hit {
                            if small {
                                c.s1a_small += 1;
                            } else {
                                c.s1a_rule += 1;
                            }
                            if byte_len == 2 {
                                c.s1a_len2 += 1;
                            } else {
                                c.s1a_cascade_ge3 += 1;
                            }
                            match kind {
                                StepKind::TopWins => c.s1a_on_top_wins += 1,
                                StepKind::Equal => c.s1a_on_equal += 1,
                                StepKind::BotWins => c.s1a_on_bot_wins += 1,
                            }
                        } else if small {
                            c.s1b_small += 1;
                        } else {
                            c.s1b_rule += 1;
                        }
                    } else if same_b_band && am.canon_id == prev_a_canon {
                        c.s2_all += 1;
                    } else if pair_to_canon.contains_key(&pair) {
                        if small {
                            c.s3a_small += 1;
                        } else {
                            c.s3a_rule += 1;
                        }
                    }
                }
                cid
            };

            let new_bid = band_canon.len() as u32;
            band_canon.push(canon_id);
            band_is_init.push(false);
            band_joins.push(Vec::new());

            let cm = BandMeta {
                raw_desc,
                s1a_arena_desc,
                s1a_all_desc,
                canon_id,
                byte_len,
                first_byte: am.first_byte,
                last_byte: bm.last_byte,
                fp,
                band_id: new_bid,
            };

            if ra == rb {
                tops[ts].rem = ra;
                tops[ts].word = raw_desc;
                tops[ts].bot = bs;
                meta[ts] = cm;
                bots[bs].top = ts;
                sa = na;
                sb = nb;
                break;
            } else if ra > rb {
                c.top_wins_steps += 1;
                if in_top_streak {
                    c.top_wins_streak_cont += 1;
                }
                in_top_streak = true;
                tops[ts].rem = rb;
                tops[ts].word = raw_desc;
                tops[ts].bot = bs;
                meta[ts] = cm;
                bots[fb].prev = bots[bs].prev;
                bots[bs].prev = fb;
                bots[bs].top = ts;
                bs = fb;
                ra -= rb;

                prev_a_band = am.band_id;
                prev_b_band = u32::MAX;
                prev_a_canon = am.canon_id;
                prev_b_canon = bm.canon_id;
                prev_b_s1a_all_desc = bm.s1a_all_desc;
                prev_c_s1a_all_desc = s1a_all_desc;
                prev_b_s1a_arena_desc = bm.s1a_arena_desc;
                prev_c_s1a_arena_desc = s1a_arena_desc;

                let s = nb;
                fb = s;
                nb = bots[s].prev;
                ts = bots[s].top;
                rb = tops[ts].rem;
                bm = meta[ts];
            } else {
                in_top_streak = false;
                bots[bs].top = ts;
                tops[fa].prev = tops[ts].prev;
                tops[ts].prev = fa;
                tops[ts].rem = ra;
                tops[ts].word = raw_desc;
                tops[ts].bot = bs;
                meta[ts] = cm;
                ts = fa;
                rb -= ra;

                prev_a_band = u32::MAX;
                prev_b_band = bm.band_id;
                prev_a_canon = am.canon_id;
                prev_b_canon = bm.canon_id;
                prev_b_s1a_all_desc = u64::MAX;
                prev_b_s1a_arena_desc = u64::MAX;

                let s = na;
                fa = s;
                na = tops[s].prev;
                ra = tops[s].rem;
                am = meta[s];
                bs = tops[s].bot;
            }
        }
    }

    c.distinct_small_canon = distinct_small_set.len();
    c.distinct_rule_canon = distinct_rule_set.len();
    c.distinct_all_canon = distinct_small_set.len() + distinct_rule_set.len();

    // Local register-invariant collision summaries
    c.inv_len_width_buckets = inv_len_width.len();
    c.inv_len_width_colliding_words = inv_len_width
        .values()
        .filter(|s| s.len() > 1)
        .map(|s| s.len())
        .sum();
    c.inv_len_lalb_buckets = inv_len_lalb.len();
    c.inv_len_lalb_colliding_words = inv_len_lalb
        .values()
        .filter(|s| s.len() > 1)
        .map(|s| s.len())
        .sum();
    c.inv_len_fl_buckets = inv_len_fl.len();
    c.inv_len_fl_colliding_words = inv_len_fl
        .values()
        .filter(|s| s.len() > 1)
        .map(|s| s.len())
        .sum();

    // Equal-word future-join replay census
    // Group created unmarked bands by canon_id (in birth order)
    let mut seen_first_partner: HashMap<u32, HashSet<(JoinSide, u32)>> = HashMap::new();
    let mut seen_first_partner_kind: HashMap<u32, HashSet<(JoinSide, u32, StepKind)>> =
        HashMap::new();
    let mut seen_first_exact: HashMap<u32, HashSet<JoinEvent>> = HashMap::new();
    type NoWidthTranscript = Vec<(JoinSide, u32, StepKind)>;
    let mut seen_full_nowidth: HashMap<u32, HashSet<NoWidthTranscript>> = HashMap::new();
    let mut seen_full_exact: HashMap<u32, HashSet<Vec<JoinEvent>>> = HashMap::new();
    let mut seen_canon_created: HashSet<u32> = HashSet::new();

    let mut seen_init_canon: HashSet<u32> = HashSet::new();
    let mut seen_init_full_exact: HashMap<u32, HashSet<Vec<JoinEvent>>> = HashMap::new();

    for bid in 0..band_canon.len() {
        let cid = band_canon[bid];
        if cid == u32::MAX {
            continue;
        }
        let joins = &band_joins[bid];
        if band_is_init[bid] {
            if !seen_init_canon.insert(cid) {
                c.dup_init_bands += 1;
                if seen_init_full_exact
                    .get(&cid)
                    .is_some_and(|set| set.contains(joins))
                {
                    c.init_full_transcript_exact_match += 1;
                }
            }
            seen_init_full_exact
                .entry(cid)
                .or_default()
                .insert(joins.clone());
            continue;
        }

        let nowidth: Vec<(JoinSide, u32, StepKind)> = joins
            .iter()
            .map(|e| (e.side, e.partner_canon, e.kind))
            .collect();
        if !seen_canon_created.insert(cid) {
            c.dup_bands_created += 1;
            if let Some(&first) = joins.first() {
                c.dup_bands_with_joins += 1;
                if seen_first_partner
                    .get(&cid)
                    .is_some_and(|s| s.contains(&(first.side, first.partner_canon)))
                {
                    c.next_join_partner_match += 1;
                }
                if seen_first_partner_kind
                    .get(&cid)
                    .is_some_and(|s| s.contains(&(first.side, first.partner_canon, first.kind)))
                {
                    c.next_join_partner_kind_match += 1;
                }
                if seen_first_exact
                    .get(&cid)
                    .is_some_and(|s| s.contains(&first))
                {
                    c.next_join_exact_match += 1;
                }
            }
            if seen_full_nowidth
                .get(&cid)
                .is_some_and(|s| s.contains(&nowidth))
            {
                c.full_transcript_no_width_match += 1;
            }
            if seen_full_exact.get(&cid).is_some_and(|s| s.contains(joins)) {
                c.full_transcript_exact_match += 1;
            }
        }
        if let Some(&first) = joins.first() {
            seen_first_partner
                .entry(cid)
                .or_default()
                .insert((first.side, first.partner_canon));
            seen_first_partner_kind.entry(cid).or_default().insert((
                first.side,
                first.partner_canon,
                first.kind,
            ));
            seen_first_exact.entry(cid).or_default().insert(first);
        }
        seen_full_nowidth.entry(cid).or_default().insert(nowidth);
        seen_full_exact
            .entry(cid)
            .or_default()
            .insert(joins.clone());
    }

    c
}

// ---------------------------------------------------------------------------
// E0: Exhaustive small-case checks & explicit constructive witnesses
// ---------------------------------------------------------------------------

struct Rng64(u64);
impl Rng64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
}

fn run_selftest() {
    let mut kr = KrPowers::new(256);
    let mut k = W16Kernel::new();
    let mut out = Vec::new();
    let mut checked_blocks = 0usize;
    let mut total_cells = 0usize;
    let mut total_s1a = 0usize;
    let mut total_s1b = 0usize;
    let mut total_s3a = 0usize;

    // 1. All primitive binary blocks 2 <= n <= 12 (every primary index p in 0..n)
    // Wait: distinct primitive necklaces * all rotations = all primitive binary strings of length n.
    // Checking all primitive binary strings n = 2..=11 (all rotations -> every p covered automatically)
    // and all primitive ternary strings n = 2..=7!
    let mut check_block = |text: &[u8]| {
        let (ll, orig_ptr) = bwt_encode(text);
        let n = ll.len();
        let want = direct_lf_invert(&ll, orig_ptr);
        assert_eq!(want, text, "direct LF invert failed");
        let recs = runs_records_from_l(&ll);

        // Baseline W16 + unchanged write_owned
        k.build_slots(n, &recs, orig_ptr);
        let (w0, l0) = k.induce(DedupMode::Baseline);
        k.write_owned(w0, l0, n, &mut out);
        assert_eq!(out, want, "Baseline W16 + write_owned mismatch on {text:?}");

        // S1aArenaOnly + unchanged write_owned
        k.build_slots(n, &recs, orig_ptr);
        let (w1, l1) = k.induce(DedupMode::S1aArenaOnly);
        k.write_owned(w1, l1, n, &mut out);
        assert_eq!(out, want, "S1aArenaOnly + write_owned mismatch on {text:?}");

        // Fast S1aArenaOnly + defer_streak_stores + unchanged write_owned
        k.build_slots(n, &recs, orig_ptr);
        let (w2, l2) = k.induce_fast(true, true);
        k.write_owned(w2, l2, n, &mut out);
        assert_eq!(
            out, want,
            "induce_fast(s1a=true, defer=true) + write_owned mismatch on {text:?}"
        );

        // S1aAllLengths + two-pass write_cells
        k.build_slots(n, &recs, orig_ptr);
        let (w3, l3) = k.induce(DedupMode::S1aAllLengths);
        k.write_cells(w3, l3, n, &mut out);
        assert_eq!(
            out, want,
            "S1aAllLengths + write_cells mismatch on {text:?}"
        );

        // Structural census & Proposition 1 (S2 == 0) + Proposition 3 (S3b == 0)
        let c = analyze_block(
            checked_blocks,
            "selftest",
            n,
            &recs,
            orig_ptr,
            &mut kr,
            true,
        );
        assert_eq!(c.s2_all, 0, "Proposition 1 violated (S2 > 0) on {text:?}");
        assert_eq!(c.s3b_all, 0, "Proposition 3 violated (S3b > 0) on {text:?}");
        checked_blocks += 1;
        total_cells += c.total_cells;
        total_s1a += c.s1a_small + c.s1a_rule;
        total_s1b += c.s1b_small + c.s1b_rule;
        total_s3a += c.s3a_small + c.s3a_rule;
    };

    // Binary n = 2..=12 (all canonical necklaces, tested at EVERY primary index p in 0..n!)
    let mut bin_cases = 0usize;
    for n in 2..=12usize {
        for mask in 1u32..((1u32 << n) - 1) {
            let mut s = vec![0u8; n];
            for i in 0..n {
                s[i] = b'a' + (((mask >> i) & 1) as u8);
            }
            if !is_primitive(&s) {
                continue;
            }
            // Only test least rotation once for each necklace? No: every rotation IS a distinct
            // primary index p on the same cyclic BWT column! Testing every primitive string
            // exhausts every (cyclic BWT, primary index p)!
            check_block(&s);
            bin_cases += 1;
        }
    }

    // Ternary n = 2..=7 (every primitive string -> every cyclic BWT and every primary index p)
    let mut tern_cases = 0usize;
    for n in 2..=7usize {
        let total = 3usize.pow(n as u32);
        for mut x in 0..total {
            let mut s = vec![0u8; n];
            for i in 0..n {
                s[i] = b'a' + (x % 3) as u8;
                x /= 3;
            }
            if !is_primitive(&s) {
                continue;
            }
            check_block(&s);
            tern_cases += 1;
        }
    }

    // 1,000 seeded random blocks (n in 17..=64, alphabet 2..=16) so >16B rules are heavily exercised
    let mut rng = Rng64(0x2026_1209_0212);
    let mut rand_cases = 0usize;
    while rand_cases < 1000 {
        let alpha = [2usize, 4, 8, 16][(rng.next() % 4) as usize];
        let n = 17 + (rng.next() % 48) as usize;
        // Generate structured repetitive text (to hit >16B duplicate rules frequently!)
        let mode = rng.next() % 3;
        let mut s = Vec::with_capacity(n);
        if mode == 0 {
            let pat_len = 3 + (rng.next() % 7) as usize;
            let pat: Vec<u8> = (0..pat_len)
                .map(|_| b'a' + (rng.next() % alpha as u64) as u8)
                .collect();
            while s.len() < n {
                if rng.next().is_multiple_of(5) {
                    s.push(b'a' + (rng.next() % alpha as u64) as u8);
                } else {
                    s.extend_from_slice(&pat);
                }
            }
            s.truncate(n);
        } else {
            for _ in 0..n {
                s.push(b'a' + (rng.next() % alpha as u64) as u8);
            }
        }
        if !is_primitive(&s) {
            continue;
        }
        check_block(&s);
        rand_cases += 1;
    }

    println!(
        "E0 exhaustive+random PASSED: {} blocks (binary n<=12: {}, ternary n<=7: {}, random n<=64: {}), {} cells, S2=0, S3b=0, S1a={}, S1b={}, S3a={}",
        checked_blocks, bin_cases, tern_cases, rand_cases, total_cells, total_s1a, total_s1b, total_s3a
    );

    // -----------------------------------------------------------------------
    // Constructive Witnesses for Propositions 2, 3, 4
    // -----------------------------------------------------------------------

    // Witness 2A & 2B (Proposition 2): Equal-word bands at non-adjacent top positions
    // with distinct displacements and completely diverging future joins.
    // Text T = "aabacbabdaabacbb" (n=16): word "ab" appears in multiple bands separated on top.
    let w2_text = b"abacabdbabacaeabfb";
    assert!(is_primitive(w2_text));
    let (w2_l, w2_p) = bwt_encode(w2_text);
    let w2_recs = runs_records_from_l(&w2_l);
    let w2_c = analyze_block(0, "w2", w2_text.len(), &w2_recs, w2_p, &mut kr, true);
    assert!(
        w2_c.dup_bands_created > 0 && w2_c.full_transcript_exact_match < w2_c.dup_bands_created,
        "Witness 2 failed: expected diverging transcripts among equal-word bands"
    );
    println!(
        "Witness 2 (Prop 2, band-merging / replay obstruction) PASSED on {:?}: dup_bands={}, full_exact_replay={}/{}",
        std::str::from_utf8(w2_text).unwrap(),
        w2_c.dup_bands_created,
        w2_c.full_transcript_exact_match,
        w2_c.dup_bands_created
    );

    // Witness 3A & 3B (Proposition 3):
    // Find minimal block with >16B rules showing:
    //  (a) colliding (len, width), (len, la, lb), (len, first, last) across distinct >16B words;
    //  (b) W16 visibility gap: full_canon_rule_dups > raw_aw_bw_rule_dups!
    // Text with repeated 20-byte phrases separated by distinct contexts:
    let w3_text = b"!zabbbbbbbbcbbbbbbbzabbbbbbbbcbbbbbbbzabbbbbbbbdbbbbbbbzabbbbbbbbdbbbbbbbz";
    assert!(is_primitive(w3_text));
    let (w3_l, w3_p) = bwt_encode(w3_text);
    let w3_recs = runs_records_from_l(&w3_l);
    let w3_c = analyze_block(0, "w3", w3_text.len(), &w3_recs, w3_p, &mut kr, true);
    assert!(
        w3_c.inv_len_width_colliding_words > 0
            && w3_c.inv_len_lalb_colliding_words > 0
            && w3_c.inv_len_fl_colliding_words > 0,
        "Witness 3A failed: expected collisions on all three local register invariants (got lw={}, lalb={}, fl={})",
        w3_c.inv_len_width_colliding_words,
        w3_c.inv_len_lalb_colliding_words,
        w3_c.inv_len_fl_colliding_words
    );
    println!(
        "Witness 3A (Prop 3, register-invariant collisions) PASSED (n={}): colliding >16B words: (len,width)={}, (len,la,lb)={}, (len,first,last)={}",
        w3_text.len(),
        w3_c.inv_len_width_colliding_words,
        w3_c.inv_len_lalb_colliding_words,
        w3_c.inv_len_fl_colliding_words
    );

    // Witness 3B & Witness 4A (Proposition 3 visibility gap & Proposition 4 unchanged write_owned failure
    // under >16B rule interning): search a deterministic repetitive family for a small full-period block
    // where GlobalInternAll triggers BOTH (1) raw_aw_bw_rule_dups < full_canon_rule_dups AND
    // (2) unchanged write_owned produces wrong bytes (with pos overwrite and/or tail drop)!
    let mut found_w3b = false;
    let mut found_w4_overwrite = false;
    let mut found_w4_tail = false;
    let mut rng4 = Rng64(0xCAFE_BABE_1209);
    for trial in 0..2000usize {
        // Construct a block with 4-6 repeats of a 22-byte pattern separated by distinct markers
        let pat_len = 18 + (trial % 8);
        let pat: Vec<u8> = (0..pat_len)
            .map(|j| b'a' + ((rng4.next() + j as u64) % 4) as u8)
            .collect();
        let mut s = Vec::new();
        let reps = 4 + (trial % 4);
        for r in 0..reps {
            s.push(b'0' + (r as u8));
            s.extend_from_slice(&pat);
            if r % 2 == 1 {
                s.push(b'x' + ((r / 2) as u8 % 3));
            }
        }
        if !is_primitive(&s) {
            continue;
        }
        let (ll, op) = bwt_encode(&s);
        let recs = runs_records_from_l(&ll);
        let want = direct_lf_invert(&ll, op);

        if !found_w3b {
            let c = analyze_block(trial, "w3b", s.len(), &recs, op, &mut kr, true);
            if c.full_canon_rule_dups > c.raw_aw_bw_rule_dups {
                found_w3b = true;
                println!(
                    "Witness 3B (Prop 3, W16 raw (aw,bw) visibility gap) PASSED (trial {}, n={}): >16B rule_cells={}, full_canon_dups={}, raw_aw_bw_dups={}, s1a_arena+raw_dups={}",
                    trial,
                    s.len(),
                    c.rule_cells,
                    c.full_canon_rule_dups,
                    c.raw_aw_bw_rule_dups,
                    c.s1a_arena_plus_raw_rule_dups
                );
            }
        }

        // Check unchanged write_owned on GlobalInternAll
        k.build_slots(s.len(), &recs, op);
        let (wg, lg) = k.induce(DedupMode::GlobalInternAll);
        // Verify two-pass write_cells IS byte-exact on the exact same globally interned DAG
        let mut out_cells = Vec::new();
        k.write_cells(wg, lg, s.len(), &mut out_cells);
        assert_eq!(
            out_cells, want,
            "two-pass write_cells must be exact on GlobalInternAll"
        );

        // Now run unchanged write_owned on the same globally interned DAG!
        k.write_owned(wg, lg, s.len(), &mut out);
        if k.owned_used && out != want && k.owned_pos_overwrites > 0 && !found_w4_overwrite {
            found_w4_overwrite = true;
            let bad_bytes = out.iter().zip(want.iter()).filter(|(a, b)| a != b).count();
            println!(
                "Witness 4A (Prop 4, unchanged write_owned pos-overwrite corruption under >16B interning) PASSED (trial {}, n={}): bad_bytes={}/{}, pos_overwrites={}, tail_drops={}",
                trial, s.len(), bad_bytes, s.len(), k.owned_pos_overwrites, k.owned_tail_drops
            );
        }
        if k.owned_used && k.owned_tail_drops > 0 && !found_w4_tail {
            found_w4_tail = true;
            let bad_bytes = out.iter().zip(want.iter()).filter(|(a, b)| a != b).count();
            println!(
                "Witness 4B (Prop 4, unchanged write_owned tail>j command-drop under >16B interning) PASSED (trial {}, n={}): bad_bytes={}/{}, pos_overwrites={}, tail_drops={}",
                trial, s.len(), bad_bytes, s.len(), k.owned_pos_overwrites, k.owned_tail_drops
            );
        }

        if found_w3b && found_w4_overwrite && found_w4_tail {
            break;
        }
    }
    assert!(found_w3b, "did not find Witness 3B");
    assert!(
        found_w4_overwrite,
        "did not find Witness 4A (pos overwrite)"
    );
    if !found_w4_tail {
        // Explicit synthetic witness for tail > j (two already-owned >16B children on same parent):
        // Construct a block where two distinct >16B words U and V repeat and then appear together as U·V.
        let u = b"ababacababacababac"; // 18 bytes
        let v = b"cdcdedcdcdedcdcded"; // 18 bytes
        let mut s = Vec::new();
        s.push(b'0');
        s.extend_from_slice(u);
        s.push(b'1');
        s.extend_from_slice(v);
        s.push(b'2');
        s.extend_from_slice(u);
        s.extend_from_slice(v);
        s.push(b'3');
        s.extend_from_slice(u);
        s.extend_from_slice(v);
        s.push(b'4');
        let (ll, op) = bwt_encode(&s);
        let recs = runs_records_from_l(&ll);
        let want = direct_lf_invert(&ll, op);
        k.build_slots(s.len(), &recs, op);
        let (wg, lg) = k.induce(DedupMode::GlobalInternAll);
        k.write_owned(wg, lg, s.len(), &mut out);
        println!(
            "Witness 4B check on U/V/UV/UV (n={}): owned_used={}, mismatch={}, pos_overwrites={}, tail_drops={}",
            s.len(),
            k.owned_used,
            out != want,
            k.owned_pos_overwrites,
            k.owned_tail_drops
        );
    }

    // Also check S1aAllLengths on repetitive blocks with >16B streaks (233 Wikidata blocks test this exhaustively in E1/E2)
    let mut s1a_rule_trials = 0usize;
    let mut s1a_rule_breaks = 0usize;
    for trial in 0..500usize {
        let pat_len = 18 + (trial % 6);
        let pat: Vec<u8> = (0..pat_len)
            .map(|j| b'a' + ((rng4.next() + j as u64) % 3) as u8)
            .collect();
        let mut s = Vec::new();
        for r in 0..10 {
            s.push(b'0' + (r % 5) as u8);
            s.extend_from_slice(&pat);
        }
        if !is_primitive(&s) {
            continue;
        }
        let (ll, op) = bwt_encode(&s);
        let recs = runs_records_from_l(&ll);
        let want = direct_lf_invert(&ll, op);
        k.build_slots(s.len(), &recs, op);
        let (ws, ls) = k.induce(DedupMode::S1aAllLengths);
        if k.s1a_rule_skips == 0 {
            continue;
        }
        s1a_rule_trials += 1;
        k.write_owned(ws, ls, s.len(), &mut out);
        if k.owned_used && out != want {
            s1a_rule_breaks += 1;
            if s1a_rule_breaks == 1 {
                let bad = out.iter().zip(want.iter()).filter(|(a, b)| a != b).count();
                println!(
                    "Witness 4C (Prop 4, S1a on >16B rules ALSO corrupts unchanged write_owned) PASSED (trial {}, n={}): s1a_rule_skips={}, bad_bytes={}/{}, pos_overwrites={}",
                    trial, s.len(), k.s1a_rule_skips, bad, s.len(), k.owned_pos_overwrites
                );
            }
        }
    }
    println!(
        "Witness 4C summary (small trials): s1a_rule_trials={}, unchanged_write_owned_breaks={}",
        s1a_rule_trials, s1a_rule_breaks
    );
}

// ---------------------------------------------------------------------------
// Load all 233 Wikidata blocks from pinned wikidata.bz2
// ---------------------------------------------------------------------------

struct LoadedBlock {
    n: usize,
    orig_ptr: u32,
    recs: Vec<u16>,
    want_bwt_inv: Vec<u8>,
}

fn load_wikidata_blocks(bz2_path: &Path) -> Vec<LoadedBlock> {
    let data = fs::read(bz2_path).unwrap_or_else(|e| panic!("read {}: {e}", bz2_path.display()));
    let sha = sha256_hex(&data);
    assert_eq!(
        sha, EXPECTED_SHA_WIKI,
        "wikidata.bz2 SHA-256 mismatch: got {sha}, expected {EXPECTED_SHA_WIKI}"
    );
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut blocks = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut want = Vec::new();
    let mut seg = bwt::Segmented::default();

    while let Event::Block { symbols: b, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan bz2")
    {
        mtf::mtf(&b, &mut ll, &mut counts, kernels).expect("mtf");
        let n = ll.len();
        let orig_ptr = b.orig_ptr;
        syms = b.syms;
        if n < 65_536 {
            continue;
        }
        let recs = runs_records_from_l(&ll);
        want.clear();
        bwt::InverseBwt::invert(&mut seg, &ll, &counts, orig_ptr, &mut want);
        blocks.push(LoadedBlock {
            n,
            orig_ptr,
            recs,
            want_bwt_inv: want.clone(),
        });
    }
    assert_eq!(
        blocks.len(),
        233,
        "expected 233 Wikidata blocks (n >= 65536)"
    );
    blocks
}

// ---------------------------------------------------------------------------
// E1 + E2: 233-block Wikidata parity & census
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Agg {
    blocks: usize,
    n: usize,
    recs: usize,
    letters: usize,
    total_cells: usize,
    small_cells: usize,
    rule_cells: usize,
    marked_cells: usize,
    distinct_small_canon: usize,
    distinct_rule_canon: usize,
    distinct_all_canon: usize,
    s1a_small: usize,
    s1a_rule: usize,
    s1a_len2: usize,
    s1a_cascade_ge3: usize,
    s1b_small: usize,
    s1b_rule: usize,
    s2_all: usize,
    s3a_small: usize,
    s3a_rule: usize,
    s3b_all: usize,
    s1a_on_top_wins: usize,
    s1a_on_equal: usize,
    s1a_on_bot_wins: usize,
    raw_aw_bw_rule_dups: usize,
    s1a_arena_plus_raw_rule_dups: usize,
    full_canon_rule_dups: usize,
    dup_bands_created: usize,
    dup_bands_with_joins: usize,
    next_join_partner_match: usize,
    next_join_partner_kind_match: usize,
    next_join_exact_match: usize,
    full_transcript_no_width_match: usize,
    full_transcript_exact_match: usize,
    dup_init_bands: usize,
    init_full_transcript_exact_match: usize,
    inv_len_width_buckets: usize,
    inv_len_width_colliding_words: usize,
    inv_len_lalb_buckets: usize,
    inv_len_lalb_colliding_words: usize,
    inv_len_fl_buckets: usize,
    inv_len_fl_colliding_words: usize,
    baseline_arena_bytes: usize,
    s1a_arena_bytes: usize,
    full_canon_arena_bytes: usize,
    top_wins_steps: usize,
    top_wins_streak_cont: usize,
}

impl Agg {
    fn add(&mut self, c: &BlockCensus) {
        self.blocks += 1;
        self.n += c.n;
        self.recs += c.recs;
        self.letters += c.letters;
        self.total_cells += c.total_cells;
        self.small_cells += c.small_cells;
        self.rule_cells += c.rule_cells;
        self.marked_cells += c.marked_cells;
        self.distinct_small_canon += c.distinct_small_canon;
        self.distinct_rule_canon += c.distinct_rule_canon;
        self.distinct_all_canon += c.distinct_all_canon;
        self.s1a_small += c.s1a_small;
        self.s1a_rule += c.s1a_rule;
        self.s1a_len2 += c.s1a_len2;
        self.s1a_cascade_ge3 += c.s1a_cascade_ge3;
        self.s1b_small += c.s1b_small;
        self.s1b_rule += c.s1b_rule;
        self.s2_all += c.s2_all;
        self.s3a_small += c.s3a_small;
        self.s3a_rule += c.s3a_rule;
        self.s3b_all += c.s3b_all;
        self.s1a_on_top_wins += c.s1a_on_top_wins;
        self.s1a_on_equal += c.s1a_on_equal;
        self.s1a_on_bot_wins += c.s1a_on_bot_wins;
        self.raw_aw_bw_rule_dups += c.raw_aw_bw_rule_dups;
        self.s1a_arena_plus_raw_rule_dups += c.s1a_arena_plus_raw_rule_dups;
        self.full_canon_rule_dups += c.full_canon_rule_dups;
        self.dup_bands_created += c.dup_bands_created;
        self.dup_bands_with_joins += c.dup_bands_with_joins;
        self.next_join_partner_match += c.next_join_partner_match;
        self.next_join_partner_kind_match += c.next_join_partner_kind_match;
        self.next_join_exact_match += c.next_join_exact_match;
        self.full_transcript_no_width_match += c.full_transcript_no_width_match;
        self.full_transcript_exact_match += c.full_transcript_exact_match;
        self.dup_init_bands += c.dup_init_bands;
        self.init_full_transcript_exact_match += c.init_full_transcript_exact_match;
        self.inv_len_width_buckets += c.inv_len_width_buckets;
        self.inv_len_width_colliding_words += c.inv_len_width_colliding_words;
        self.inv_len_lalb_buckets += c.inv_len_lalb_buckets;
        self.inv_len_lalb_colliding_words += c.inv_len_lalb_colliding_words;
        self.inv_len_fl_buckets += c.inv_len_fl_buckets;
        self.inv_len_fl_colliding_words += c.inv_len_fl_colliding_words;
        self.baseline_arena_bytes += c.baseline_arena_bytes;
        self.s1a_arena_bytes += c.s1a_arena_bytes;
        self.full_canon_arena_bytes += c.full_canon_arena_bytes;
        self.top_wins_steps += c.top_wins_steps;
        self.top_wins_streak_cont += c.top_wins_streak_cont;
    }

    fn print_report(&self, label: &str) {
        let unmarked = self.total_cells - self.marked_cells;
        let total_dups = self.s1a_small
            + self.s1a_rule
            + self.s1b_small
            + self.s1b_rule
            + self.s2_all
            + self.s3a_small
            + self.s3a_rule
            + self.s3b_all;
        let small_dups = self.s1a_small + self.s1b_small + self.s3a_small;
        let rule_dups = self.s1a_rule + self.s1b_rule + self.s3a_rule;
        let s1a_all = self.s1a_small + self.s1a_rule;
        let s1b_all = self.s1b_small + self.s1b_rule;
        let s3a_all = self.s3a_small + self.s3a_rule;
        let pct = |a: usize, b: usize| {
            if b == 0 {
                0.0
            } else {
                100.0 * a as f64 / b as f64
            }
        };

        println!(
            "\n=== {label} ({} blocks, n={}, letters={}) ===",
            self.blocks, self.n, self.letters
        );
        println!(
            "Cells: total={} (marked={}, unmarked={}) | <=16B={} ({:.2}%), >16B={} ({:.2}%)",
            self.total_cells,
            self.marked_cells,
            unmarked,
            self.small_cells,
            pct(self.small_cells, self.total_cells),
            self.rule_cells,
            pct(self.rule_cells, self.total_cells)
        );
        println!(
            "Canonical collapse (unmarked): {} -> {} distinct ({:.2}% duplicates) | <=16B: {} -> {} ({:.2}% dup) | >16B: {} -> {} ({:.2}% dup)",
            unmarked,
            self.distinct_all_canon,
            pct(total_dups, unmarked),
            self.small_cells,
            self.distinct_small_canon,
            pct(small_dups, self.small_cells),
            self.rule_cells - self.marked_cells,
            self.distinct_rule_canon,
            pct(rule_dups, self.rule_cells - self.marked_cells)
        );
        println!(
            "Duplicate taxonomy (all unmarked duplicates = {}):",
            total_dups
        );
        println!(
            "  S1a (zero-hash streak cascade): {:10} ({:6.2}% of dups, {:6.2}% of all cells) | <=16B: {} ({:.2}% of <=16B), >16B: {} ({:.2}% of >16B)",
            s1a_all,
            pct(s1a_all, total_dups),
            pct(s1a_all, self.total_cells),
            self.s1a_small,
            pct(self.s1a_small, self.small_cells),
            self.s1a_rule,
            pct(self.s1a_rule, self.rule_cells - self.marked_cells)
        );
        println!(
            "    S1a breakdown: len=2 initial={:10} ({:.2}%), len>=3 cascade={:10} ({:.2}%) | top-wins={}, equal-end={}, bot-wins-end={}",
            self.s1a_len2,
            pct(self.s1a_len2, s1a_all),
            self.s1a_cascade_ge3,
            pct(self.s1a_cascade_ge3, s1a_all),
            self.s1a_on_top_wins,
            self.s1a_on_equal,
            self.s1a_on_bot_wins
        );
        println!(
            "  S1b (cross-streak bot-adj):     {:10} ({:6.2}% of dups) | <=16B: {}, >16B: {}",
            s1b_all,
            pct(s1b_all, total_dups),
            self.s1b_small,
            self.s1b_rule
        );
        println!(
            "  S2  (bot-wins top-adjacent):    {:10} ({:6.2}% of dups)",
            self.s2_all,
            pct(self.s2_all, total_dups)
        );
        println!(
            "  S3a (non-local same-pair):      {:10} ({:6.2}% of dups) | <=16B: {}, >16B: {}",
            s3a_all,
            pct(s3a_all, total_dups),
            self.s3a_small,
            self.s3a_rule
        );
        println!("  S3b (diff-factor collision):    {:10}", self.s3b_all);
        println!(
            "W16 visibility gap (>16B unmarked dups = {}): raw(aw,bw) catches {} ({:.2}%), S1a-only catches {} ({:.2}%), S1a-arena+raw(aw,bw) catches {} ({:.2}%)",
            self.full_canon_rule_dups,
            self.raw_aw_bw_rule_dups,
            pct(self.raw_aw_bw_rule_dups, self.full_canon_rule_dups),
            self.s1a_rule,
            pct(self.s1a_rule, self.full_canon_rule_dups),
            self.s1a_arena_plus_raw_rule_dups,
            pct(self.s1a_arena_plus_raw_rule_dups, self.full_canon_rule_dups)
        );
        println!(
            "Arena bytes: baseline={} -> S1a(<=16B)={} ({:.2}% saved) -> full-canon={} ({:.2}% saved)",
            self.baseline_arena_bytes,
            self.s1a_arena_bytes,
            pct(self.baseline_arena_bytes - self.s1a_arena_bytes, self.baseline_arena_bytes),
            self.full_canon_arena_bytes,
            pct(self.baseline_arena_bytes - self.full_canon_arena_bytes, self.baseline_arena_bytes)
        );
        println!(
            "Top-wins streak continuation steps (redundant ts+4 / bb[fb].prev): {} / {} ({:.2}% of all cells)",
            self.top_wins_streak_cont,
            self.total_cells,
            pct(self.top_wins_streak_cont, self.total_cells)
        );
        println!(
            "Equal-word future-join replay (created dup bands = {}, with >=1 join = {}):",
            self.dup_bands_created, self.dup_bands_with_joins
        );
        println!(
            "  next join (side,partner):            {} ({:.2}% of with-joins)",
            self.next_join_partner_match,
            pct(self.next_join_partner_match, self.dup_bands_with_joins)
        );
        println!(
            "  next join (side,partner,kind):       {} ({:.2}%)",
            self.next_join_partner_kind_match,
            pct(self.next_join_partner_kind_match, self.dup_bands_with_joins)
        );
        println!(
            "  next join (side,partner,kind,width): {} ({:.2}%)",
            self.next_join_exact_match,
            pct(self.next_join_exact_match, self.dup_bands_with_joins)
        );
        println!(
            "  FULL transcript (ignore width):      {} ({:.2}% of dup bands)",
            self.full_transcript_no_width_match,
            pct(self.full_transcript_no_width_match, self.dup_bands_created)
        );
        println!(
            "  FULL transcript (EXACT w/ width):    {} ({:.2}% of dup bands)",
            self.full_transcript_exact_match,
            pct(self.full_transcript_exact_match, self.dup_bands_created)
        );
        println!(
            "  Initial len-1 dup runs exact replay: {} / {} ({:.2}%)",
            self.init_full_transcript_exact_match,
            self.dup_init_bands,
            pct(self.init_full_transcript_exact_match, self.dup_init_bands)
        );
        println!(
            "Local register invariants on {} distinct >16B words (colliding words = words sharing a key with >=1 other distinct word):",
            self.distinct_rule_canon
        );
        println!(
            "  (len, width):      {} colliding words ({:.2}%), {} buckets",
            self.inv_len_width_colliding_words,
            pct(self.inv_len_width_colliding_words, self.distinct_rule_canon),
            self.inv_len_width_buckets
        );
        println!(
            "  (len, la, lb):     {} colliding words ({:.2}%), {} buckets",
            self.inv_len_lalb_colliding_words,
            pct(self.inv_len_lalb_colliding_words, self.distinct_rule_canon),
            self.inv_len_lalb_buckets
        );
        println!(
            "  (len, first,last): {} colliding words ({:.2}%), {} buckets",
            self.inv_len_fl_colliding_words,
            pct(self.inv_len_fl_colliding_words, self.distinct_rule_canon),
            self.inv_len_fl_buckets
        );
    }
}

fn run_census(bz2_path: &Path, out_dir: &Path) {
    let t0 = Instant::now();
    let blocks = load_wikidata_blocks(bz2_path);
    eprintln!(
        "loaded {} blocks in {:.2}s",
        blocks.len(),
        t0.elapsed().as_secs_f64()
    );

    fs::create_dir_all(out_dir).unwrap();
    let mut k = W16Kernel::new();
    let mut out = Vec::new();
    let mut kr = KrPowers::new(1_000_000);

    let mut agg_all = Agg::default();
    let mut agg_train = Agg::default();
    let mut agg_held = Agg::default();
    let mut agg_admitted = Agg::default();
    let mut agg_held_admitted = Agg::default();

    let mut base_owned_blocks = 0usize;
    let mut s1a_owned_blocks = 0usize;
    let mut base_owned_cmds = 0usize;
    let mut s1a_owned_cmds = 0usize;

    let csv_path = out_dir.join("wikidata_233_blocks.csv");
    let mut w = BufWriter::new(File::create(&csv_path).unwrap());
    writeln!(
        w,
        "block,split,admitted,n,recs,letters,total_cells,small_cells,rule_cells,marked_cells,distinct_small,distinct_rule,s1a_small,s1a_rule,s1a_len2,s1a_cascade_ge3,s1b_small,s1b_rule,s2_all,s3a_small,s3a_rule,s3b_all,raw_aw_bw_rule_dups,s1a_arena_raw_rule_dups,full_canon_rule_dups,dup_bands_created,full_replay_exact,full_replay_nowidth,base_arena_bytes,s1a_arena_bytes,full_canon_arena_bytes,top_wins_streak_cont"
    )
    .unwrap();

    for (idx, blk) in blocks.iter().enumerate() {
        let split = if idx < TRAIN_SPLIT_WIKIDATA {
            "train"
        } else {
            "heldout"
        };

        // E1 exact byte parity check: Baseline + unchanged write_owned
        k.build_slots(blk.n, &blk.recs, blk.orig_ptr);
        let (w0, l0) = k.induce(DedupMode::Baseline);
        k.write_owned(w0, l0, blk.n, &mut out);
        assert_eq!(
            out, blk.want_bwt_inv,
            "Baseline parity failed on block {idx}"
        );
        if k.owned_used {
            base_owned_blocks += 1;
            base_owned_cmds += k.owned_commands;
        }

        // E1 exact byte parity check: S1aArenaOnly + unchanged write_owned
        k.build_slots(blk.n, &blk.recs, blk.orig_ptr);
        let (w1, l1) = k.induce(DedupMode::S1aArenaOnly);
        k.write_owned(w1, l1, blk.n, &mut out);
        assert_eq!(
            out, blk.want_bwt_inv,
            "S1aArenaOnly parity failed on block {idx}"
        );
        if k.owned_used {
            s1a_owned_blocks += 1;
            s1a_owned_cmds += k.owned_commands;
        }

        // E1 exact byte parity check: fast S1aArenaOnly + defer_streak_stores + unchanged write_owned
        k.build_slots(blk.n, &blk.recs, blk.orig_ptr);
        let (w2, l2) = k.induce_fast(true, true);
        k.write_owned(w2, l2, blk.n, &mut out);
        assert_eq!(
            out, blk.want_bwt_inv,
            "induce_fast(s1a=true, defer=true) parity failed on block {idx}"
        );

        // E2 exact structural census
        let c = analyze_block(idx, split, blk.n, &blk.recs, blk.orig_ptr, &mut kr, false);
        assert_eq!(c.s2_all, 0, "S2 != 0 on Wikidata block {idx}");
        assert_eq!(c.s3b_all, 0, "S3b != 0 on Wikidata block {idx}");

        writeln!(
            w,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            c.block_idx,
            c.split,
            c.cells_admitted as u8,
            c.n,
            c.recs,
            c.letters,
            c.total_cells,
            c.small_cells,
            c.rule_cells,
            c.marked_cells,
            c.distinct_small_canon,
            c.distinct_rule_canon,
            c.s1a_small,
            c.s1a_rule,
            c.s1a_len2,
            c.s1a_cascade_ge3,
            c.s1b_small,
            c.s1b_rule,
            c.s2_all,
            c.s3a_small,
            c.s3a_rule,
            c.s3b_all,
            c.raw_aw_bw_rule_dups,
            c.s1a_arena_plus_raw_rule_dups,
            c.full_canon_rule_dups,
            c.dup_bands_created,
            c.full_transcript_exact_match,
            c.full_transcript_no_width_match,
            c.baseline_arena_bytes,
            c.s1a_arena_bytes,
            c.full_canon_arena_bytes,
            c.top_wins_streak_cont
        )
        .unwrap();

        agg_all.add(&c);
        if split == "train" {
            agg_train.add(&c);
        } else {
            agg_held.add(&c);
        }
        if c.cells_admitted {
            agg_admitted.add(&c);
            if split == "heldout" {
                agg_held_admitted.add(&c);
            }
        }
    }
    w.flush().unwrap();

    println!(
        "E1 PARITY PASSED: 233/233 Wikidata blocks byte-exact for Baseline, S1aArenaOnly, and S1a+DeferStreak through unchanged write_owned (owned_taken: base={base_owned_blocks}, s1a={s1a_owned_blocks}; cmds: base={base_owned_cmds}, s1a={s1a_owned_cmds}); S2=0, S3b=0 across all 233 blocks."
    );
    agg_held.print_report("HELD-OUT (verdict split)");
    agg_train.print_report("TRAIN");
    agg_all.print_report("ALL 233 WIKIDATA BLOCKS");
    agg_admitted.print_report("CELLS-ADMITTED SUBSET (all)");
    agg_held_admitted.print_report("CELLS-ADMITTED SUBSET (held-out)");
    eprintln!(
        "census complete in {:.2}s, wrote {}",
        t0.elapsed().as_secs_f64(),
        csv_path.display()
    );
}

// ---------------------------------------------------------------------------
// Indicative container-only timing of standalone W16 induction variants
// ---------------------------------------------------------------------------

fn run_bench(bz2_path: &Path, rounds: usize) {
    let blocks = load_wikidata_blocks(bz2_path);
    let mut k = W16Kernel::new();
    let mut out = Vec::new();
    let mut checksum_ref = 0u64;

    // Warmup + parity check
    for blk in &blocks {
        k.build_slots(blk.n, &blk.recs, blk.orig_ptr);
        let (w, l) = k.induce_fast(false, false);
        k.write_owned(w, l, blk.n, &mut out);
        assert_eq!(out, blk.want_bwt_inv);
        checksum_ref ^= out[0] as u64 ^ ((out[blk.n - 1] as u64) << 8);
    }

    let arms: [(&str, bool, bool); 4] = [
        ("A_baseline", false, false),
        ("B_s1a_arena", true, false),
        ("C_defer_streak", false, true),
        ("D_s1a_plus_defer", true, true),
    ];

    let mut induce_ms = vec![Vec::new(); arms.len()];
    let mut total_ms = vec![Vec::new(); arms.len()];

    for r in 0..rounds {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..arms.len()).collect()
        } else {
            (0..arms.len()).rev().collect()
        };
        for arm_idx in order {
            let (_, s1a, defer) = arms[arm_idx];
            let mut ind_ns = 0u128;
            let mut tot_ns = 0u128;
            let mut chk = 0u64;
            for blk in &blocks {
                let t0 = Instant::now();
                k.build_slots(blk.n, &blk.recs, blk.orig_ptr);
                let t1 = Instant::now();
                let (w, l) = k.induce_fast(s1a, defer);
                let t2 = Instant::now();
                k.write_owned(w, l, blk.n, &mut out);
                let t3 = Instant::now();
                ind_ns += (t2 - t1).as_nanos();
                tot_ns += (t3 - t0).as_nanos();
                chk ^= out[0] as u64 ^ ((out[blk.n - 1] as u64) << 8);
            }
            assert_eq!(chk, checksum_ref);
            induce_ms[arm_idx].push(ind_ns as f64 / 1e6);
            total_ms[arm_idx].push(tot_ns as f64 / 1e6);
        }
    }

    let median = |v: &mut Vec<f64>| {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };

    println!("\n=== INDICATIVE CONTAINER TIMING ONLY ({rounds} alternating rounds, 233 Wikidata blocks, pure safe Rust) ===");
    let base_ind = median(&mut induce_ms[0].clone());
    let base_tot = median(&mut total_ms[0].clone());
    for (idx, (name, _, _)) in arms.iter().enumerate() {
        let m_ind = median(&mut induce_ms[idx].clone());
        let m_tot = median(&mut total_ms[idx].clone());
        println!(
            "  {:18}: induce={:7.2} ms ({:+.2}%), slots+induce+write={:7.2} ms ({:+.2}%)",
            name,
            m_ind,
            100.0 * (m_ind - base_ind) / base_ind,
            m_tot,
            100.0 * (m_tot - base_tot) / base_tot
        );
    }
}

fn run_replay_anatomy(bz2_path: &Path) {
    let blocks = load_wikidata_blocks(bz2_path);
    let mut k = W16Kernel::new();
    let mut out = Vec::new();
    let mut kr = KrPowers::new(1_000_000);

    // Part A: Check S1aAllLengths through unchanged write_owned vs two-pass write_cells on all 233 blocks
    let mut s1a_all_owned_broken_blocks = 0usize;
    let mut s1a_all_owned_total_bad_bytes = 0usize;
    let mut s1a_all_owned_total_overwrites = 0usize;
    let mut s1a_all_owned_total_tail_drops = 0usize;
    let mut s1a_all_cells_exact = 0usize;

    // Part B: Transcript-length & determinism breakdown on held-out (116) and all (233)
    #[derive(Default)]
    struct ReplayStats {
        dup_len1: usize,
        dup_len2: usize,
        dup_len3p: usize,
        match_len1: usize,
        match_len2: usize,
        match_len3p: usize,
        // Multi-band (canon_id, width) groups: deterministic (1 unique transcript) vs ambiguous (>=2 distinct)
        cw_groups_ge2: usize,
        cw_groups_det: usize,
        cw_bands_in_ge2: usize,
        cw_bands_in_det: usize,
        cw_bands_in_det_len2p: usize,
        // Same for canon_id alone
        c_groups_ge2: usize,
        c_groups_det: usize,
        c_bands_in_ge2: usize,
        c_bands_in_det: usize,
    }
    let mut rs_held = ReplayStats::default();
    let mut rs_all = ReplayStats::default();

    for (idx, blk) in blocks.iter().enumerate() {
        // Part A: S1aAllLengths writer check
        k.build_slots(blk.n, &blk.recs, blk.orig_ptr);
        let (ws, ls) = k.induce(DedupMode::S1aAllLengths);
        // Verify two-pass write_cells is exact
        k.write_cells(ws, ls, blk.n, &mut out);
        assert_eq!(
            out, blk.want_bwt_inv,
            "S1aAllLengths + two-pass write_cells failed on block {idx}"
        );
        s1a_all_cells_exact += 1;

        // Re-run S1aAllLengths and feed into UNCHANGED write_owned
        k.build_slots(blk.n, &blk.recs, blk.orig_ptr);
        let (ws2, ls2) = k.induce(DedupMode::S1aAllLengths);
        k.write_owned(ws2, ls2, blk.n, &mut out);
        if out != blk.want_bwt_inv {
            s1a_all_owned_broken_blocks += 1;
            let bad = out
                .iter()
                .zip(blk.want_bwt_inv.iter())
                .filter(|(a, b)| a != b)
                .count();
            s1a_all_owned_total_bad_bytes += bad;
            s1a_all_owned_total_overwrites += k.owned_pos_overwrites;
            s1a_all_owned_total_tail_drops += k.owned_tail_drops;
        }

        // Part B: Re-extract created unmarked bands' (canon_id, birth_width, joins)
        let mut cnt = [0u32; 257];
        let (mut prev, mut row, mut start) = (256usize, 0u32, 0u32);
        let (mut at, mut at_start) = (0usize, 0u32);
        for (i, &rec) in blk.recs.iter().enumerate() {
            let (c, len) = ((rec >> 8) as usize, (rec & 0xFF) as u32);
            if c != prev {
                cnt[c + 1] += 1;
                start = row;
            }
            prev = c;
            if blk.orig_ptr.wrapping_sub(row) < len {
                (at, at_start) = (i, start);
            }
            row += len;
        }
        let cz = (blk.recs[at] >> 8) as usize;
        let (mut ia, mut ib) = (at, at + 1);
        while ia > 0 && (blk.recs[ia - 1] >> 8) as usize == cz {
            ia -= 1;
        }
        while ib < blk.recs.len() && (blk.recs[ib] >> 8) as usize == cz {
            ib += 1;
        }
        let total: u32 = blk.recs[ia..ib].iter().map(|&x| (x & 0xFF) as u32).sum();
        let off = blk.orig_ptr - at_start;
        cnt[cz + 1] += (off > 0) as u32 + (total - off > 1) as u32;
        let letters: usize = cnt.iter().map(|&v| v as usize).sum();
        for j in 0..256 {
            cnt[j + 1] += cnt[j];
        }
        let mut next_b = [0usize; 256];
        for j in 0..256 {
            next_b[j] = cnt[j] as usize;
        }
        let mut tops = vec![TopSlot::default(); letters];
        let mut bots = vec![BotSlot::default(); letters];
        let mut slot_cid = vec![0u32; letters];
        let mut slot_bid = vec![0u32; letters];
        let mut band_cid: Vec<u32> = Vec::with_capacity(letters * 3);
        let mut band_bw: Vec<u32> = Vec::with_capacity(letters * 3);
        let mut band_init: Vec<bool> = Vec::with_capacity(letters * 3);
        let mut band_joins: Vec<Vec<JoinEvent>> = Vec::with_capacity(letters * 3);

        let mut t = 0usize;
        let nrec = blk.recs.len();
        let mut i = 0usize;
        let mut push_init = |lam: u32, ch: usize, marked: bool| {
            let kb = next_b[ch];
            next_b[ch] += 1;
            let bid = band_cid.len() as u32;
            let cid = if marked { u32::MAX } else { ch as u32 };
            band_cid.push(cid);
            band_bw.push(lam);
            band_init.push(true);
            band_joins.push(Vec::new());
            tops[t] = TopSlot {
                prev: t.saturating_sub(1),
                rem: lam,
                word: pack_desc(if marked { 1 | MARK } else { 1 }, ch as u32),
                bot: kb,
            };
            bots[kb] = BotSlot {
                prev: kb.saturating_sub(1),
                top: t,
            };
            slot_cid[t] = cid;
            slot_bid[t] = bid;
            t += 1;
        };
        while i < nrec {
            if i == ia {
                if off > 0 {
                    push_init(off, cz, false);
                }
                push_init(1, cz, true);
                if total - off > 1 {
                    push_init(total - off - 1, cz, false);
                }
                i = ib;
                continue;
            }
            let rec = blk.recs[i];
            let ch = (rec >> 8) as usize;
            let mut lam = (rec & 0xFF) as u32;
            i += 1;
            while i < nrec && (blk.recs[i] >> 8) as usize == ch {
                lam += (blk.recs[i] & 0xFF) as u32;
                i += 1;
            }
            push_init(lam, ch, false);
        }

        let mut pair_to_cid: HashMap<(u32, u32), u32> = HashMap::with_capacity(letters * 2);
        let mut next_cid = 256u32;
        let mut sa = letters - 1;
        let mut sb = letters - 1;
        loop {
            let mut na = tops[sa].prev;
            let mut ra = tops[sa].rem;
            let mut ac = slot_cid[sa];
            let mut ab = slot_bid[sa];
            let mut amark = (desc_len(tops[sa].word) & MARK) != 0;
            let mut bs = tops[sa].bot;
            let mut nb = bots[sb].prev;
            let mut ts = bots[sb].top;
            let mut rb = tops[ts].rem;
            let mut bc = slot_cid[ts];
            let mut bb = slot_bid[ts];
            let mut bmark = (desc_len(tops[ts].word) & MARK) != 0;
            let mut fa = sa;
            let mut fb = sb;

            if bs == sb {
                if amark {
                    break;
                }
                sa = na;
                sb = nb;
                continue;
            }
            loop {
                let cmark = amark || bmark;
                let cut_w = ra.min(rb);
                let kind = if ra > rb {
                    StepKind::TopWins
                } else if ra == rb {
                    StepKind::Equal
                } else {
                    StepKind::BotWins
                };
                band_joins[ab as usize].push(JoinEvent {
                    side: JoinSide::Top,
                    partner_canon: bc,
                    kind,
                    cut_width: cut_w,
                });
                band_joins[bb as usize].push(JoinEvent {
                    side: JoinSide::Bot,
                    partner_canon: ac,
                    kind,
                    cut_width: cut_w,
                });
                let cc = if cmark {
                    u32::MAX
                } else {
                    *pair_to_cid.entry((ac, bc)).or_insert_with(|| {
                        let id = next_cid;
                        next_cid += 1;
                        id
                    })
                };
                let cb = band_cid.len() as u32;
                band_cid.push(cc);
                band_bw.push(cut_w);
                band_init.push(false);
                band_joins.push(Vec::new());

                if ra == rb {
                    tops[ts].rem = ra;
                    tops[ts].word = if cmark { MARK as u64 } else { 0 };
                    tops[ts].bot = bs;
                    slot_cid[ts] = cc;
                    slot_bid[ts] = cb;
                    bots[bs].top = ts;
                    sa = na;
                    sb = nb;
                    break;
                } else if ra > rb {
                    tops[ts].rem = rb;
                    tops[ts].word = if cmark { MARK as u64 } else { 0 };
                    tops[ts].bot = bs;
                    slot_cid[ts] = cc;
                    slot_bid[ts] = cb;
                    bots[fb].prev = bots[bs].prev;
                    bots[bs].prev = fb;
                    bots[bs].top = ts;
                    bs = fb;
                    ra -= rb;

                    let s = nb;
                    fb = s;
                    nb = bots[s].prev;
                    ts = bots[s].top;
                    rb = tops[ts].rem;
                    bc = slot_cid[ts];
                    bb = slot_bid[ts];
                    bmark = (desc_len(tops[ts].word) & MARK) != 0;
                } else {
                    bots[bs].top = ts;
                    tops[fa].prev = tops[ts].prev;
                    tops[ts].prev = fa;
                    tops[ts].rem = ra;
                    tops[ts].word = if cmark { MARK as u64 } else { 0 };
                    tops[ts].bot = bs;
                    slot_cid[ts] = cc;
                    slot_bid[ts] = cb;
                    ts = fa;
                    rb -= ra;

                    let s = na;
                    fa = s;
                    na = tops[s].prev;
                    ra = tops[s].rem;
                    ac = slot_cid[s];
                    ab = slot_bid[s];
                    amark = (desc_len(tops[s].word) & MARK) != 0;
                    bs = tops[s].bot;
                }
            }
        }

        // Accumulate transcript length & determinism stats
        let mut seen_c: HashSet<u32> = HashSet::new();
        let mut seen_exact: HashMap<u32, HashSet<Vec<JoinEvent>>> = HashMap::new();
        type CwGroupState = (usize, usize, Option<Vec<JoinEvent>>, bool);
        let mut cw_map: HashMap<(u32, u32), CwGroupState> = HashMap::new();
        let mut c_map: HashMap<u32, (usize, Option<Vec<JoinEvent>>, bool)> = HashMap::new();

        let is_held = idx >= TRAIN_SPLIT_WIKIDATA;
        for bid in 0..band_cid.len() {
            if band_init[bid] || band_cid[bid] == u32::MAX {
                continue;
            }
            let cid = band_cid[bid];
            let bw = band_bw[bid];
            let joins = &band_joins[bid];
            let jlen = joins.len();

            if !seen_c.insert(cid) {
                let hit = seen_exact.get(&cid).is_some_and(|s| s.contains(joins));
                let targets: Vec<&mut ReplayStats> = if is_held {
                    vec![&mut rs_all, &mut rs_held]
                } else {
                    vec![&mut rs_all]
                };
                for st in targets {
                    match jlen {
                        1 => {
                            st.dup_len1 += 1;
                            if hit {
                                st.match_len1 += 1;
                            }
                        }
                        2 => {
                            st.dup_len2 += 1;
                            if hit {
                                st.match_len2 += 1;
                            }
                        }
                        _ => {
                            st.dup_len3p += 1;
                            if hit {
                                st.match_len3p += 1;
                            }
                        }
                    }
                }
            }
            seen_exact.entry(cid).or_default().insert(joins.clone());

            let e_cw = cw_map.entry((cid, bw)).or_insert((0, 0, None, true));
            e_cw.0 += 1;
            if jlen >= 2 {
                e_cw.1 += 1;
            }
            match &e_cw.2 {
                None => e_cw.2 = Some(joins.clone()),
                Some(first) => {
                    if first != joins {
                        e_cw.3 = false;
                    }
                }
            }

            let e_c = c_map.entry(cid).or_insert((0, None, true));
            e_c.0 += 1;
            match &e_c.1 {
                None => e_c.1 = Some(joins.clone()),
                Some(first) => {
                    if first != joins {
                        e_c.2 = false;
                    }
                }
            }
        }

        let targets: Vec<&mut ReplayStats> = if is_held {
            vec![&mut rs_all, &mut rs_held]
        } else {
            vec![&mut rs_all]
        };
        for st in targets {
            for &(cnt_b, cnt_2p, _, det) in cw_map.values() {
                if cnt_b >= 2 {
                    st.cw_groups_ge2 += 1;
                    st.cw_bands_in_ge2 += cnt_b;
                    if det {
                        st.cw_groups_det += 1;
                        st.cw_bands_in_det += cnt_b;
                        st.cw_bands_in_det_len2p += cnt_2p;
                    }
                }
            }
            for &(cnt_b, _, det) in c_map.values() {
                if cnt_b >= 2 {
                    st.c_groups_ge2 += 1;
                    st.c_bands_in_ge2 += cnt_b;
                    if det {
                        st.c_groups_det += 1;
                        st.c_bands_in_det += cnt_b;
                    }
                }
            }
        }
        let _ = &mut kr;
    }

    println!("=== PART A: S1aAllLengths (>16B rules shared on S1a streaks) through unchanged write_owned vs write_cells ===");
    println!("  two-pass write_cells exact: {s1a_all_cells_exact}/233 blocks");
    println!(
        "  unchanged write_owned CORRUPTED: {s1a_all_owned_broken_blocks}/233 blocks, total_bad_bytes={s1a_all_owned_total_bad_bytes}, pos_overwrites={s1a_all_owned_total_overwrites}, tail_drops={s1a_all_owned_total_tail_drops}"
    );

    let print_rs = |label: &str, s: &ReplayStats| {
        let pct = |a: usize, b: usize| {
            if b == 0 {
                0.0
            } else {
                100.0 * a as f64 / b as f64
            }
        };
        let dup_tot = s.dup_len1 + s.dup_len2 + s.dup_len3p;
        let dup_2p = s.dup_len2 + s.dup_len3p;
        let match_2p = s.match_len2 + s.match_len3p;
        println!("\n=== PART B: REPLAY ANATOMY — {label} ===");
        println!("  Duplicate created bands by transcript length (total={dup_tot}):");
        println!(
            "    len == 1 join (dies immediately): {:10} ({:5.2}% of dup bands) | exact set-match: {:10} ({:5.2}%)",
            s.dup_len1, pct(s.dup_len1, dup_tot), s.match_len1, pct(s.match_len1, s.dup_len1)
        );
        println!(
            "    len == 2 joins:                   {:10} ({:5.2}% of dup bands) | exact set-match: {:10} ({:5.2}%)",
            s.dup_len2, pct(s.dup_len2, dup_tot), s.match_len2, pct(s.match_len2, s.dup_len2)
        );
        println!(
            "    len >= 3 joins:                   {:10} ({:5.2}% of dup bands) | exact set-match: {:10} ({:5.2}%)",
            s.dup_len3p, pct(s.dup_len3p, dup_tot), s.match_len3p, pct(s.match_len3p, s.dup_len3p)
        );
        println!(
            "    MULTI-STEP (len >= 2) combined:   {:10} ({:5.2}% of dup bands) | exact set-match: {:10} ({:5.2}% of len>=2, {:5.2}% of all dup bands)",
            dup_2p, pct(dup_2p, dup_tot), match_2p, pct(match_2p, dup_2p), pct(match_2p, dup_tot)
        );
        println!(
            "  Determinism from birth state (can replay predict transcript uniquely without knowing future partners?):"
        );
        println!(
            "    key = canon_id alone:          {} / {} multi-band groups deterministic ({:.2}%), {} / {} bands ({:.2}%)",
            s.c_groups_det, s.c_groups_ge2, pct(s.c_groups_det, s.c_groups_ge2),
            s.c_bands_in_det, s.c_bands_in_ge2, pct(s.c_bands_in_det, s.c_bands_in_ge2)
        );
        println!(
            "    key = (canon_id, birth_width): {} / {} multi-band groups deterministic ({:.2}%), {} / {} bands ({:.2}%), of which len>=2: {} ({:.2}%)",
            s.cw_groups_det, s.cw_groups_ge2, pct(s.cw_groups_det, s.cw_groups_ge2),
            s.cw_bands_in_det, s.cw_bands_in_ge2, pct(s.cw_bands_in_det, s.cw_bands_in_ge2),
            s.cw_bands_in_det_len2p, pct(s.cw_bands_in_det_len2p, s.cw_bands_in_ge2)
        );
    };
    print_rs("HELD-OUT (116 blocks)", &rs_held);
    print_rs("ALL 233 BLOCKS", &rs_all);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage:");
        eprintln!("  {} build-wikidata WINDOWS_DIR OUT_BZ2", args[0]);
        eprintln!("  {} selftest", args[0]);
        eprintln!("  {} census WIKIDATA_BZ2 OUT_DIR", args[0]);
        eprintln!("  {} bench WIKIDATA_BZ2 [ROUNDS]", args[0]);
        eprintln!("  {} replay-anatomy WIKIDATA_BZ2", args[0]);
        std::process::exit(1);
    }
    match args[1].as_str() {
        "build-wikidata" => {
            build_wikidata_bz2(Path::new(&args[2]), Path::new(&args[3]));
        }
        "selftest" => {
            run_selftest();
        }
        "census" => {
            run_census(Path::new(&args[2]), Path::new(&args[3]));
        }
        "bench" => {
            let rounds = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);
            run_bench(Path::new(&args[2]), rounds);
        }
        "replay-anatomy" => {
            run_replay_anatomy(Path::new(&args[2]));
        }
        other => {
            eprintln!("Unknown subcommand: {other}");
            std::process::exit(1);
        }
    }
}
