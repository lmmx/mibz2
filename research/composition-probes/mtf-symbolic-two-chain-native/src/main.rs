//! Native two-chain symbolic MTF/RLE2 probe (research/composition-probes/
//! mtf-symbolic-two-chain-native/PROTOCOL.md). One thread, three arms over every block of a
//! file, symbols collected once by the shipped scanner:
//!
//! - `ship`: `mtf::mtf` as shipped;
//! - `one`: one chain of the probe kernel (16-byte list head in a `u128`, the rest in memory);
//! - `two`: two chains of the same kernel interleaved symbol by symbol, the second on slot ids
//!   from the first symbol whose predecessor is a literal past half way, then its bytes and
//!   counts renamed through the first chain's final list. Planning and fix-up are timed in.
//!
//! ```text
//! mtf_two_chain_probe FILE.bz2 [ROUNDS] [OUT.json]
//! ```
//! No `unsafe`: every index is checked.

use std::time::Instant;

use mibz2::block::Symbols;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};

/// One chain's list (v2): bytes 0..8 in `head` (byte 0 the front), 8..256 in `tail[8..]`
/// (v1, at f915fc8bb9, kept 16 bytes in a `u128`)
struct List {
    head: u64,
    tail: [u8; 256],
}

impl List {
    fn identity() -> Self {
        let mut tail = [0u8; 256];
        for (i, t) in tail.iter_mut().enumerate() {
            *t = i as u8;
        }
        let mut head = 0u64;
        for i in 0..8u32 {
            head |= (i as u64) << (8 * i);
        }
        List { head, tail }
    }

    #[inline(always)]
    fn front(&self) -> u8 {
        self.head as u8
    }

    /// move index `nn` to the front, returning its byte
    #[inline(always)]
    fn take(&mut self, nn: usize) -> u8 {
        if nn < 8 {
            let sh = 8 * nn as u32;
            let v = (self.head >> sh) as u8;
            let low = (1u64 << sh) - 1;
            let hi = ((!0u64) << sh) << 8;
            self.head = (self.head & hi) | ((self.head & low) << 8) | v as u64;
            v
        } else {
            let v = self.tail[nn];
            self.tail.copy_within(8..nn, 9);
            self.tail[8] = (self.head >> 56) as u8;
            self.head = (self.head << 8) | v as u64;
            v
        }
    }

    fn bytes(&self) -> [u8; 256] {
        let mut out = self.tail;
        for (i, o) in out.iter_mut().enumerate().take(8) {
            *o = (self.head >> (8 * i)) as u8;
        }
        out
    }
}

/// One chain's cursor: symbols `[i, end)`, output written from `p` in its own slice
struct Chain {
    list: List,
    i: usize,
    end: usize,
    p: usize,
    run: u32,
    weight: u32,
    done: bool,
    /// deferred runs (output offset, length, slot), the symbolic chain's only
    runs: Vec<(u32, u32, u8)>,
}

impl Chain {
    fn new(i: usize, end: usize) -> Self {
        Chain {
            list: List::identity(),
            i,
            end,
            p: 0,
            run: 0,
            weight: 1,
            done: i >= end,
            runs: Vec::new(),
        }
    }

    #[inline(always)]
    fn flush<const DEFER: bool>(
        &mut self,
        map: &[u8; 256],
        out: &mut [u8],
        counts: &mut [u32; 256],
    ) {
        let c = map[self.list.front() as usize];
        let r = self.run as usize;
        if DEFER {
            self.runs.push((self.p as u32, self.run, c));
        } else {
            out[self.p..self.p + r].fill(c);
        }
        counts[c as usize] += self.run;
        self.p += r;
    }

    /// one symbol; `map` names a list byte's output byte (identity for a symbolic chain)
    #[inline(always)]
    fn step<const DEFER: bool>(
        &mut self,
        syms: &[u16],
        eob: u16,
        map: &[u8; 256],
        out: &mut [u8],
        counts: &mut [u32; 256],
    ) {
        let s = syms[self.i];
        self.i += 1;
        if s <= 1 {
            self.run += (s as u32 + 1) * self.weight;
            self.weight <<= 1;
        } else {
            if self.run != 0 {
                self.flush::<DEFER>(map, out, counts);
                self.run = 0;
                self.weight = 1;
            }
            if s == eob {
                self.done = true;
                return;
            }
            let v = self.list.take((s - 1) as usize);
            let c = map[v as usize];
            out[self.p] = c;
            counts[c as usize] += 1;
            self.p += 1;
        }
        if self.i >= self.end {
            // a chain ending on a run flushes it (the first chain never does: it ends on a
            // literal by the split rule)
            if self.run != 0 {
                self.flush::<DEFER>(map, out, counts);
                self.run = 0;
            }
            self.done = true;
        }
    }
}

