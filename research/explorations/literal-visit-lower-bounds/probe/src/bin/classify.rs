//! Mutually exclusive, exhaustive classification of ALL literal visits on Wikidata x1 and distinct,
//! plus exact working-set footprint (edges KiB) of the hex/UUID F-buckets and non-hex literal visits,
//! and exact information-theoretic entropy bounds per class.
//! Also checks train/dev vs held-out splits separately!
use mibz2::{
    bits::Bits,
    block::{read_item, Item, BLOCK_MAGIC},
    bwt::{InverseBwt, OpenCells},
    crc, rle,
    runs::{self, Runs},
    Kernels,
};
use std::{env, fs};

const CLASSES: [&str; 6] = [
    "sha1_hash",    // inside '"hash":"<40 hex>"'
    "uuid",         // inside '$<8-4-4-4-12 hex->'
    "qid_or_num",   // inside Q<digits> or numeric span >= 3 chars (not hash/uuid)
    "url_or_esc",   // other literal streak >= 33B (multilingual text / \uXXXX / etc.)
    "streak_9_32",  // literal visit in streak 9..32B (not above)
    "streak_1_8",   // literal visit in streak 1..8B (not above)
];

struct SplitStats {
    blocks: usize,
    n: u64,
    m: u64,
    lit: u64,
    cls_cnt: [u64; 6],
    cls_thin_w1: [u64; 6],
    bg_hash: Vec<u64>,
    bg_uuid: Vec<u64>,
    bg_rest: Vec<u64>,
    uni_hash: [u64; 256],
    uni_uuid: [u64; 256],
    uni_rest: [u64; 256],
    hex_f_lit_rows: u64,
    hex_f_all_ret_rows: u64,
    hex_f_nonlit_rows: u64,
    hex_lit_to_hex_lit: u64,
    hex_lit_total: u64,
    hash_total_chars: u64,
    uuid_total_chars: u64,
    max_hex_fbucket_kib: f64,
}

impl SplitStats {
    fn new() -> Self {
        Self {
            blocks: 0,
            n: 0,
            m: 0,
            lit: 0,
            cls_cnt: [0; 6],
            cls_thin_w1: [0; 6],
            bg_hash: vec![0u64; 65536],
            bg_uuid: vec![0u64; 65536],
            bg_rest: vec![0u64; 65536],
            uni_hash: [0; 256],
            uni_uuid: [0; 256],
            uni_rest: [0; 256],
            hex_f_lit_rows: 0,
            hex_f_all_ret_rows: 0,
            hex_f_nonlit_rows: 0,
            hex_lit_to_hex_lit: 0,
            hex_lit_total: 0,
            hash_total_chars: 0,
            uuid_total_chars: 0,
            max_hex_fbucket_kib: 0.0,
        }
    }
}

fn is_lhex(c: u8) -> bool {
    c.is_ascii_digit() || (b'a'..=b'f').contains(&c)
}
fn is_uhex(c: u8) -> bool {
    c.is_ascii_digit() || (b'A'..=b'F').contains(&c)
}
fn is_hex23(c: u8) -> bool {
    is_lhex(c) || is_uhex(c) || c == b'-'
}

fn entropy(uni: &[u64; 256], bg: &[u64]) -> (f64, f64, f64) {
    let tot: u64 = uni.iter().sum();
    if tot == 0 { return (0.0, 0.0, 0.0); }
    let h1: f64 = uni.iter().filter(|&&c| c > 0).map(|&c| {
        let p = c as f64 / tot as f64;
        -p * p.log2()
    }).sum();
    let btot: u64 = bg.iter().sum();
    if btot == 0 { return (h1, 0.0, 0.0); }
    let h2: f64 = bg.iter().filter(|&&c| c > 0).map(|&c| {
        let p = c as f64 / btot as f64;
        -p * p.log2()
    }).sum();
    (h1, h2 - h1, tot as f64)
}

