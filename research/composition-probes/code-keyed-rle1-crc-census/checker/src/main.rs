//! Checker and census for `decoder-composition--code-keyed-rle1-crc-census`
//! (INVESTIGATION.md, frozen protocol). Exact counts; zero timing.
//!
//!   census validate KCENSUS.tsv          V1-V3 on all 233 Open blocks
//!   census fit                           train: grid search, writes data/fit.tsv
//!   census judge F L                     held-out, once, with the committed fitted rule
//!   census paid F L                      arm P1: the CRC half executed on held-out
#![deny(unsafe_code)] // one research-only PCLMUL module (arm P1), allowed below
#![allow(clippy::needless_range_loop)]

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::HashMap;

const CORPUS: &str = "corpora/wikidata.bz2";
const SHA_WIKI: &str = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915";
const TRAIN: usize = 117;
const LIMIT: usize = 16;
// frozen cost model (INVESTIGATION.md)
const RLE_MS: f64 = 42.0;
const CRC_MS: f64 = 61.8;
const DECODED: f64 = 209_700_196.0;
const SUMMARY_BYTES: f64 = 8.0;
const CB_NS_PER_B: f64 = 2.0;
const CB_NS_FIXED: f64 = 10.0;
const F_GRID: &[u32] = &[2, 3, 4, 6, 8, 12, 16, 24, 32, 64];
const L_GRID: &[u32] = &[2, 3, 4, 6, 8, 12, 16, 24, 32];

#[derive(Clone, Copy)]
struct Scenario {
    name: &'static str,
    cu: f64,
    cx: f64,
}
const SCEN: [Scenario; 3] = [
    Scenario { name: "optimistic", cu: 1.0, cx: 0.0 },
    Scenario { name: "central", cu: 3.0, cx: 0.1 },
    Scenario { name: "pessimistic", cu: 8.7, cx: 0.1 },
];

fn sha256_hex(data: &[u8]) -> String {
    const K_FIPS: [u32; 64] = [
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
                .wrapping_add(K_FIPS[i])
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
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

struct RawBlock {
    l: Vec<u8>,
    p: usize,
    crc: u32,
}

/// Every block's L; the Open-admitted ones (in stream order) and the corpus's pre-RLE1 bytes
fn load() -> (Vec<RawBlock>, u64) {
    let data = std::fs::read(CORPUS).expect("read corpus (run bench/corpus.sh)");
    assert_eq!(sha256_hex(&data), SHA_WIKI, "corpus SHA-256");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut syms, mut ll, mut counts) = (Vec::new(), Vec::new(), [0u32; 256]);
    let (mut open, mut pre) = (Vec::new(), 0u64);
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).expect("scan") {
        mtf::mtf(&b, &mut ll, &mut counts, k).expect("mtf");
        let n = ll.len();
        pre += n as u64;
        let (p, crc) = (b.orig_ptr as usize, b.crc);
        syms = b.syms;
        if n < 1024 {
            continue;
        }
        let r = 1 + (1..n).filter(|&i| ll[i] != ll[i - 1]).count();
        if r * 64 >= n && r * 100 < 21 * n {
            open.push(RawBlock { l: ll.clone(), p, crc });
        }
    }
    assert_eq!(open.len(), 233, "233 Open-admitted blocks");
    (open, pre)
}

// ---------------------------------------------------------------- CRC algebra (reference)
const POLY: u32 = 0x04C1_1DB7;
fn mulmod(a: u32, b: u32) -> u32 {
    let mut r: u32 = 0;
    for i in (0..32).rev() {
        r = if r & 0x8000_0000 != 0 { (r << 1) ^ POLY } else { r << 1 };
        if (b >> i) & 1 != 0 {
            r ^= a;
        }
    }
    r
}
fn t0() -> [u32; 256] {
    let mut t = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i << 24;
        for _ in 0..8 {
            c = if c & 0x8000_0000 != 0 { (c << 1) ^ POLY } else { c << 1 };
        }
        t[i as usize] = c;
    }
    t
}
/// pure remainder R(X): register from 0, no init or xorout
fn rem(t: &[u32; 256], data: &[u8]) -> u32 {
    data.iter().fold(0u32, |s, &b| (s << 8) ^ t[((s >> 24) as u8 ^ b) as usize])
}
fn xpow8(mut n: u64, x2n: &[u32; 64]) -> u32 {
    let (mut r, mut k) = (1u32, 3usize);
    while n != 0 {
        if n & 1 != 0 {
            r = mulmod(r, x2n[k & 31]);
        }
        n >>= 1;
        k += 1;
    }
    r
}
fn x2n_table() -> [u32; 64] {
    let mut x = [0u32; 64];
    x[0] = 2;
    for i in 1..64 {
        x[i] = mulmod(x[i - 1], x[i - 1]);
    }
    x
}
fn finalise(r: u32, n: u64, x2n: &[u32; 64]) -> u32 {
    mulmod(0xFFFF_FFFF, xpow8(n, x2n)) ^ r ^ 0xFFFF_FFFF
}

