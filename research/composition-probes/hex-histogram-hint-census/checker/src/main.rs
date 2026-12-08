//! Checker for `decoder-composition--hex-histogram-hint-census` (README.md, frozen protocol).
//! Exact counts only; zero timing. SHA-256, block loading, the kept-set rule and `classify_syntax`
//! are copied verbatim from research/synthesis/open-residual-run-floor/checker/src/main.rs.
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop, dead_code)]

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::io::Write;

const TRAIN_SPLIT_WIKIDATA: usize = 117;
const PROD_TAU: usize = 16;
const EXPECTED_SHA_WIKI: &str = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915";

// Minimal pure-Rust SHA-256 (FIPS 180-4) for corpus pin verification
// ---------------------------------------------------------------------------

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
    idx: usize,
    orig_ptr: usize,
    l: Vec<u8>,
    counts: [u32; 256],
    r_orig: usize,
    open_admitted: bool,
}

fn load_blocks(path: &str, expected_sha: &str) -> Vec<RawBlock> {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let got = sha256_hex(&data);
    assert_eq!(
        got, expected_sha,
        "{path}: SHA-256 mismatch: got {got}, expected {expected_sha}"
    );
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut all = Vec::new();
    let mut raw_idx = 0usize;
    while let Event::Block { symbols: b, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan bz2")
    {
        mtf::mtf(&b, &mut ll, &mut counts, kernels).expect("mtf");
        let n = ll.len();
        let orig_ptr = b.orig_ptr as usize;
        syms = b.syms;
        let idx = raw_idx;
        raw_idx += 1;
        if n < 1024 {
            continue;
        }
        let mut r_orig = 1usize;
        for i in 1..n {
            if ll[i] != ll[i - 1] {
                r_orig += 1;
            }
        }
        let open_admitted = r_orig * 64 >= n && r_orig * 100 < 21 * n;
        all.push(RawBlock {
            idx,
            orig_ptr,
            l: ll.clone(),
            counts,
            r_orig,
            open_admitted,
        });
    }
    all
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum SynClass {
    GuidHex = 0,
    EntityId = 1,
    NumericTime = 2,
    NonAsciiUtf8 = 3,
    AsciiText = 4,
    JsonPunct = 5,
}

const SYN_NAMES: [&str; 6] = [
    "guid_hex",
    "entity_id",
    "numeric_time",
    "non_ascii_utf8",
    "ascii_text",
    "json_punct",
];

fn is_hex(b: u8) -> bool {
    b.is_ascii_hexdigit()
}

fn is_uuid36(s: &[u8]) -> bool {
    if s.len() < 36 {
        return false;
    }
    for (i, &b) in s[..36].iter().enumerate() {
        if matches!(i, 8 | 13 | 18 | 23) {
            if b != b'-' {
                return false;
            }
        } else if !is_hex(b) {
            return false;
        }
    }
    true
}

/// Deterministic, mutually exclusive syntactic byte classification of a decoded JSON/Wikidata block.
fn classify_syntax(text: &[u8]) -> Vec<u8> {
    let n = text.len();
    let mut cls = vec![SynClass::AsciiText as u8; n];

    // Pass 1: JSON punctuation & non-ASCII UTF-8 defaults
    for i in 0..n {
        let b = text[i];
        if b >= 0x80 {
            cls[i] = SynClass::NonAsciiUtf8 as u8;
        } else if matches!(
            b,
            b'"' | b':' | b',' | b'{' | b'}' | b'[' | b']' | b' ' | b'\n' | b'\r' | b'\t'
        ) {
            cls[i] = SynClass::JsonPunct as u8;
        }
    }

    // Pass 2: `\uXXXX` JSON unicode escapes -> NonAsciiUtf8
    let mut i = 0usize;
    while i + 6 <= n {
        if text[i] == b'\\'
            && text[i + 1] == b'u'
            && is_hex(text[i + 2])
            && is_hex(text[i + 3])
            && is_hex(text[i + 4])
            && is_hex(text[i + 5])
        {
            cls[i..i + 6].fill(SynClass::NonAsciiUtf8 as u8);
            i += 6;
            continue;
        }
        i += 1;
    }

    // Pass 3: UUID/GUID spans (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx` and preceding `Q\d+$` prefix)
    i = 0;
    while i + 36 <= n {
        if is_uuid36(&text[i..]) {
            let mut start = i;
            // Include optional Wikidata statement GUID prefix `Q12345$` / `P123$`
            if start >= 3 && text[start - 1] == b'$' {
                let mut k = start - 1;
                while k > 0 && text[k - 1].is_ascii_digit() {
                    k -= 1;
                }
                if k > 0 && matches!(text[k - 1], b'Q' | b'P' | b'L' | b'q' | b'p' | b'l') {
                    start = k - 1;
                }
            }
            cls[start..i + 36].fill(SynClass::GuidHex as u8);
            i += 36;
            continue;
        }
        i += 1;
    }

    // Pass 4: Standalone Wikidata entity/property IDs (`Q\d+`, `P\d+`, `L\d+` bounded by delimiters)
    i = 0;
    while i < n {
        if cls[i] != SynClass::GuidHex as u8 && matches!(text[i], b'Q' | b'P' | b'L') {
            let prev_ok =
                i == 0 || matches!(text[i - 1], b'"' | b'/' | b'-' | b',' | b':' | b'[' | b' ');
            if prev_ok && i + 1 < n && text[i + 1].is_ascii_digit() {
                let mut j = i + 1;
                while j < n && text[j].is_ascii_digit() {
                    j += 1;
                }
                let next_ok = j == n
                    || matches!(
                        text[j],
                        b'"' | b'-' | b',' | b'}' | b']' | b':' | b' ' | b'/'
                    );
                if next_ok {
                    let mut all_unclaimed = true;
                    for &c in &cls[i..j] {
                        if c == SynClass::GuidHex as u8 {
                            all_unclaimed = false;
                            break;
                        }
                    }
                    if all_unclaimed {
                        cls[i..j].fill(SynClass::EntityId as u8);
                        i = j;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }

    // Pass 5: Numeric / coordinate / ISO-8601 timestamp tokens (digits + `+-.TZ:` inside numeric spans)
    i = 0;
    while i < n {
        if cls[i] == SynClass::AsciiText as u8
            && (text[i].is_ascii_digit() || matches!(text[i], b'+' | b'-'))
        {
            // Check if this starts a numeric/timestamp token bounded by JSON delimiters
            let prev_ok = i == 0 || matches!(text[i - 1], b'"' | b':' | b',' | b'[' | b' ');
            if prev_ok {
                let mut j = i;
                let mut digits = 0usize;
                while j < n
                    && (text[j].is_ascii_digit()
                        || matches!(
                            text[j],
                            b'+' | b'-' | b'.' | b':' | b'T' | b'Z' | b'e' | b'E'
                        ))
                {
                    if text[j].is_ascii_digit() {
                        digits += 1;
                    }
                    j += 1;
                }
                let next_ok = j == n || matches!(text[j], b'"' | b',' | b'}' | b']' | b' ' | b'\n');
                if digits >= 1 && next_ok {
                    for slot in &mut cls[i..j] {
                        if *slot == SynClass::AsciiText as u8 || *slot == SynClass::JsonPunct as u8
                        {
                            *slot = SynClass::NumericTime as u8;
                        }
                    }
                    i = j;
                    continue;
                }
            }
        }
        i += 1;
    }

    cls
}

// ---------------------------------------------------------------------------
// Hint census (new code for this investigation)
// ---------------------------------------------------------------------------

/// 40-hex reference hashes: `"` + exactly 40 `[0-9a-f]` + `"`, outside `guid_hex`.
fn hash40_mask(text: &[u8], cls: &[u8]) -> Vec<bool> {
    let n = text.len();
    let mut m = vec![false; n];
    let mut i = 0usize;
    while i + 42 <= n {
        if text[i] == b'"'
            && text[i + 41] == b'"'
            && text[i + 1..i + 41]
                .iter()
                .all(|&b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && cls[i + 1..i + 41].iter().all(|&c| c != SynClass::GuidHex as u8)
        {
            m[i + 1..i + 41].fill(true);
            i += 41;
            continue;
        }
        i += 1;
    }
    m
}

struct Row {
    block_idx: usize,
    n: usize,
    r: usize,
    v: u64,
    g: u64,
    guid_bytes: u64,
    h40_vis: u64,
    h40_bytes: u64,
    c_dollar: u64,
    c_hex: u64,
    c_af: u64,
    c_hyph: u64,
}

fn analyze(raw: &RawBlock) -> Row {
    let l = &raw.l;
    let n = l.len();
    let counts = &raw.counts;
    // Column F and FL (as BwtColumn::build in the source checker)
    let mut starts = [0usize; 256];
    let mut acc = 0usize;
    let mut f = vec![0u8; n];
    for c in 0..256 {
        let cnt = counts[c] as usize;
        starts[c] = acc;
        f[acc..acc + cnt].fill(c as u8);
        acc += cnt;
    }
    assert_eq!(acc, n);
    let mut fl = vec![0u32; n];
    let mut pos = starts;
    for (y, &b) in l.iter().enumerate() {
        let x = pos[b as usize];
        fl[x] = y as u32;
        pos[b as usize] = x + 1;
    }
    // Kept set S_16 (build_induced_system's rule): rows on runs of width <= tau, plus orig_ptr.
    let mut kept = vec![false; n];
    let mut i = 0usize;
    while i < n {
        let mut j = i + 1;
        while j < n && l[j] == l[i] {
            j += 1;
        }
        if j - i <= PROD_TAU {
            kept[i..j].fill(true);
        }
        i = j;
    }
    kept[raw.orig_ptr] = true;
    let v = kept.iter().filter(|&&k| k).count() as u64;
    // Decoded text and position->row, forward from orig_ptr along FL (compute_top3_u1_mask)
    let mut text = Vec::with_capacity(n);
    let mut pos_to_row = Vec::with_capacity(n);
    let mut r = raw.orig_ptr;
    for _ in 0..n {
        text.push(f[r]);
        pos_to_row.push(r as u32);
        r = fl[r] as usize;
    }
    assert_eq!(r, raw.orig_ptr, "expected single-cycle real block");
    let cls = classify_syntax(&text);
    let h40 = hash40_mask(&text, &cls);
    let (mut g, mut guid_bytes, mut h40_vis, mut h40_bytes) = (0u64, 0u64, 0u64, 0u64);
    for p in 0..n {
        let k = kept[pos_to_row[p] as usize];
        if cls[p] == SynClass::GuidHex as u8 {
            guid_bytes += 1;
            g += k as u64;
        }
        if h40[p] {
            h40_bytes += 1;
            h40_vis += k as u64;
        }
    }
    let c = |b: u8| counts[b as usize] as u64;
    Row {
        block_idx: raw.idx,
        n,
        r: raw.r_orig,
        v,
        g,
        guid_bytes,
        h40_vis,
        h40_bytes,
        c_dollar: c(b'$'),
        c_hex: (b'0'..=b'9').chain(b'a'..=b'f').map(c).sum(),
        c_af: (b'a'..=b'f').map(c).sum(),
        c_hyph: c(b'-'),
    }
}

const HEADER: &str = "block_idx\tn\tr\tV\tG\tguid_bytes\th40_vis\th40_bytes\tc_dollar\tc_hex\tc_af\tc_hyph";

fn write_rows(path: &str, rows: &[Row]) {
    let mut w = std::io::BufWriter::new(std::fs::File::create(path).expect("create"));
    writeln!(w, "{HEADER}").unwrap();
    for x in rows {
        writeln!(
            w,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            x.block_idx, x.n, x.r, x.v, x.g, x.guid_bytes, x.h40_vis, x.h40_bytes, x.c_dollar,
            x.c_hex, x.c_af, x.c_hyph
        )
        .unwrap();
    }
}

fn read_rows(path: &str) -> Vec<Row> {
    let s = std::fs::read_to_string(path).expect("read tsv");
    let mut it = s.lines();
    assert_eq!(it.next(), Some(HEADER));
    it.map(|line| {
        let v: Vec<u64> = line.split('\t').map(|t| t.parse().unwrap()).collect();
        Row {
            block_idx: v[0] as usize,
            n: v[1] as usize,
            r: v[2] as usize,
            v: v[3],
            g: v[4],
            guid_bytes: v[5],
            h40_vis: v[6],
            h40_bytes: v[7],
            c_dollar: v[8],
            c_hex: v[9],
            c_af: v[10],
            c_hyph: v[11],
        }
    })
    .collect()
}

fn par_analyze(blocks: &[RawBlock]) -> Vec<Row> {
    let t = std::thread::available_parallelism().map(|v| v.get()).unwrap_or(2);
    let chunk = blocks.len().div_ceil(t);
    std::thread::scope(|s| {
        let hs: Vec<_> = blocks
            .chunks(chunk)
            .map(|c| s.spawn(move || c.iter().map(analyze).collect::<Vec<_>>()))
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

fn run_census(wiki: &str, out: &str) {
    std::fs::create_dir_all(out).unwrap();
    let all = load_blocks(wiki, EXPECTED_SHA_WIKI);
    let open: Vec<RawBlock> = all.into_iter().filter(|b| b.open_admitted).collect();
    assert_eq!(open.len(), 233);
    let (train, held) = open.split_at(TRAIN_SPLIT_WIKIDATA);
    assert_eq!(held.len(), 116);
    let tr = par_analyze(train);
    let he = par_analyze(held);
    // Parity gate (README §2): every block's V against the source census's open16_vis.
    let src = std::fs::read_to_string(
        "../../../synthesis/open-residual-run-floor/data/per_block_run_floor.tsv",
    )
    .expect("source per-block census");
    let mut want = std::collections::HashMap::new();
    for line in src.lines().skip(1) {
        let c: Vec<&str> = line.split('\t').collect();
        if c[0] == "wikidata_heldout" || c[0] == "wikidata_train" {
            want.insert((c[0].to_string(), c[1].parse::<usize>().unwrap()), c[5].parse::<u64>().unwrap());
        }
    }
    for (name, rows) in [("wikidata_train", &tr), ("wikidata_heldout", &he)] {
        for x in rows.iter() {
            let w = want[&(name.to_string(), x.block_idx)];
            assert_eq!(x.v, w, "PARITY FAIL {name}[{}]: V={} vs open16_vis={w}", x.block_idx, x.v);
        }
    }
    let held_v: u64 = he.iter().map(|x| x.v).sum();
    assert_eq!(held_v, 13_525_480, "PARITY FAIL: held-out ΣV");
    eprintln!("PARITY PASS: 233 blocks match open16_vis; held-out ΣV = {held_v}");
    write_rows(&format!("{out}/train.tsv"), &tr);
    write_rows(&format!("{out}/heldout.tsv"), &he);
}

const FEATURES: [&str; 4] = ["f_dollar", "f_hex", "f_af", "f_hyph"];
const HEAVY: f64 = 0.15;

fn feat(x: &Row, k: usize) -> f64 {
    let c = [x.c_dollar, x.c_hex, x.c_af, x.c_hyph][k];
    c as f64 / x.n as f64
}

/// (reach, misfire rate, fired, misfires)
fn score(rows: &[Row], fire: impl Fn(&Row) -> bool) -> (f64, f64, usize, usize) {
    let tot_g: u64 = rows.iter().map(|x| x.g).sum();
    let (mut rg, mut fired, mut mis) = (0u64, 0usize, 0usize);
    for x in rows {
        if fire(x) {
            fired += 1;
            rg += x.g;
            if (x.g as f64) / (x.v as f64) < HEAVY {
                mis += 1;
            }
        }
    }
    let m = if fired == 0 { 0.0 } else { mis as f64 / fired as f64 };
    (rg as f64 / tot_g as f64, m, fired, mis)
}

fn run_select(dir: &str) {
    let tr = read_rows(&format!("{dir}/train.tsv"));
    let mut best: Option<(usize, f64, f64)> = None;
    for k in 0..4 {
        let mut vals: Vec<f64> = tr.iter().map(|x| feat(x, k)).collect();
        vals.sort_by(|a, b| b.partial_cmp(a).unwrap());
        // largest θ with training reach >= 0.98
        let mut theta = f64::NAN;
        for &t in &vals {
            let (reach, ..) = score(&tr, |x| feat(x, k) >= t);
            if reach >= 0.98 {
                theta = t;
                break;
            }
        }
        let (reach, m, fired, mis) = score(&tr, |x| feat(x, k) >= theta);
        println!(
            "train {}: theta={theta:.6} reach={reach:.4} misfire={m:.4} ({mis}/{fired})",
            FEATURES[k]
        );
        if best.map_or(true, |(_, _, bm)| m < bm) {
            best = Some((k, theta, m));
        }
    }
    let (k, theta, _) = best.unwrap();
    let (r0, m0, f0, mis0) = score(&tr, |_| true);
    println!("train B0: reach={r0:.4} misfire={m0:.4} ({mis0}/{f0})");
    std::fs::write(format!("{dir}/frozen_rule.txt"), format!("{}\t{theta:.9}\n", FEATURES[k])).unwrap();
    println!("FROZEN: {} >= {theta:.9}", FEATURES[k]);
}

fn describe(name: &str, rows: &[Row]) {
    let s = |f: fn(&Row) -> u64| rows.iter().map(f).sum::<u64>();
    let (v, g, gb, hv, hb, n) = (s(|x| x.v), s(|x| x.g), s(|x| x.guid_bytes), s(|x| x.h40_vis), s(|x| x.h40_bytes), s(|x| x.n as u64));
    println!(
        "{name}: blocks={} n={n} V={v} G={g} (G/V={:.4}) guid_bytes={gb} ({:.4} of n, {:.3} B/vis) h40_vis={hv} ({:.4} of V) h40_bytes={hb}",
        rows.len(),
        g as f64 / v as f64,
        gb as f64 / n as f64,
        gb as f64 / g as f64,
        hv as f64 / v as f64
    );
    let mut gs: Vec<f64> = rows.iter().map(|x| x.g as f64 / x.v as f64).collect();
    gs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |p: f64| gs[((gs.len() - 1) as f64 * p).round() as usize];
    println!(
        "{name}: g_b min={:.4} p10={:.4} p50={:.4} p90={:.4} max={:.4}; blocks below {HEAVY}: {}",
        q(0.0), q(0.1), q(0.5), q(0.9), q(1.0),
        gs.iter().filter(|&&x| x < HEAVY).count()
    );
}

fn run_judge(dir: &str) {
    let rule = std::fs::read_to_string(format!("{dir}/frozen_rule.txt")).unwrap();
    let mut p = rule.trim().split('\t');
    let fname = p.next().unwrap().to_string();
    let theta: f64 = p.next().unwrap().parse().unwrap();
    let k = FEATURES.iter().position(|&f| f == fname).unwrap();
    let tr = read_rows(&format!("{dir}/train.tsv"));
    let he = read_rows(&format!("{dir}/heldout.tsv"));
    describe("train", &tr);
    describe("heldout", &he);
    for (name, rows) in [("train (fitted)", &tr), ("heldout (predicted)", &he)] {
        let (r0, m0, f0, mis0) = score(rows, |_| true);
        let (r, m, f, mis) = score(rows, |x| feat(x, k) >= theta);
        println!("{name}: B0 reach={r0:.4} misfire={m0:.4} ({mis0}/{f0}); hint {fname}>={theta:.6} reach={r:.4} misfire={m:.4} ({mis}/{f})");
    }
    // Count estimate Ĝ = k·c['$'], k fitted on training through the origin.
    let kk = tr.iter().map(|x| x.c_dollar as f64 * x.g as f64).sum::<f64>()
        / tr.iter().map(|x| (x.c_dollar as f64).powi(2)).sum::<f64>();
    let mut errs: Vec<f64> = he
        .iter()
        .map(|x| ((kk * x.c_dollar as f64 - x.g as f64) / x.g.max(1) as f64).abs())
        .collect();
    errs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "count estimate: G ≈ {kk:.3}·c['$'] (train fit); held-out |rel err| median={:.4} p90={:.4}",
        errs[errs.len() / 2],
        errs[(errs.len() * 9) / 10]
    );
    let (_, m0, ..) = score(&he, |_| true);
    let (r, m, ..) = score(&he, |x| feat(x, k) >= theta);
    let verdict = if m0 < 0.05 {
        "WORKLOAD_UNIFORM"
    } else if r >= 0.95 && m <= 0.5 * m0 {
        "HINT_USEFUL"
    } else {
        "HINT_WEAK"
    };
    println!(">>> FROZEN VERDICT (held-out): {verdict} (M0={m0:.4}, R={r:.4}, M={m:.4})");
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("census") => run_census(&a[2], &a[3]),
        Some("select") => run_select(&a[2]),
        Some("judge") => run_judge(&a[2]),
        _ => {
            eprintln!("usage: census WIKIDATA OUT_DIR | select DIR | judge DIR");
            std::process::exit(2)
        }
    }
}