fn is_uuid_36(s: &[u8]) -> bool {
    // 8-4-4-4-12
    if s.len() != 36 { return false; }
    for (i, &c) in s.iter().enumerate() {
        if matches!(i, 8 | 13 | 18 | 23) {
            if c != b'-' { return false; }
        } else if !is_uhex(c) && !is_lhex(c) {
            return false;
        }
    }
    true
}

fn print_stats(label: &str, st: &SplitStats) {
    let nb = st.blocks as f64;
    if st.blocks == 0 { return; }
    println!("\n=== {label} ({} blocks) ===", st.blocks);
    println!("n={} m={} lit={} ({:.2}% of m, {:.2}% of n)",
        st.n, st.m, st.lit, 100.0 * st.lit as f64 / st.m as f64, 100.0 * st.lit as f64 / st.n as f64);
    println!("Exhaustive classification of ALL literal visits:");
    let mut sum_c = 0u64;
    for i in 0..6 {
        sum_c += st.cls_cnt[i];
        println!("  {:12}: {:9} ({:5.2}% of lit, {:5.2}% of m) | thin_w1={:5.1}%",
            CLASSES[i], st.cls_cnt[i],
            100.0 * st.cls_cnt[i] as f64 / st.lit as f64,
            100.0 * st.cls_cnt[i] as f64 / st.m as f64,
            100.0 * st.cls_thin_w1[i] as f64 / st.cls_cnt[i].max(1) as f64);
    }
    assert_eq!(sum_c, st.lit);
    let (h1_h, hc_h, _) = entropy(&st.uni_hash, &st.bg_hash);
    let (h1_u, hc_u, _) = entropy(&st.uni_uuid, &st.bg_uuid);
    let (h1_r, hc_r, _) = entropy(&st.uni_rest, &st.bg_rest);
    println!("Conditional entropy (bits/byte):");
    println!("  sha1_hash : H1={h1_h:.4}, H(c_t|c_{{t-1}})={hc_h:.4} (uniform 16-hex = 4.0000)");
    println!("  uuid      : H1={h1_u:.4}, H(c_t|c_{{t-1}})={hc_u:.4} (uniform 16-hex+4 dashes/36 = 3.9377)");
    println!("  other_lit : H1={h1_r:.4}, H(c_t|c_{{t-1}})={hc_r:.4}");
    println!("23-byte hex/UUID F-subset ([0-9], [A-F], [a-f], '-'):");
    println!("  all retained rows in subset: {:9} ({:.1}/blk = {:.1} KiB of edges[], max {:.1} KiB; {:.2}% of m)",
        st.hex_f_all_ret_rows,
        st.hex_f_all_ret_rows as f64 / nb,
        st.hex_f_all_ret_rows as f64 * 4.0 / 1024.0 / nb,
        st.max_hex_fbucket_kib,
        100.0 * st.hex_f_all_ret_rows as f64 / st.m as f64);
    println!("  literal rows in subset     : {:9} ({:.2}% of all lit; {:.2}% of subset is literal!)",
        st.hex_f_lit_rows,
        100.0 * st.hex_f_lit_rows as f64 / st.lit as f64,
        100.0 * st.hex_f_lit_rows as f64 / st.hex_f_all_ret_rows.max(1) as f64);
    println!("  P(next is hex-lit | cur is hex-lit) = {:.4}",
        st.hex_lit_to_hex_lit as f64 / st.hex_lit_total.max(1) as f64);
    println!("  irreducible random hash+uuid literal bytes = {} ({:.2}% of m visits; >= {:.2} MB Shannon floor)",
        st.cls_cnt[0] + st.cls_cnt[1],
        100.0 * (st.cls_cnt[0] + st.cls_cnt[1]) as f64 / st.m as f64,
        (st.cls_cnt[0] as f64 * hc_h + st.cls_cnt[1] as f64 * hc_u) / 8.0 / 1e6);
    println!("  share of total SHA-1 chars literal = {:.2}% ({}/{})",
        100.0 * st.cls_cnt[0] as f64 / st.hash_total_chars.max(1) as f64, st.cls_cnt[0], st.hash_total_chars);
    println!("  share of total UUID  chars literal = {:.2}% ({}/{})",
        100.0 * st.cls_cnt[1] as f64 / st.uuid_total_chars.max(1) as f64, st.cls_cnt[1], st.uuid_total_chars);
}

