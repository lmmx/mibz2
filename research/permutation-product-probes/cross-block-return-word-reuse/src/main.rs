//! Cross-block reuse of derived-column return words (registration.md).
//!
//! Usage: cross-block-return-word-reuse run WIKIDATA.bz2 OUT_DIR
//!
//! Exact counts only; zero timings.

#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

mod engine;
mod open_core;

use engine::records_of;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{maximal, open_cap, Cap, First, Pass, Queues, Spill, INLINE, PROD_LIMIT};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::Path;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const EXPECTED_HELDOUT_BLOCKS: usize = 116;
const EXPECTED_SUM_N: u64 = 104_398_845;
const EXPECTED_OCC: u64 = 2_832_044;
const EXPECTED_V: u64 = 422_682;
/// The routing receipt's cyclic occurrence count (`k_i`); see INVESTIGATION.md, deviation.
const EXPECTED_K_I: u64 = 2_831_933;

/// Every block in file order: `(L, orig_ptr, admitted)`. The admission test is
/// `engine::load_admitted`'s, copied verbatim apart from keeping the non-admitted blocks.
fn load_all(path: &str) -> Vec<(Vec<u8>, u32, bool)> {
    let data = std::fs::read(path).expect("read bz2 file");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut out = Vec::new();
    let mut probe_edges = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_out = Vec::new();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        let n = ll.len();
        let p = b.orig_ptr;
        let records = records_of(&ll);
        let admitted = if let Some(cap) = open_cap(records.len(), n, p, false) {
            if cap == Cap::NONE {
                true
            } else {
                probe_out.resize(n + INLINE, 0);
                let mut pass = Pass {
                    queues: Queues::new(&mut probe_out[..], &mut probe_spill, cap.m),
                    edges: &mut probe_edges,
                    ns: 0,
                    cap_strips: cap.strips,
                    f: First::default(),
                };
                maximal(&records, |c, pos, width| {
                    pass.take::<false>(c, pos, width, p, PROD_LIMIT);
                });
                pass.f.m <= cap.m && pass.ns <= cap.strips
            }
        } else {
            false
        };
        out.push((ll.clone(), p, admitted));
        syms = b.syms;
    }
    out
}