const IDENT: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = i as u8;
        i += 1;
    }
    t
};

/// output length of syms[a..b] (literals 1, runs by weight; EOB ends)
fn plan(syms: &[u16], eob: u16) -> (usize, usize) {
    // returns (split index h, first chunk's output length), and the total is computed by the
    // caller's second call
    let len = syms.len();
    let h0 = len / 2;
    let mut h = h0.max(1);
    while h < len && (syms[h - 1] < 2 || syms[h - 1] == eob) {
        h += 1;
    }
    (h, out_len(&syms[..h.min(len)], eob))
}

fn out_len(syms: &[u16], eob: u16) -> usize {
    let (mut n, mut run, mut weight) = (0usize, 0usize, 1usize);
    for &s in syms {
        if s <= 1 {
            run += (s as usize + 1) * weight;
            weight <<= 1;
        } else {
            n += run;
            run = 0;
            weight = 1;
            if s == eob {
                return n;
            }
            n += 1;
        }
    }
    n + run
}

fn one(b: &Symbols, ll: &mut Vec<u8>, counts: &mut [u32; 256]) -> usize {
    let syms = &b.syms[..];
    *counts = [0; 256];
    let total = out_len(syms, b.eob);
    ll.clear();
    ll.resize(total, 0);
    let mut a = Chain::new(0, syms.len());
    while !a.done {
        a.step::<false>(syms, b.eob, &b.seq_to_unseq, ll, counts);
    }
    a.p
}

