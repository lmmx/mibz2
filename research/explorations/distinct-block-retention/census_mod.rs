//! Injected into a scratch copy of the crate only (census.py): per-block production route,
//! the open kernel's own construction counts (forced on refused run-route blocks), and the
//! retained-row breakdown by run width, word length (induction outcome) and content.
use crate::{bwt, open, runs, Kernels};

pub const WBINS: [u32; 5] = [1, 2, 4, 8, 16]; // thin run width upper bounds: 1, 2, 3-4, 5-8, 9-16
pub const TBINS: [u32; 4] = [32, 127, 1023, u32::MAX]; // thick: 17-32, 33-127, 128-1023, 1024+
pub const LBINS: [usize; 6] = [1, 2, 4, 8, 16, usize::MAX]; // word length: 1,2,3-4,5-8,9-16,>16

#[derive(Default, Clone, Debug)]
pub struct Row {
    pub takes_runs: bool,
    pub n: usize,
    pub out_bytes: usize,
    pub huff_syms: usize,
    pub mtf_runs: usize,
    pub records: usize,
    pub route: &'static str,
    pub kc: open::Counts,
    pub m: u64,
    pub strips: u64,
    pub thin_runs: [u64; 5],
    pub thin_rows: [u64; 5],
    pub thick_runs: [u64; 4],
    pub thick_rows: [u64; 4],
    pub word_rows: [u64; 6],
    pub word_bytes: [u64; 6],
    /// retained rows whose word ends by re-entering a thin run of width 1 / 2-16 (successor class)
    pub succ_w1: u64,
    /// literal rows (word length 1) whose successor is in the same-width class as themselves
    pub nonascii: u64,
    pub digits: u64,
    pub ok: bool,
    /// per JSON field class: (text bytes, retained rows, literal rows) attributed by text position
    pub fields: std::collections::BTreeMap<String, [u64; 3]>,
}

/// The JSON field of every text byte: the key whose value holds it ("k:<key>" for keys,
/// "s" for structure), with string values and numbers apart ("<key>" / "<key>#num").
fn field_classes(t: &[u8]) -> (Vec<u16>, Vec<String>) {
    let mut names: Vec<String> = Vec::new();
    let mut ids = std::collections::HashMap::new();
    let mut id = |s: String, names: &mut Vec<String>| -> u16 {
        *ids.entry(s.clone()).or_insert_with(|| {
            names.push(s);
            (names.len() - 1) as u16
        })
    };
    let mut cls = vec![0u16; t.len()];
    let s_struct = id("s".into(), &mut names);
    let mut key = String::from("?");
    let mut i = 0;
    while i < t.len() {
        let c = t[i];
        if c == b'"' {
            let mut j = i + 1;
            while j < t.len() && t[j] != b'"' {
                j += if t[j] == b'\\' { 2 } else { 1 };
            }
            let j = j.min(t.len() - 1);
            let mut q = j + 1;
            while q < t.len() && t[q] == b' ' {
                q += 1;
            }
            let is_key = q < t.len() && t[q] == b':';
            let name = if is_key {
                let k = String::from_utf8_lossy(&t[i + 1..j]).into_owned();
                key = if k.len() > 24 || k.starts_with('P') && k[1..].bytes().all(|b| b.is_ascii_digit()) || k.contains("wiki") || k.len() <= 3 && k.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') {
                    // property ids, site keys and language keys as one class each
                    if k.starts_with('P') { "<Pid>".into() } else if k.contains("wiki") { "<site>".into() } else { "<lang>".into() }
                } else {
                    k
                };
                format!("k:{key}")
            } else {
                key.clone()
            };
            let c = id(name, &mut names);
            cls[i..=j].iter_mut().for_each(|x| *x = c);
            i = j + 1;
        } else if c.is_ascii_digit() || c == b'-' || c == b'+' {
            let mut j = i;
            while j < t.len() && (t[j].is_ascii_digit() || b"-+.eE".contains(&t[j])) {
                j += 1;
            }
            let c = id(format!("{key}#num"), &mut names);
            cls[i..j].iter_mut().for_each(|x| *x = c);
            i = j;
        } else {
            cls[i] = s_struct;
            i += 1;
        }
    }
    (cls, names)
}

fn bin<T: PartialOrd + Copy>(b: &[T], x: T) -> usize {
    b.iter().position(|&u| x <= u).unwrap()
}

#[derive(Default)]
pub struct Ctx {
    kern: open::Kernel,
    r: runs::Runs,
}