// ---------------------------------------------------------------- RLE1 transducer
/// state (c, k): k = 0 FRESH; 1..3 literals equal to c; 4 EXPECT a count
type St = (u8, u8);
const FRESH: St = (0, 0);
fn feed(mut st: St, data: &[u8], out: &mut Vec<u8>) -> St {
    for &b in data {
        let (c, k) = st;
        if k == 4 {
            out.extend(std::iter::repeat_n(c, b as usize));
            st = (0, 0);
        } else if k != 0 && b == c {
            out.push(b);
            st = (c, k + 1);
        } else {
            out.push(b);
            st = (b, 1);
        }
    }
    st
}

// ---------------------------------------------------------------- one block
#[derive(Clone, Copy, Default)]
struct Band {
    f: u32,
    len: u32,
    app: u32,      // applicable visits (entry state gives FRESH's output and exit)
    e_app: u64,    // expanded bytes over applicable visits
    e_all: u64,    // expanded bytes over all visits
}

struct BlockOut {
    n: usize,
    m: usize,
    longest: usize,
    word_bands: usize,
    bands: Vec<Band>,
    /// band id of each visit, in text order
    seq: Vec<u32>,
    /// word of each band (for the spelling-keyed bound): (start, end) in `text`
    word_at: Vec<(u32, u32)>,
    text: Vec<u8>,
    out_len: u64,
    /// (arm P1) per visit: applicable, output start and length; per band: its FRESH output
    vis_app: Vec<bool>,
    vis_out: Vec<(u32, u32)>,
    fresh_out: Vec<Vec<u8>>,
    un: Vec<u8>,
    crc: u32,
}