fn two<const INTERLEAVE: bool>(
    b: &Symbols,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    fallbacks: &mut usize,
) -> usize {
    let syms = &b.syms[..];
    *counts = [0; 256];
    let (h, len_a) = plan(syms, b.eob);
    let total = len_a + out_len(&syms[h.min(syms.len())..], b.eob);
    ll.clear();
    ll.resize(total, 0);
    if h >= syms.len() {
        *fallbacks += 1;
        let mut a = Chain::new(0, syms.len());
        while !a.done {
            a.step::<false>(syms, b.eob, &b.seq_to_unseq, ll, counts);
        }
        return a.p;
    }
    let (out_a, out_b) = ll.split_at_mut(len_a);
    let mut counts_b = [0u32; 256];
    let mut a = Chain::new(0, h);
    let mut c = Chain::new(h, syms.len());
    // interleaved: both chains while both run, then the longer one alone
    while INTERLEAVE && !a.done && !c.done {
        a.step::<false>(syms, b.eob, &b.seq_to_unseq, out_a, counts);
        c.step::<true>(syms, b.eob, &IDENT, out_b, &mut counts_b);
    }
    while !a.done {
        a.step::<false>(syms, b.eob, &b.seq_to_unseq, out_a, counts);
    }
    while !c.done {
        c.step::<true>(syms, b.eob, &IDENT, out_b, &mut counts_b);
    }
    // the rename: slot -> the first chain's final list -> the block's byte
    let fin = a.list.bytes();
    let mut map = [0u8; 256];
    for (m, &f) in map.iter_mut().zip(fin.iter()) {
        *m = b.seq_to_unseq[f as usize];
    }
    // literals between deferred runs renamed in place; each run filled with its renamed slot
    let mut at = 0usize;
    for &(off, len, slot) in &c.runs {
        let off = off as usize;
        for x in out_b[at..off].iter_mut() {
            *x = map[*x as usize];
        }
        let e = off + len as usize;
        out_b[off..e].fill(map[slot as usize]);
        at = e;
    }
    for x in out_b[at..c.p].iter_mut() {
        *x = map[*x as usize];
    }
    for (s, &n) in counts_b.iter().enumerate() {
        counts[map[s] as usize] += n;
    }
    a.p + c.p
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).expect("read");
    let rounds: usize = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(15);
    let k = Kernels::detect();

    let mut blocks = Vec::new();
    let mut sc = Scanner::new(SliceSource(&data));
    while let Event::Block { symbols, .. } = sc.next(Vec::new()).expect("scan") {
        blocks.push(symbols);
    }
    let nsyms: usize = blocks.iter().map(|b| b.syms.len()).sum();

    // exactness, and the census of the split
    let (mut ll0, mut ll1, mut c0, mut c1) = (Vec::new(), Vec::new(), [0u32; 256], [0u32; 256]);
    let mut fallbacks = 0usize;
    let mut out_bytes = 0usize;
    let mut chunk_b_bytes = 0usize;
    let mut chunk_b_syms = 0usize;
    let mut exact = 0usize;
    let (mut lit, mut lt8, mut lt16, mut lt32) = (0usize, 0usize, 0usize, 0usize);
    for b in &blocks {
        for &s in &b.syms {
            if s >= 2 && s != b.eob {
                let nn = (s - 1) as usize;
                lit += 1;
                lt8 += (nn < 8) as usize;
                lt16 += (nn < 16) as usize;
                lt32 += (nn < 32) as usize;
            }
        }
    }
    println!(
        "literal indices {} share <8 {:.4} <16 {:.4} <32 {:.4}",
        lit,
        lt8 as f64 / lit as f64,
        lt16 as f64 / lit as f64,
        lt32 as f64 / lit as f64
    );
    for b in &blocks {
        let n0 = mtf::mtf(b, &mut ll0, &mut c0, k).expect("ship");
        let n1 = one(b, &mut ll1, &mut c1);
        assert!(n0 == n1 && ll0 == ll1 && c0 == c1, "one differs");
        let n2 = two::<true>(b, &mut ll1, &mut c1, &mut fallbacks);
        assert!(n0 == n2 && ll0 == ll1 && c0 == c1, "two differs");
        let n3 = two::<false>(b, &mut ll1, &mut c1, &mut 0);
        assert!(n0 == n3 && ll0 == ll1 && c0 == c1, "two-seq differs");
        let (h, la) = plan(&b.syms, b.eob);
        out_bytes += n0;
        chunk_b_bytes += n0 - la;
        chunk_b_syms += b.syms.len() - h.min(b.syms.len());
        exact += 1;
    }

    let names = ["ship", "one", "two", "twoseq"];
    let mut t = vec![Vec::new(); 4];
    let mut fb = 0usize;
    for r in 0..rounds {
        for a in 0..4 {
            let arm = (a + r) % 4;
            let mut sum = 0.0;
            for b in &blocks {
                let st = Instant::now();
                let n = match arm {
                    0 => mtf::mtf(b, &mut ll0, &mut c0, k).unwrap(),
                    1 => one(b, &mut ll0, &mut c0),
                    2 => two::<true>(b, &mut ll0, &mut c0, &mut fb),
                    _ => two::<false>(b, &mut ll0, &mut c0, &mut 0),
                };
                sum += st.elapsed().as_secs_f64();
                std::hint::black_box((n, &ll0, &c0));
            }
            t[arm].push(sum * 1e3);
        }
    }
    let mins: Vec<f64> = t
        .iter()
        .map(|v| v.iter().cloned().fold(f64::MAX, f64::min))
        .collect();
    let meds: Vec<f64> = t.iter_mut().map(|v| median(v)).collect();
    println!(
        "blocks {} symbols {} out {} exact {} fallbacks {} chunk2 bytes {:.3} syms {:.3}",
        blocks.len(),
        nsyms,
        out_bytes,
        exact,
        fallbacks,
        chunk_b_bytes as f64 / out_bytes as f64,
        chunk_b_syms as f64 / nsyms as f64
    );
    for i in 0..4 {
        println!(
            "{:5} median {:9.3} ms  min {:9.3} ms",
            names[i], meds[i], mins[i]
        );
    }
    println!(
        "two/one median {:.4}  two/ship median {:.4}  one/ship median {:.4}",
        meds[2] / meds[1],
        meds[2] / meds[0],
        meds[1] / meds[0]
    );
    println!(
        "twoseq/one median {:.4}  two/twoseq median {:.4}",
        meds[3] / meds[1],
        meds[2] / meds[3]
    );
    if let Some(path) = args.get(3) {
        let rows: Vec<String> = (0..4)
            .map(|i| {
                format!(
                    "\"{}\": {{\"median_ms\": {:.4}, \"min_ms\": {:.4}, \"rounds_ms\": [{}]}}",
                    names[i],
                    meds[i],
                    mins[i],
                    t[i].iter()
                        .map(|x| format!("{x:.4}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })
            .collect();
        let json = format!(
            "{{\"file\": \"{}\", \"blocks\": {}, \"symbols\": {}, \"out_bytes\": {}, \"exact_blocks\": {}, \"fallbacks\": {}, \"chunk2_byte_share\": {:.5}, \"chunk2_sym_share\": {:.5}, \"rounds\": {}, \"avx2\": {}, \"version\": \"v2\", \"literal_indices\": {}, \"share_lt8\": {:.5}, \"share_lt16\": {:.5}, \"share_lt32\": {:.5}, {}}}\n",
            args[1],
            blocks.len(),
            nsyms,
            out_bytes,
            exact,
            fallbacks,
            chunk_b_bytes as f64 / out_bytes as f64,
            chunk_b_syms as f64 / nsyms as f64,
            rounds,
            k.avx2(),
            lit,
            lt8 as f64 / lit as f64,
            lt16 as f64 / lit as f64,
            lt32 as f64 / lit as f64,
            rows.join(", ")
        );
        std::fs::write(path, json).unwrap();
    }
}