fn main() {
    let a: Vec<String> = env::args().collect();
    let (label, corpus, step, offset) = (&a[1], &a[2], a[3].parse::<usize>().unwrap(), a[4].parse::<usize>().unwrap());
    let is_x1 = label == "x1";
    let k = Kernels::detect();
    let data = fs::read(corpus).unwrap();
    let mut bit = (0..data.len() as u64 * 8 - 48)
        .find(|&i| {
            let mut br = Bits::at(&data, i);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        })
        .unwrap();

    let mut train = SplitStats::new();
    let mut held = SplitStats::new();
    let mut ord = 0usize;

    while bit + 48 < data.len() as u64 * 8 {
        let mut br = Bits::at(&data, bit);
        let Ok(item) = read_item(&mut br, 9, Vec::new()) else { break };
        bit = br.bit_pos();
        let b = match item {
            Item::End(_) => {
                bit = bit.div_ceil(8) * 8 + 32;
                if bit + 48 >= data.len() as u64 * 8 { break; }
                continue;
            }
            Item::Block(b) => b,
        };
        let mut r = Runs::default();
        let n = runs::front(&b, &mut r, k).unwrap();
        if n >= 100_000 {
            if ord % step == offset {
                let mut l = Vec::with_capacity(n);
                for &rec in r.records() {
                    let (c, w) = ((rec >> 8) as u8, (rec & 0xff) as usize);
                    l.extend(std::iter::repeat(c).take(w));
                }
                let mut open = OpenCells::default();
                let mut t = Vec::new();
                if open.invert_runs(&r, n, b.orig_ptr, &mut t, k) {
                    let mut post = Vec::new();
                    rle::unrle(&t, &mut post, k).unwrap();
                    assert_eq!(crc::crc32(&post, k), b.crc);

                    let st = if is_x1 {
                        if ord < 117 { &mut train } else { &mut held }
                    } else if ord % 50 == 0 {
                        &mut train
                    } else {
                        &mut held
                    };

                    let mut cnt = [0usize; 257];
                    for &c in &l { cnt[c as usize + 1] += 1; }
                    for c in 0..256 { cnt[c + 1] += cnt[c]; }
                    let mut psi = vec![0u32; n];
                    let mut next = cnt;
                    for (i, &c) in l.iter().enumerate() {
                        psi[next[c as usize]] = i as u32;
                        next[c as usize] += 1;
                    }
                    let mut f = vec![0u8; n];
                    for c in 0..256usize { f[cnt[c]..cnt[c + 1]].fill(c as u8); }

                    let mut keep = vec![false; n];
                    let mut run_w = vec![0u8; n];
                    let mut i = 0;
                    while i < n {
                        let c = l[i];
                        let mut j = i + 1;
                        while j < n && l[j] == c { j += 1; }
                        let w = j - i;
                        if w <= 16 {
                            keep[i..j].fill(true);
                            run_w[i..j].fill(w as u8);
                        }
                        i = j;
                    }
                    keep[b.orig_ptr as usize] = true;
                    if run_w[b.orig_ptr as usize] == 0 { run_w[b.orig_ptr as usize] = 1; }

                    // Tag text positions: 1 = sha1_hash, 2 = uuid, 3 = qid_or_num
                    let mut tag = vec![0u8; n];
                    let pat = b"\"hash\":\"";
                    let mut p = 0;
                    while p + 49 <= n {
                        if &t[p..p + 8] == pat && t[p + 8..p + 48].iter().all(|&c| is_lhex(c)) && t[p + 48] == b'"' {
                            tag[p + 8..p + 48].fill(1);
                            st.hash_total_chars += 40;
                            p += 49;
                        } else {
                            p += 1;
                        }
                    }
                    p = 0;
                    while p + 37 <= n {
                        if t[p] == b'$' && is_uuid_36(&t[p + 1..p + 37]) {
                            tag[p + 1..p + 37].fill(2);
                            st.uuid_total_chars += 36;
                            p += 37;
                        } else {
                            p += 1;
                        }
                    }
                    // Tag Q<digits> and digit runs >= 3 not already tagged
                    p = 0;
                    while p < n {
                        if tag[p] != 0 { p += 1; continue; }
                        if t[p] == b'Q' && p + 1 < n && t[p + 1].is_ascii_digit() {
                            let mut j = p + 1;
                            while j < n && t[j].is_ascii_digit() { j += 1; }
                            for q in p..j { if tag[q] == 0 { tag[q] = 3; } }
                            p = j;
                        } else if t[p].is_ascii_digit() {
                            let mut j = p + 1;
                            while j < n && (t[j].is_ascii_digit() || t[j] == b'.') { j += 1; }
                            if j - p >= 3 {
                                for q in p..j { if tag[q] == 0 { tag[q] = 3; } }
                            }
                            p = j;
                        } else {
                            p += 1;
                        }
                    }

                    // Walk tour
                    let mut is_lit_pos = vec![false; n];
                    let mut w1_pos = vec![false; n];
                    let mut x = b.orig_ptr as usize;
                    let mut m_blk = 0u64;
                    let mut hex_ret_blk = 0u64;
                    for pos in 0..n {
                        if keep[x] {
                            m_blk += 1;
                            let fb = f[x];
                            let is_h = is_hex23(fb);
                            if is_h { hex_ret_blk += 1; }
                            if keep[psi[x] as usize] {
                                is_lit_pos[pos] = true;
                                w1_pos[pos] = run_w[x] == 1;
                                st.lit += 1;
                                if is_h {
                                    st.hex_f_lit_rows += 1;
                                }
                            } else if is_h {
                                st.hex_f_nonlit_rows += 1;
                            }
                        }
                        x = psi[x] as usize;
                    }
                    st.blocks += 1;
                    st.n += n as u64;
                    st.m += m_blk;
                    st.hex_f_all_ret_rows += hex_ret_blk;
                    let hkib = hex_ret_blk as f64 * 4.0 / 1024.0;
                    if hkib > st.max_hex_fbucket_kib { st.max_hex_fbucket_kib = hkib; }

                    // Measure literal streak lengths and classify every literal visit
                    let mut pos = 0;
                    while pos < n {
                        if !is_lit_pos[pos] { pos += 1; continue; }
                        let s0 = pos;
                        while pos < n && is_lit_pos[pos] { pos += 1; }
                        let slen = pos - s0;
                        for q in s0..pos {
                            let c = t[q];
                            let cls = match tag[q] {
                                1 => 0,
                                2 => 1,
                                3 => 2,
                                _ if slen >= 33 => 3,
                                _ if slen >= 9 => 4,
                                _ => 5,
                            };
                            st.cls_cnt[cls] += 1;
                            if w1_pos[q] { st.cls_thin_w1[cls] += 1; }
                            if cls == 0 {
                                st.uni_hash[c as usize] += 1;
                                if q + 1 < pos && tag[q + 1] == 1 {
                                    st.bg_hash[((c as usize) << 8) | t[q + 1] as usize] += 1;
                                }
                            } else if cls == 1 {
                                st.uni_uuid[c as usize] += 1;
                                if q + 1 < pos && tag[q + 1] == 2 {
                                    st.bg_uuid[((c as usize) << 8) | t[q + 1] as usize] += 1;
                                }
                            } else {
                                st.uni_rest[c as usize] += 1;
                                if q + 1 < pos && tag[q + 1] != 1 && tag[q + 1] != 2 {
                                    st.bg_rest[((c as usize) << 8) | t[q + 1] as usize] += 1;
                                }
                            }
                            if is_hex23(c) {
                                st.hex_lit_total += 1;
                                if q + 1 < pos && is_hex23(t[q + 1]) {
                                    st.hex_lit_to_hex_lit += 1;
                                }
                            }
                        }
                    }
                }
            }
            ord += 1;
        }
    }

    print_stats(&format!("{label}-TRAIN/DEV"), &train);
    print_stats(&format!("{label}-HELD"), &held);
}