fn analyse(b: &RawBlock, t: &[u32; 256], x2n: &[u32; 64]) -> BlockOut {
    let (l, n, p) = (&b.l, b.l.len(), b.p);
    // LF
    let mut cnt = [0usize; 256];
    for &c in l {
        cnt[c as usize] += 1;
    }
    let mut first = [0usize; 256];
    let mut acc = 0;
    for c in 0..256 {
        first[c] = acc;
        acc += cnt[c];
    }
    let mut occ = first;
    let mut lf = vec![0u32; n];
    for i in 0..n {
        let c = l[i] as usize;
        lf[i] = occ[c] as u32;
        occ[c] += 1;
    }
    // retained rows (open::split at LIMIT)
    let mut ret = vec![false; n];
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && l[j] == l[i] {
            j += 1;
        }
        if j - i <= LIMIT {
            ret[i..j].fill(true);
        } else if (i..j).contains(&p) {
            ret[p] = true;
        }
        i = j;
    }
    let m = ret.iter().filter(|&&x| x).count();
    // text positions: T[pos[y]] = L[y], walking LF back from the marked row
    let mut pos = vec![0u32; n];
    let mut text = vec![0u8; n];
    let mut y = p;
    for k in 0..n {
        pos[y] = (n - 1 - k) as u32;
        text[n - 1 - k] = l[y];
        y = lf[y] as usize;
    }
    assert_eq!(y, p, "LF is one cycle through the marked row");
    // bands: retained rows by LF image; neighbours joined when their walks stay adjacent
    let mut by_lf: Vec<u32> = (0..n as u32).filter(|&s| ret[s as usize]).collect();
    by_lf.sort_unstable_by_key(|&s| lf[s as usize]);
    let mut band_of = vec![u32::MAX; n];
    let mut bands: Vec<Band> = Vec::new();
    let mut word_at = Vec::new();
    let height = |s: usize| -> usize {
        let mut y = lf[s] as usize;
        let mut h = 0;
        while !ret[y] {
            h += 1;
            y = lf[y] as usize;
        }
        h
    };
    for idx in 0..by_lf.len() {
        let s = by_lf[idx] as usize;
        let join = idx > 0 && {
            let s0 = by_lf[idx - 1] as usize;
            l[s0] == l[s] && lf[s] == lf[s0] + 1 && {
                let (mut a, mut c) = (lf[s0] as usize, lf[s] as usize);
                loop {
                    match (ret[a], ret[c]) {
                        (true, true) => break true,
                        (false, false) if l[a] == l[c] => {
                            a = lf[a] as usize;
                            c = lf[c] as usize;
                        }
                        _ => break false,
                    }
                }
            }
        };
        if !join {
            let h = height(s);
            let end = pos[s] as usize + 1;
            word_at.push(((end - h - 1) as u32, end as u32));
            bands.push(Band { len: (h + 1) as u32, ..Band::default() });
        }
        let id = bands.len() - 1;
        bands[id].f += 1;
        band_of[s] = id as u32;
    }
    let longest = bands.iter().map(|b| b.len as usize).max().unwrap_or(0);
    let word_bands = bands.iter().filter(|b| b.len > 1).count();
    // visits in text order; V1 (words tile the text) and V3 (transducer and CRC summaries)
    let mut seq_rows: Vec<u32> = (0..n as u32).filter(|&s| ret[s as usize]).collect();
    seq_rows.sort_unstable_by_key(|&s| pos[s as usize]);
    let mut seq = Vec::with_capacity(m);
    let mut fresh: Vec<Option<(Vec<u8>, St, u32)>> = vec![None; bands.len()];
    let (mut st, mut chain, mut prev_end) = (FRESH, 0u32, 0usize);
    let mut out_all = Vec::with_capacity(n + n / 4);
    let mut tmp = Vec::new();
    let (mut vis_app, mut vis_out) = (Vec::with_capacity(m), Vec::with_capacity(m));
    for &s in &seq_rows {
        let id = band_of[s as usize] as usize;
        let end = pos[s as usize] as usize + 1;
        let word = &text[prev_end..end];
        let (ws, we) = word_at[id];
        assert_eq!(word, &text[ws as usize..we as usize], "V1: a band's rows spell one word");
        prev_end = end;
        let fr = fresh[id].get_or_insert_with(|| {
            let mut o = Vec::new();
            let x = feed(FRESH, word, &mut o);
            let r = rem(t, &o);
            (o, x, r)
        });
        tmp.clear();
        let st2 = feed(st, word, &mut tmp);
        let bd = &mut bands[id];
        bd.e_all += tmp.len() as u64;
        let app = tmp == fr.0 && st2 == fr.1;
        vis_app.push(app);
        vis_out.push((out_all.len() as u32, tmp.len() as u32));
        if app {
            bd.app += 1;
            bd.e_app += tmp.len() as u64;
            // V3: the summary composes into the chain
            chain = mulmod(chain, xpow8(fr.0.len() as u64, x2n)) ^ fr.2;
        } else {
            chain = mulmod(chain, xpow8(tmp.len() as u64, x2n)) ^ rem(t, &tmp);
        }
        out_all.extend_from_slice(&tmp);
        st = st2;
        seq.push(id as u32);
    }
    assert_eq!(prev_end, n, "V1: words tile the text");
    // V1: inverse BWT -> RLE1 -> CRC equals the stored block CRC
    let mut un = Vec::new();
    mibz2::rle::unrle_scalar(&text, &mut un, 0).expect("V1: RLE1");
    assert_eq!(un, out_all, "V3: transducer equals production RLE1");
    assert_eq!(mibz2::crc::crc32(&un, Kernels::detect()), b.crc, "V1: block CRC");
    assert_eq!(finalise(chain, un.len() as u64, x2n), b.crc, "V3: summary chain CRC");
    let fresh_out = fresh.into_iter().map(|f| f.map(|x| x.0).unwrap_or_default()).collect();
    let out_len = un.len() as u64;
    BlockOut {
        n, m, longest, word_bands, bands, seq, word_at, text, out_len,
        vis_app, vis_out, fresh_out, un, crc: b.crc,
    }
}

// ---------------------------------------------------------------- pricing
struct Cost {
    cr: f64,
    cc: f64,
}
impl Cost {
    fn inline(&self, len: u64, e: u64) -> f64 {
        self.cr * len as f64 + self.cc * e as f64
    }
}

/// net ns saved on one block when selecting bands where `sel` is true
fn net(o: &BlockOut, sel: &[bool], c: &Cost, sc: Scenario) -> (f64, usize) {
    let mut s = 0.0;
    let mut chosen = 0;
    for (b, &on) in o.bands.iter().zip(sel) {
        if !on {
            continue;
        }
        chosen += 1;
        s += c.inline(b.len as u64 * b.app as u64, b.e_app)
            - b.app as f64 * (sc.cu + SUMMARY_BYTES * sc.cx)
            - (CB_NS_PER_B * b.len as f64 + CB_NS_FIXED);
    }
    if chosen > 0 {
        // one combine per maximal stretch of non-summarised visits
        let mut gaps = 0u64;
        let mut in_gap = false;
        for &id in &o.seq {
            let b = &o.bands[id as usize];
            let summ = sel[id as usize] && b.app > 0;
            if !summ && !in_gap {
                gaps += 1;
            }
            in_gap = !summ;
        }
        s -= gaps as f64 * sc.cu;
    }
    (s, chosen)
}