pub fn block(b: &crate::block::Symbols, k: Kernels, ctx: &mut Ctx) -> Option<Row> {
    let (kern, r) = (&mut ctx.kern, &mut ctx.r);
    let mut row = Row { huff_syms: b.syms.len(), ..Row::default() };
    row.takes_runs = runs::takes_runs(b);
    if !row.takes_runs {
        row.route = "column";
        return Some(row);
    }
    let n = runs::front(b, r, k).ok()?;
    let p = b.orig_ptr;
    if p as usize >= n || n > 900_000 {
        return None;
    }
    row.n = n;
    let recs = r.records().to_vec();
    row.records = recs.len();
    let inj = r.is_injective();
    let mut out = Vec::new();
    row.route = match open::OpenCells::cap(recs.len(), n, p) {
        None => "runs_segmented",
        Some(cap) => {
            // exactly OpenCells::invert_runs: within_cap first in the dense band outside the
            // lazy density, then the kernel's own first pass against the cap
            let pre = !(cap.m != u32::MAX && !crate::cells::lazy_counts_admit(recs.len(), n))
                || open::within_cap(&recs, p, open::LIMIT, cap);
            let admitted = pre
                && kern.try_run_with::<true, true>(&recs, inj, n, p, open::LIMIT, cap, &mut out, k.avx2).is_some();
            if !admitted { "cap_reject" } else if cap.m == u32::MAX { "open_outright" } else { "open_dense" }
        }
    };
    out.clear();
    row.kc = kern
        .try_run_with::<true, true>(&recs, inj, n, p, open::LIMIT, open::Cap::NONE, &mut out, k.avx2)
        .expect("forced");
    // check against Segmented
    let mut seg_out = Vec::new();
    let mut seg = bwt::Segmented::default();
    assert!(bwt::InverseBwt::invert_runs(&mut seg, r, n, p, &mut seg_out, k));
    row.ok = seg_out == out;
    // L column, maximal runs, retained set
    let mut l = Vec::with_capacity(n);
    let mut counts = [0u32; 256];
    for &rec in &recs {
        let c = (rec >> 8) as u8;
        let w = (rec & 0xFF) as usize;
        l.extend(std::iter::repeat(c).take(w));
        counts[c as usize] += w as u32;
    }
    let mut kept = vec![0u8; n]; // 0 = eliminated, else thin width class + 1 (p in thick: 6)
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && l[j] == l[i] {
            j += 1;
        }
        let w = (j - i) as u32;
        row.mtf_runs += 1;
        if w <= 16 {
            let c = bin(&WBINS, w);
            row.thin_runs[c] += 1;
            row.thin_rows[c] += w as u64;
            kept[i..j].iter_mut().for_each(|x| *x = c as u8 + 1);
        } else {
            let c = bin(&TBINS, w);
            row.thick_runs[c] += 1;
            row.thick_rows[c] += w as u64;
            if (p as usize) >= i && (p as usize) < j {
                kept[p as usize] = 6;
                row.strips += u64::from(p as usize > i) + u64::from((p as usize) + 1 < j);
            } else {
                row.strips += 1;
            }
        }
        i = j;
    }
    row.m = kept.iter().filter(|&&x| x != 0).count() as u64;
    // psi: F row -> L position
    let mut base = [0u32; 256];
    let mut acc = 0;
    for c in 0..256 {
        base[c] = acc;
        acc += counts[c];
    }
    let mut psi = vec![0u32; n];
    for (pos, &c) in l.iter().enumerate() {
        psi[base[c as usize] as usize] = pos as u32;
        base[c as usize] += 1;
    }
    for r0 in 0..n {
        if kept[r0] == 0 {
            continue;
        }
        let mut len = 1usize;
        let mut q = psi[r0] as usize;
        while kept[q] == 0 {
            len += 1;
            q = psi[q] as usize;
        }
        let c = bin(&LBINS, len);
        row.word_rows[c] += 1;
        row.word_bytes[c] += len as u64;
        row.succ_w1 += u64::from(kept[q] == 1);
    }
    // attribution: row psi^(i+1)(p) carries text[i] as its L byte
    {
        let (cls, names) = field_classes(&out);
        let mut acc = vec![[0u64; 3]; names.len()];
        let mut x = psi[p as usize] as usize;
        for i in 0..n {
            let a = &mut acc[cls[i] as usize];
            a[0] += 1;
            if kept[x] != 0 {
                a[1] += 1;
                // literal: the next row in text order is retained too
                a[2] += u64::from(kept[psi[x] as usize] != 0);
            }
            x = psi[x] as usize;
        }
        for (k, v) in names.into_iter().zip(acc) {
            row.fields.insert(k, v);
        }
    }
    // RLE1 and content of the decoded block
    let (mut o, mut j) = (0usize, 0usize);
    while j < out.len() {
        let c = out[j];
        let mut e = j + 1;
        while e < out.len() && e - j < 4 && out[e] == c {
            e += 1;
        }
        if e - j == 4 && e < out.len() {
            o += 4 + out[e] as usize;
            j = e + 1;
        } else {
            o += 1;
            j += 1;
        }
    }
    row.out_bytes = o;
    row.nonascii = out.iter().filter(|&&c| c >= 0x80).count() as u64;
    row.digits = out.iter().filter(|c| c.is_ascii_digit()).count() as u64;
    Some(row)
}