/// The cyclic text of a BWT column `L` (a rotation; rotation does not change cyclic words), and
/// the position at which the decoded (linear) text starts: the row `orig_ptr`.
fn text_of(l: &[u8], orig_ptr: u32) -> (Vec<u8>, usize) {
    let n = l.len();
    let mut counts = [0u32; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut c_off = [0u32; 256];
    let mut acc = 0u32;
    for b in 0..256 {
        c_off[b] = acc;
        acc += counts[b];
    }
    let mut fl = vec![0u32; n];
    let mut f = vec![0u8; n];
    for b in 0..256 {
        let lo = c_off[b] as usize;
        f[lo..lo + counts[b] as usize].fill(b as u8);
    }
    let mut cur = c_off;
    for (i, &b) in l.iter().enumerate() {
        let j = cur[b as usize];
        cur[b as usize] = j + 1;
        fl[j as usize] = i as u32;
    }
    let mut text = vec![0u8; n];
    let mut row = 0u32;
    let mut start = usize::MAX;
    for (pos, t) in text.iter_mut().enumerate() {
        if row == orig_ptr {
            start = pos;
        }
        *t = f[row as usize];
        row = fl[row as usize];
    }
    assert_eq!(row, 0, "block is not single-cycle");
    assert!(start < n, "orig_ptr row not on the cycle");
    (text, start)
}

/// Linear words (continuity only): the decoded text from `start`, cut at every occurrence start
/// of `w` and at both text ends. Returns `(start, len)` into `t ++ t`.
fn linear_words(t: &[u8], start: usize, w: u32) -> Vec<(usize, usize)> {
    let n = t.len();
    let mut cuts: Vec<usize> = (0..n).filter(|&k| gram(t, (start + k) % n) == w).collect();
    if cuts.first() != Some(&0) {
        cuts.insert(0, 0);
    }
    cuts.push(n);
    cuts.windows(2)
        .map(|c| (start + c[0], c[1] - c[0]))
        .collect()
}

fn gram(t: &[u8], p: usize) -> u32 {
    let n = t.len();
    (u32::from(t[p]) << 16) | (u32::from(t[(p + 1) % n]) << 8) | u32::from(t[(p + 2) % n])
}

/// The cyclic 3-gram with most occurrences, ties by smallest bytes.
fn top3(t: &[u8]) -> u32 {
    let mut c: HashMap<u32, u32> = HashMap::new();
    for p in 0..t.len() {
        *c.entry(gram(t, p)).or_insert(0) += 1;
    }
    let mut best = (0u32, 0u32);
    for (&g, &k) in &c {
        if k > best.1 || (k == best.1 && g < best.0) {
            best = (g, k);
        }
    }
    best.0
}

/// Words of cyclic `t` at 3-gram `w`: `(start, len)` into `t ++ t`, one per occurrence.
fn words(t: &[u8], w: u32) -> Vec<(usize, usize)> {
    let n = t.len();
    let occ: Vec<usize> = (0..n).filter(|&p| gram(t, p) == w).collect();
    let mut out = Vec::with_capacity(occ.len());
    for j in 0..occ.len() {
        let q = if j == 0 {
            occ[occ.len() - 1]
        } else {
            occ[j - 1]
        };
        let len = if j == 0 { occ[0] + n - q } else { occ[j] - q };
        out.push((q, len));
    }
    out
}

fn doubled(t: &[u8]) -> Vec<u8> {
    let mut d = Vec::with_capacity(2 * t.len());
    d.extend_from_slice(t);
    d.extend_from_slice(t);
    d
}

fn dict(t2: &[u8], ws: &[(usize, usize)]) -> HashSet<Vec<u8>> {
    ws.iter().map(|&(q, l)| t2[q..q + l].to_vec()).collect()
}

#[derive(Default, Clone)]
struct Cov {
    bytes: u64,
    occ: u64,
    u1: u64,
}

#[derive(Default, Clone)]
struct Row {
    block: usize,
    n: u64,
    w: u32,
    occ: u64,
    v: u64,
    v_bytes: u64,
    u1_words: u64,
    u1_bytes: u64,
    prev: Cov,
    prev4: Cov,
    control: Cov,
    control_block: usize,
    lin_occ: u64,
    lin_v: u64,
    lin_v_bytes: u64,
    lin_prev_bytes: u64,
    lin_control_bytes: u64,
}

fn coverage(target: &HashMap<&[u8], u64>, refs: &[&HashSet<Vec<u8>>]) -> Cov {
    let mut c = Cov::default();
    for (&v, &k) in target {
        if refs.iter().any(|r| r.contains(v)) {
            c.bytes += v.len() as u64;
            c.occ += k;
            if k == 1 {
                c.u1 += v.len() as u64;
            }
        }
    }
    c
}

fn process(texts: &[(Vec<u8>, usize)], i: usize) -> Row {
    let nb = texts.len();
    let t = &texts[i].0;
    let w = top3(t);
    let t2 = doubled(t);
    let ws = words(t, w);
    let mut target: HashMap<&[u8], u64> = HashMap::new();
    for &(q, l) in &ws {
        *target.entry(&t2[q..q + l]).or_insert(0) += 1;
    }
    let mut row = Row {
        block: i,
        n: t.len() as u64,
        w,
        occ: ws.len() as u64,
        v: target.len() as u64,
        ..Row::default()
    };
    for (&v, &k) in &target {
        row.v_bytes += v.len() as u64;
        if k == 1 {
            row.u1_words += 1;
            row.u1_bytes += v.len() as u64;
        }
    }
    let ref_dict = |j: usize| {
        let r = &texts[j].0;
        let r2 = doubled(r);
        dict(&r2, &words(r, w))
    };
    let prevs: Vec<HashSet<Vec<u8>>> = (1..=4)
        .filter(|&d| i >= d)
        .map(|d| ref_dict(i - d))
        .collect();
    assert!(!prevs.is_empty(), "target block {i} has no previous block");
    row.prev = coverage(&target, &[&prevs[0]]);
    let all: Vec<&HashSet<Vec<u8>>> = prevs.iter().collect();
    row.prev4 = coverage(&target, &all);
    row.control_block = (i + nb / 2) % nb;
    let control = ref_dict(row.control_block);
    row.control = coverage(&target, &[&control]);
    let mut lin: HashMap<&[u8], u64> = HashMap::new();
    for (q, l) in linear_words(t, texts[i].1, w) {
        row.lin_occ += 1;
        *lin.entry(&t2[q..q + l]).or_insert(0) += 1;
    }
    row.lin_v = lin.len() as u64;
    row.lin_v_bytes = lin.keys().map(|v| v.len() as u64).sum();
    row.lin_prev_bytes = coverage(&lin, &[&prevs[0]]).bytes;
    row.lin_control_bytes = coverage(&lin, &[&control]).bytes;
    row
}

fn w_str(w: u32) -> String {
    let mut s = String::new();
    for b in [(w >> 16) as u8, (w >> 8) as u8, w as u8] {
        if b.is_ascii_graphic() {
            s.push(b as char);
        } else {
            let _ = write!(s, "\\x{b:02x}");
        }
    }
    s
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(
        args.len() == 4 && args[1] == "run",
        "usage: run WIKIDATA.bz2 OUT_DIR"
    );
    let out_dir = Path::new(&args[3]);
    std::fs::create_dir_all(out_dir).unwrap();
    let blocks = load_all(&args[2]);
    let admitted: Vec<usize> = (0..blocks.len()).filter(|&i| blocks[i].2).collect();
    let targets = &admitted[TRAIN_SPLIT_BLOCKS..];
    assert_eq!(targets.len(), EXPECTED_HELDOUT_BLOCKS);
    eprintln!(
        "{} blocks, {} admitted, {} targets",
        blocks.len(),
        admitted.len(),
        targets.len()
    );
    let texts: Vec<(Vec<u8>, usize)> = blocks.iter().map(|b| text_of(&b.0, b.1)).collect();
    drop(blocks);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(vec![None; targets.len()]);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if k >= targets.len() {
                    break;
                }
                let r = process(&texts, targets[k]);
                results.lock().unwrap()[k] = Some(r);
            });
        }
    });
    let rows: Vec<Row> = results
        .into_inner()
        .unwrap()
        .into_iter()
        .map(Option::unwrap)
        .collect();
    let sum = |f: &dyn Fn(&Row) -> u64| rows.iter().map(f).sum::<u64>();
    let (sn, so, sv) = (sum(&|r| r.n), sum(&|r| r.occ), sum(&|r| r.v));
    let (lo, lv) = (sum(&|r| r.lin_occ), sum(&|r| r.lin_v));
    let mut s = String::new();
    let _ = writeln!(
        s,
        "blocks {} admitted {} targets {}",
        texts.len(),
        admitted.len(),
        rows.len()
    );
    let _ = writeln!(s, "E0 sum n {sn} (expected {EXPECTED_SUM_N})");
    let _ = writeln!(s, "continuity cyclic occurrences {so} (expected k_i {EXPECTED_K_I}); cyclic distinct words {sv}");
    let _ = writeln!(s, "continuity linear occurrences {lo} (expected {EXPECTED_OCC}) distinct words {lv} (expected {EXPECTED_V})");
    let gate = sn == EXPECTED_SUM_N && so == EXPECTED_K_I && lo == EXPECTED_OCC && lv == EXPECTED_V;
    let _ = writeln!(s, "gate E: {}", if gate { "PASS" } else { "FAIL" });
    let mut tsv = String::from(
        "block\tn\tw\tocc\tV\tV_bytes\tU1_words\tU1_bytes\tprev_bytes\tprev_occ\tprev_u1\tprev4_bytes\tprev4_occ\tprev4_u1\tcontrol_block\tcontrol_bytes\tcontrol_occ\tcontrol_u1\n",
    );
    for r in &rows {
        let _ = writeln!(
            tsv,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            r.block,
            r.n,
            w_str(r.w),
            r.occ,
            r.v,
            r.v_bytes,
            r.u1_words,
            r.u1_bytes,
            r.prev.bytes,
            r.prev.occ,
            r.prev.u1,
            r.prev4.bytes,
            r.prev4.occ,
            r.prev4.u1,
            r.control_block,
            r.control.bytes,
            r.control.occ,
            r.control.u1
        );
    }
    std::fs::write(out_dir.join("heldout_blocks.tsv"), &tsv).unwrap();
    if gate {
        let vb = sum(&|r| r.v_bytes) as f64;
        let oc = so as f64;
        let ub = sum(&|r| r.u1_bytes) as f64;
        let _ = writeln!(
            s,
            "V bytes {} U1 bytes {} ({:.4} n)",
            vb,
            ub,
            ub / sn as f64
        );
        for (name, get) in [
            ("prev", &(|r: &Row| r.prev.clone()) as &dyn Fn(&Row) -> Cov),
            ("prev4", &|r: &Row| r.prev4.clone()),
            ("control", &|r: &Row| r.control.clone()),
        ] {
            let b = rows.iter().map(|r| get(r).bytes).sum::<u64>() as f64;
            let o = rows.iter().map(|r| get(r).occ).sum::<u64>() as f64;
            let u = rows.iter().map(|r| get(r).u1).sum::<u64>() as f64;
            let mut per: Vec<f64> = rows
                .iter()
                .map(|r| get(r).bytes as f64 / r.v_bytes as f64)
                .collect();
            per.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let _ =
                writeln!(
                s,
                "{name}: cov_bytes {:.4} cov_occ {:.4} cov_u1 {:.4} median_block_cov_bytes {:.4}",
                b / vb, o / oc, u / ub, per[per.len() / 2]
            );
        }
        let cb = |f: &dyn Fn(&Row) -> u64| rows.iter().map(f).sum::<u64>() as f64 / vb;
        let p = cb(&|r| r.prev.bytes);
        let c = cb(&|r| r.control.bytes);
        let lvb = sum(&|r| r.lin_v_bytes) as f64;
        let _ = writeln!(
            s,
            "linear (reported only): cov_bytes prev {:.4} control {:.4}",
            sum(&|r| r.lin_prev_bytes) as f64 / lvb,
            sum(&|r| r.lin_control_bytes) as f64 / lvb
        );
        let material = p >= 0.25 && p - c >= 0.10;
        let _ = writeln!(
            s,
            "decision: cov_bytes(prev) {:.4} (>= 0.25: {}), minus control {:.4} (>= 0.10: {}) -> {}",
            p, p >= 0.25, p - c, p - c >= 0.10,
            if material { "MATERIAL" } else { "STOP" }
        );
    }
    std::fs::write(out_dir.join("summary.txt"), &s).unwrap();
    print!("{s}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cyclic_and_linear_words() {
        let t = b"abXabYYab".to_vec();
        let w = (u32::from(b'a') << 16) | (u32::from(b'b') << 8) | u32::from(b'X');
        assert_eq!(
            top3(&t),
            (u32::from(b'X') << 16) | (u32::from(b'a') << 8) | u32::from(b'b')
        );
        let ab = (u32::from(b'a') << 16) | (u32::from(b'b') << 8);
        let t2 = doubled(&t);
        let spell = |ws: Vec<(usize, usize)>| -> Vec<Vec<u8>> {
            ws.into_iter().map(|(q, l)| t2[q..q + l].to_vec()).collect()
        };
        // 3-gram "abX" occurs once: the whole cycle is one word.
        assert_eq!(spell(words(&t, w)), vec![b"abXabYYab".to_vec()]);
        // "ab?" grams: use "abY" (once) and check the linear split at start 1.
        let aby = ab | u32::from(b'Y');
        assert_eq!(spell(words(&t, aby)), vec![b"abYYababX".to_vec()]);
        assert_eq!(
            spell(linear_words(&t, 1, aby)),
            vec![b"bX".to_vec(), b"abYYaba".to_vec()]
        );
        // Linear start on an occurrence: no head piece.
        assert_eq!(spell(linear_words(&t, 3, aby)), vec![b"abYYababX".to_vec()]);
    }

    #[test]
    fn text_of_inverts_a_bwt() {
        // BWT of "banana" rotations sorted: abanan, anaban, ananab, banana, nabana, nanaba.
        let l = b"nnbaaa".to_vec();
        let (t, start) = text_of(&l, 3);
        let lin: Vec<u8> = (0..t.len()).map(|k| t[(start + k) % t.len()]).collect();
        assert_eq!(lin, b"banana".to_vec());
    }
}