fn w_bulk(o: &BlockOut, c: &Cost) -> f64 {
    c.inline(o.n as u64, o.out_len)
}

fn rule(o: &BlockOut, f: u32, l: u32) -> Vec<bool> {
    o.bands.iter().map(|b| b.len > 1 && b.f >= f && b.len >= l).collect()
}

fn oracle(o: &BlockOut, c: &Cost, sc: Scenario) -> Vec<bool> {
    o.bands
        .iter()
        .map(|b| {
            b.len > 1
                && c.inline(b.len as u64 * b.app as u64, b.e_app)
                    - b.app as f64 * (sc.cu + SUMMARY_BYTES * sc.cx)
                    - (CB_NS_PER_B * b.len as f64 + CB_NS_FIXED)
                    > 0.0
        })
        .collect()
}

/// bands with equal words merged per block (an upper bound on code-keyed reuse)
fn spelling_keyed(o: &BlockOut) -> BlockOut {
    let mut map: HashMap<&[u8], u32> = HashMap::new();
    let mut bands: Vec<Band> = Vec::new();
    let mut word_at = Vec::new();
    let mut remap = vec![0u32; o.bands.len()];
    for (id, b) in o.bands.iter().enumerate() {
        let (s, e) = o.word_at[id];
        let w = &o.text[s as usize..e as usize];
        let k = *map.entry(w).or_insert_with(|| {
            bands.push(Band { len: b.len, ..Band::default() });
            word_at.push((s, e));
            (bands.len() - 1) as u32
        });
        let t = &mut bands[k as usize];
        t.f += b.f;
        t.app += b.app;
        t.e_app += b.e_app;
        t.e_all += b.e_all;
        remap[id] = k;
    }
    BlockOut {
        n: o.n,
        m: o.m,
        longest: o.longest,
        word_bands: bands.iter().filter(|b| b.len > 1).count(),
        seq: o.seq.iter().map(|&i| remap[i as usize]).collect(),
        bands,
        word_at,
        text: Vec::new(),
        out_len: o.out_len,
        vis_app: Vec::new(),
        vis_out: Vec::new(),
        fresh_out: Vec::new(),
        un: Vec::new(),
        crc: o.crc,
    }
}

fn analyse_all(blocks: &[RawBlock]) -> Vec<BlockOut> {
    let (t, x2n) = (t0(), x2n_table());
    let threads = std::thread::available_parallelism().map(|v| v.get()).unwrap_or(2);
    let chunk = blocks.len().div_ceil(threads);
    std::thread::scope(|s| {
        let hs: Vec<_> = blocks
            .chunks(chunk)
            .map(|c| s.spawn(|| c.iter().map(|b| analyse(b, &t, &x2n)).collect::<Vec<_>>()))
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

fn ms(ns: f64) -> f64 {
    ns / 1e6
}

/// the work distribution by word-length class (word codes only), for one split
fn distribution(name: &str, outs: &[BlockOut], c: &Cost) {
    let classes: [(u32, u32); 7] = [(1, 1), (2, 3), (4, 7), (8, 15), (16, 31), (32, 63), (64, u32::MAX)];
    println!("dist\t{name}\tlen_class\tcodes\tcodes_f>=2\tvisits\tvisits_app\tinline_ms_all\tinline_ms_app\treuse_ms_app(f>=2)");
    for (lo, hi) in classes {
        let (mut codes, mut codes2, mut vis, mut app) = (0u64, 0u64, 0u64, 0u64);
        let (mut w_all, mut w_app, mut w_re) = (0.0, 0.0, 0.0);
        for o in outs {
            for b in &o.bands {
                if b.len < lo || b.len > hi {
                    continue;
                }
                codes += 1;
                vis += b.f as u64;
                app += b.app as u64;
                w_all += c.inline(b.len as u64 * b.f as u64, b.e_all);
                let wa = c.inline(b.len as u64 * b.app as u64, b.e_app);
                w_app += wa;
                if b.f >= 2 {
                    codes2 += 1;
                    w_re += wa;
                }
            }
        }
        let hi_s = if hi == u32::MAX { "+".to_string() } else { format!("-{hi}") };
        println!(
            "dist\t{name}\t{lo}{hi_s}\t{codes}\t{codes2}\t{vis}\t{app}\t{:.3}\t{:.3}\t{:.3}",
            ms(w_all), ms(w_app), ms(w_re)
        );
    }
}

fn evaluate(name: &str, outs: &[BlockOut], c: &Cost, f: u32, l: u32) {
    let bulk: f64 = outs.iter().map(|o| w_bulk(o, c)).sum();
    let words: usize = outs.iter().map(|o| o.word_bands).sum();
    println!("eval\t{name}\tW_bulk_ms\t{:.3}\tword_codes\t{words}", ms(bulk));
    for sc in SCEN {
        let (mut s, mut ch) = (0.0, 0);
        for o in outs {
            let (x, k) = net(o, &rule(o, f, l), c, sc);
            s += x;
            ch += k;
        }
        let (mut so, mut cho) = (0.0, 0);
        for o in outs {
            let (x, k) = net(o, &oracle(o, c, sc), c, sc);
            so += x;
            cho += k;
        }
        println!(
            "eval\t{name}\t{}\trule F*={f} L*={l}\tnet_ms\t{:.3}\tpct_W_bulk\t{:.2}\tcodes\t{ch}\tpct_codes\t{:.2}\toracle_net_ms\t{:.3}\toracle_pct\t{:.2}\toracle_codes\t{cho}",
            sc.name,
            ms(s),
            100.0 * s / bulk,
            100.0 * ch as f64 / words as f64,
            ms(so),
            100.0 * so / bulk
        );
    }
}


// ---------------------------------------------------------------- arm P1 (research only)
/// PCLMUL multiply mod P with Barrett reduction, behind runtime detection: a token proves the
/// CPU has PCLMULQDQ, so its methods are safe to call.
#[allow(unsafe_code)]
mod clmul {
    use std::arch::x86_64::*;
    const POLY: u64 = 0x04C1_1DB7;
    /// x^64 div P (P = x^32 + POLY): 33 bits
    const fn mu() -> u64 {
        let p: u128 = (1u128 << 32) | POLY as u128;
        let mut r: u128 = 1u128 << 64;
        let mut q: u128 = 0;
        let mut i = 64;
        loop {
            if r & (1u128 << i) != 0 {
                r ^= p << (i - 32);
                q |= 1u128 << (i - 32);
            }
            if i == 32 {
                break;
            }
            i -= 1;
        }
        q as u64
    }
    const MU: u64 = mu();
    #[derive(Clone, Copy)]
    pub struct Clmul(());
    impl Clmul {
        pub fn detect() -> Option<Clmul> {
            is_x86_feature_detected!("pclmulqdq").then_some(Clmul(()))
        }
        pub fn mulmod(self, a: u32, b: u32) -> u32 {
            // SAFETY: a `Clmul` exists only when PCLMULQDQ was detected
            unsafe { mulmod_tf(a, b) }
        }
        /// the P1 chain over one block's visits (see INVESTIGATION.md, arm P1)
        #[allow(clippy::too_many_arguments)]
        pub fn chain(
            self,
            un: &[u8],
            vis_out: &[(u32, u32)],
            summ: &[bool],
            seq: &[u32],
            rk: &[(u32, u32)],
            k: mibz2::Kernels,
        ) -> u32 {
            // SAFETY: as `mulmod`
            unsafe { chain_tf(un, vis_out, summ, seq, rk, k) }
        }
    }
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse2")]
    fn clmul_lo(a: u64, b: u64) -> u64 {
        let r = _mm_clmulepi64_si128(_mm_cvtsi64_si128(a as i64), _mm_cvtsi64_si128(b as i64), 0);
        _mm_cvtsi128_si64(r) as u64
    }
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse2")]
    fn mulmod_tf(a: u32, b: u32) -> u32 {
        let prod = clmul_lo(a as u64, b as u64);
        let (h, l) = (prod >> 32, prod as u32);
        let q = clmul_lo(h, MU) >> 32;
        l ^ (clmul_lo(q, POLY) as u32)
    }
    #[target_feature(enable = "pclmulqdq,sse2")]
    fn chain_tf(
        un: &[u8],
        vis_out: &[(u32, u32)],
        summ: &[bool],
        seq: &[u32],
        rk: &[(u32, u32)],
        k: mibz2::Kernels,
    ) -> u32 {
        let mut s = !0u32;
        let (mut a, mut b) = (0usize, 0usize);
        for v in 0..summ.len() {
            let (o, len) = vis_out[v];
            if summ[v] {
                if b > a {
                    s = mibz2::crc::update_with(s, &un[a..b], k);
                }
                let (r, kk) = rk[seq[v] as usize];
                s = mulmod_tf(s, kk) ^ r;
                a = (o + len) as usize;
                b = a;
            } else {
                b = (o + len) as usize;
            }
        }
        if b > a {
            s = mibz2::crc::update_with(s, &un[a..b], k);
        }
        !s
    }
}

fn paid(outs: &[BlockOut], f: u32, l: u32, c: &Cost) {
    use std::hint::black_box;
    use std::time::Instant;
    let k = Kernels::detect();
    let cl = clmul::Clmul::detect().expect("PCLMULQDQ");
    // the multiply against the bitwise reference
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..1_000_000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let (a, b) = (x as u32, (x >> 32) as u32);
        assert_eq!(cl.mulmod(a, b), mulmod(a, b), "clmul mulmod");
    }
    let x2n = x2n_table();
    let xpow = |mut n: u64| {
        let (mut r, mut i) = (1u32, 3usize);
        while n != 0 {
            if n & 1 != 0 {
                r = cl.mulmod(r, x2n[i & 31]);
            }
            n >>= 1;
            i += 1;
        }
        r
    };
    // outside timing: the visit flags and the selection
    let prep: Vec<(Vec<bool>, Vec<bool>)> = outs
        .iter()
        .map(|o| {
            let sel = rule(o, f, l);
            let summ = o.seq.iter().zip(&o.vis_app).map(|(&id, &a)| sel[id as usize] && a).collect();
            let build: Vec<bool> = o.bands.iter().zip(&sel).map(|(b, &s)| s && b.app > 0).collect();
            (summ, build)
        })
        .collect();
    // the census's central prediction for the CRC half alone
    let (mut pred, mut crc_all, mut summ_bytes, mut out_bytes) = (0.0, 0.0, 0u64, 0u64);
    for (o, (summ, build)) in outs.iter().zip(&prep) {
        crc_all += c.cc * o.out_len as f64;
        out_bytes += o.out_len;
        for v in 0..summ.len() {
            if summ[v] {
                pred += c.cc * o.vis_out[v].1 as f64 - (SCEN[1].cu + SUMMARY_BYTES * SCEN[1].cx);
                summ_bytes += o.vis_out[v].1 as u64;
            }
        }
        for (id, &b) in build.iter().enumerate() {
            if b {
                pred -= CB_NS_PER_B * o.bands[id].len as f64 + CB_NS_FIXED;
            }
        }
    }
    println!(
        "p1\tsummarised_output_bytes\t{summ_bytes}\tof\t{out_bytes}\t{:.2}%\tcensus_central_crc_saving_pct\t{:.2}",
        100.0 * summ_bytes as f64 / out_bytes as f64,
        100.0 * pred / crc_all
    );
    let mut rk: Vec<(u32, u32)> = Vec::new();
    println!("p1\tround\tB_ms\tS_ms\tS/B");
    let (mut bs, mut ss) = (Vec::new(), Vec::new());
    for round in 0..7 {
        let (mut tb, mut ts) = (0.0f64, 0.0f64);
        for (i, (o, (summ, build))) in outs.iter().zip(&prep).enumerate() {
            rk.clear();
            rk.resize(o.bands.len(), (0, 0));
            let run_b = || {
                let t = Instant::now();
                let crc = mibz2::crc::crc32(black_box(&o.un), k);
                let e = t.elapsed().as_secs_f64();
                assert_eq!(crc, o.crc, "B exact");
                e
            };
            let run_s = |rk: &mut Vec<(u32, u32)>| {
                let t = Instant::now();
                for (id, &b) in build.iter().enumerate() {
                    if b {
                        let w = &o.fresh_out[id];
                        rk[id] = (mibz2::crc::update_with(0, w, k), xpow(w.len() as u64));
                    }
                }
                let crc = cl.chain(black_box(&o.un), &o.vis_out, summ, &o.seq, rk, k);
                let e = t.elapsed().as_secs_f64();
                assert_eq!(crc, o.crc, "S exact");
                e
            };
            if (round + i) % 2 == 0 {
                tb += run_b();
                ts += run_s(&mut rk);
            } else {
                ts += run_s(&mut rk);
                tb += run_b();
            }
        }
        println!("p1\t{round}\t{:.3}\t{:.3}\t{:.4}", tb * 1e3, ts * 1e3, ts / tb);
        bs.push(tb);
        ss.push(ts);
    }
    let med = |v: &mut Vec<f64>| {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };
    let cv = |v: &[f64]| {
        let m = v.iter().sum::<f64>() / v.len() as f64;
        (v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64).sqrt() / m
    };
    let (cvb, cvs) = (cv(&bs), cv(&ss));
    let (mb, ms_) = (med(&mut bs), med(&mut ss));
    let r = ms_ / mb;
    let verdict = if cvb > 0.10 || cvs > 0.10 {
        "VOID"
    } else if r <= 0.80 {
        "PASS"
    } else if r < 1.0 {
        "WEAK"
    } else {
        "FAIL"
    };
    println!(
        "p1\tmedian\tB_ms\t{:.3}\tS_ms\t{:.3}\tS/B\t{r:.4}\tcv_B\t{cvb:.3}\tcv_S\t{cvs:.3}\tverdict\t{verdict}\texact\t116/116 x 7 rounds",
        mb * 1e3,
        ms_ * 1e3
    );
}

/// (diagnostic, after P1's verdict) where arm S's time goes: summary build, combines alone,
/// gap folding alone; and the gap-length distribution
fn diag(outs: &[BlockOut], f: u32, l: u32) {
    use std::hint::black_box;
    use std::time::Instant;
    let k = Kernels::detect();
    let cl = clmul::Clmul::detect().expect("PCLMULQDQ");
    let x2n = x2n_table();
    let (mut n_summ, mut n_gaps, mut gap_bytes, mut n_codes) = (0u64, 0u64, 0u64, 0u64);
    let mut hist = [0u64; 6]; // gap lengths: <16, <64, <128, <512, <4096, more
    let (mut t_build, mut t_comb, mut t_gap) = (0.0, 0.0, 0.0);
    for _round in 0..3 {
        for o in outs {
            let sel = rule(o, f, l);
            let summ: Vec<bool> = o.seq.iter().zip(&o.vis_app).map(|(&id, &a)| sel[id as usize] && a).collect();
            let mut gaps: Vec<(usize, usize)> = Vec::new();
            let mut rk = vec![(0u32, 0u32); o.bands.len()];
            let (mut a, mut b) = (0usize, 0usize);
            for v in 0..summ.len() {
                let (oo, len) = o.vis_out[v];
                if summ[v] {
                    if b > a {
                        gaps.push((a, b));
                    }
                    a = (oo + len) as usize;
                    b = a;
                } else {
                    b = (oo + len) as usize;
                }
            }
            if b > a {
                gaps.push((a, b));
            }
            let t = Instant::now();
            for (id, bd) in o.bands.iter().enumerate() {
                if sel[id] && bd.app > 0 {
                    let w = &o.fresh_out[id];
                    let (mut r, mut i, mut nn) = (1u32, 3usize, w.len() as u64);
                    while nn != 0 {
                        if nn & 1 != 0 {
                            r = cl.mulmod(r, x2n[i & 31]);
                        }
                        nn >>= 1;
                        i += 1;
                    }
                    rk[id] = (mibz2::crc::update_with(0, w, k), r);
                }
            }
            t_build += t.elapsed().as_secs_f64();
            let t = Instant::now();
            let mut s = 1u32;
            for v in 0..summ.len() {
                if summ[v] {
                    let (r, kk) = rk[o.seq[v] as usize];
                    s = cl.mulmod(s, kk) ^ r;
                }
            }
            black_box(s);
            t_comb += t.elapsed().as_secs_f64();
            let t = Instant::now();
            let mut s = !0u32;
            for &(a, b) in &gaps {
                s = mibz2::crc::update_with(s, &o.un[a..b], k);
            }
            black_box(s);
            t_gap += t.elapsed().as_secs_f64();
            if _round == 0 {
                n_summ += summ.iter().filter(|&&x| x).count() as u64;
                n_codes += o.bands.iter().zip(&sel).filter(|(b, &s)| s && b.app > 0).count() as u64;
                n_gaps += gaps.len() as u64;
                for &(a, b) in &gaps {
                    let g = b - a;
                    gap_bytes += g as u64;
                    let i = match g { 0..=15 => 0, 16..=63 => 1, 64..=127 => 2, 128..=511 => 3, 512..=4095 => 4, _ => 5 };
                    hist[i] += 1;
                }
            }
        }
    }
    println!("diag\tsummarised_visits\t{n_summ}\tcodes_built\t{n_codes}\tgaps\t{n_gaps}\tgap_bytes\t{gap_bytes}\tmean_gap_B\t{:.1}", gap_bytes as f64 / n_gaps as f64);
    println!("diag\tgap_len_hist <16,<64,<128,<512,<4096,more\t{:?}", hist);
    println!(
        "diag\tper_round_ms\tbuild\t{:.3}\tcombines\t{:.3}\tgaps\t{:.3}\tns_per_combine\t{:.2}\tns_per_gap_byte\t{:.3}",
        t_build * 1e3 / 3.0, t_comb * 1e3 / 3.0, t_gap * 1e3 / 3.0,
        t_comb * 1e9 / 3.0 / n_summ as f64, t_gap * 1e9 / 3.0 / gap_bytes as f64
    );
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (blocks, pre) = load();
    let c = Cost { cr: RLE_MS * 1e6 / pre as f64, cc: CRC_MS * 1e6 / DECODED };
    eprintln!("pre-RLE1 bytes P = {pre}; c_r = {:.5} ns/B, c_c = {:.5} ns/B", c.cr, c.cc);
    match a.get(1).map(String::as_str) {
        Some("validate") => {
            let outs = analyse_all(&blocks);
            let k = std::fs::read_to_string(&a[2]).expect("kernel census tsv");
            let mut rows = k.lines();
            let hdr: Vec<&str> = rows.next().unwrap().split('\t').collect();
            let col = |h: &str| hdr.iter().position(|x| *x == h).unwrap();
            let (cn, cm, cw, cb, cl) = (col("n"), col("m_kernel"), col("words"), col("bands"), col("longest"));
            let (mut ok, mut band_eq, mut band_le) = (0, 0, 0);
            let (mut kb_sum, mut mb_sum) = (0u64, 0u64);
            println!("v2\tblock\tn\tm\tm_k\twords\twords_k\tbands\tbands_k\tlongest\tlongest_k");
            for (i, (o, r)) in outs.iter().zip(rows).enumerate() {
                let f: Vec<&str> = r.split('\t').collect();
                let g = |j: usize| f[j].parse::<usize>().unwrap();
                assert_eq!(o.n, g(cn), "block {i}: n");
                let bands = o.bands.len();
                println!(
                    "v2\t{i}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    o.n, o.m, g(cm), o.word_bands, g(cw), bands, g(cb), o.longest, g(cl)
                );
                // the kernel's `longest` is a height: the word length less its own byte
                if o.m == g(cm) && o.word_bands == g(cw) && o.longest == g(cl) + 1 {
                    ok += 1;
                }
                band_eq += usize::from(bands == g(cb));
                band_le += usize::from(bands <= g(cb));
                kb_sum += g(cb) as u64;
                mb_sum += bands as u64;
            }
            println!("V1 PASS 233/233 (words tile the inverse BWT; RLE1+CRC = stored block CRC)");
            println!("V3 PASS 233/233 (transducer = production RLE1; summary chain CRC = block CRC)");
            println!("V2 m/words/longest match {ok}/233; bands equal {band_eq}/233, mine<=kernel {band_le}/233; bands mine {mb_sum} kernel {kb_sum}");
        }
        Some("fit") => {
            let outs = analyse_all(&blocks[..TRAIN]);
            distribution("train", &outs, &c);
            let central = SCEN[1];
            let mut best = (f64::MIN, 0, 0);
            println!("grid\tF*\tL*\tnet_ms_central\tcodes");
            for &f in F_GRID {
                for &l in L_GRID {
                    let (mut s, mut ch) = (0.0, 0);
                    for o in &outs {
                        let (x, k) = net(o, &rule(o, f, l), &c, central);
                        s += x;
                        ch += k;
                    }
                    println!("grid\t{f}\t{l}\t{:.3}\t{ch}", ms(s));
                    if s > best.0 {
                        best = (s, f, l);
                    }
                }
            }
            println!("fitted\tF*={}\tL*={}\tnet_ms_central_train\t{:.3}", best.1, best.2, ms(best.0));
            evaluate("train", &outs, &c, best.1, best.2);
            let sk: Vec<BlockOut> = outs.iter().map(spelling_keyed).collect();
            evaluate("train_spelling_keyed", &sk, &c, best.1, best.2);
        }
        Some("judge") => {
            let f: u32 = a[2].parse().unwrap();
            let l: u32 = a[3].parse().unwrap();
            let outs = analyse_all(&blocks[TRAIN..]);
            assert_eq!(outs.len(), 116);
            distribution("heldout", &outs, &c);
            evaluate("heldout", &outs, &c, f, l);
            let sk: Vec<BlockOut> = outs.iter().map(spelling_keyed).collect();
            evaluate("heldout_spelling_keyed", &sk, &c, f, l);
        }
        Some("diag") => {
            let outs = analyse_all(&blocks[TRAIN..]);
            diag(&outs, a[2].parse().unwrap(), a[3].parse().unwrap());
        }
        Some("paid") => {
            let f: u32 = a[2].parse().unwrap();
            let l: u32 = a[3].parse().unwrap();
            let outs = analyse_all(&blocks[TRAIN..]);
            assert_eq!(outs.len(), 116);
            paid(&outs, f, l, &c);
        }
        _ => {
            eprintln!("usage: census validate KCENSUS.tsv | fit | judge F L");
            std::process::exit(2);
        }
    }
}
