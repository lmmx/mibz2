//! An untimed dependency census. All new observation code is safe Rust.
use std::path::Path;

#[derive(Default, Debug)]
struct Audit {
    equal: u64,
    unequal: u64,
    certified: u64,
    alias_ts: u64,
    alias_bs: u64,
    alias_fresh: u64,
    changed: u64,
    changed_fields: [u64; 4],
    witness: Option<(usize, [u8; 24], [u8; 24])>,
}

struct Probe {
    s: usize,
    bytes: [u8; 24],
    certified: bool,
}

/// Sufficient and constant-space certificate; a future kernel must charge the
/// comparisons, branch, live snapshot and any register spills.
fn can_overlap(s: usize, ts: usize, bs: usize, fresh: usize) -> bool {
    s != ts && s != bs && s != fresh
}

fn slot(buf: &[u8], at: usize) -> [u8; 24] {
    buf[at..at + 24].try_into().unwrap()
}

impl Audit {
    #[allow(clippy::too_many_arguments)]
    fn before(
        &mut self,
        buf: &[u8],
        na: usize,
        nb: usize,
        ra: u64,
        rb: u64,
        ts: usize,
        bs: usize,
        ft: usize,
        fb: usize,
    ) -> Option<Probe> {
        if ra == rb {
            self.equal += 1;
            return None;
        }
        self.unequal += 1;
        let (s, fresh) = if ra > rb { (nb, fb) } else { (na, ft) };
        self.alias_ts += u64::from(s == ts);
        self.alias_bs += u64::from(s == bs);
        self.alias_fresh += u64::from(s == fresh);
        let certified = can_overlap(s, ts, bs, fresh);
        self.certified += u64::from(certified);
        Some(Probe {
            s,
            bytes: slot(buf, s),
            certified,
        })
    }

    fn after(&mut self, buf: &[u8], probe: Option<Probe>) {
        let probe = probe.expect("after is called only on unequal steps");
        let after = slot(buf, probe.s);
        let changed = probe.bytes != after;
        assert!(!probe.certified || !changed, "certified read changed");
        self.changed += u64::from(changed);
        for (i, (lo, hi)) in [(0, 4), (4, 8), (8, 16), (16, 24)].into_iter().enumerate() {
            self.changed_fields[i] += u64::from(probe.bytes[lo..hi] != after[lo..hi]);
        }
        if changed && self.witness.is_none() {
            self.witness = Some((probe.s, probe.bytes, after));
        }
    }

    fn report(&self, family: &str, case: usize, n: usize) {
        println!(
            "{family}\t{case}\t{n}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.equal,
            self.unequal,
            self.certified,
            self.alias_ts,
            self.alias_bs,
            self.alias_fresh,
            self.changed,
            self.changed_fields[0],
            self.changed_fields[1],
            self.changed_fields[2],
            self.changed_fields[3]
        );
    }
}

#[allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]
mod reference {
    include!(concat!(env!("OUT_DIR"), "/rauzy_kernel.rs"));
    #[derive(Default)]
    pub struct Cells(Kernel);
    impl Cells {
        pub fn decode(&mut self, column: &[u8], p: u32) -> (Vec<u8>, (u32, u32, u64)) {
            let mut recs = Vec::new();
            records(column, &mut recs);
            self.0.slots(column.len(), &recs, p);
            let result = self.0.induce_cells::<true>();
            let mut out = vec![0; column.len()];
            self.0
                .write_cells(result.0, result.1, column.len(), &mut out);
            (out, result)
        }
    }
}

#[allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]
mod observed {
    include!(concat!(env!("OUT_DIR"), "/observed_kernel.rs"));
    #[derive(Default)]
    pub struct Cells(Kernel);
    impl Cells {
        pub fn decode(
            &mut self,
            column: &[u8],
            p: u32,
            audit: &mut super::Audit,
        ) -> (Vec<u8>, (u32, u32, u64)) {
            let mut recs = Vec::new();
            records(column, &mut recs);
            self.0.slots(column.len(), &recs, p);
            let result = self.0.observe_cells::<true>(audit);
            // Complement the reference bytes so incomplete writes are detected.
            let mut counts = [0u32; 256];
            for &c in column {
                counts[c as usize] += 1;
            }
            let mut tt = TVector::new();
            build(column, &counts, &mut tt);
            let mut oracle = Vec::new();
            walk(&tt, p, &mut oracle);
            let mut out: Vec<u8> = oracle.iter().map(|x| !x).collect();
            self.0
                .write_cells(result.0, result.1, column.len(), &mut out);
            assert_eq!(out, oracle, "observed Cells differs from Plain walk");
            (out, result)
        }
    }
}

fn compare(
    column: &[u8],
    p: u32,
    reference: &mut reference::Cells,
    observed: &mut observed::Cells,
    audit: &mut Audit,
) {
    let (want, rt) = reference.decode(column, p);
    let (got, ot) = observed.decode(column, p, audit);
    assert_eq!(got, want, "original Cells byte mismatch");
    assert_eq!(ot, rt, "original Cells tuple mismatch");
}

fn synthetic() {
    let mut reference = reference::Cells::default();
    let mut observed = observed::Cells::default();
    for (alphabet, max_len) in [(2u32, 9u32), (3, 6)] {
        let mut audit = Audit::default();
        let mut cases = 0;
        for n in 1..=max_len {
            for code in 0..alphabet.pow(n) {
                let mut k = code;
                let column: Vec<u8> = (0..n)
                    .map(|_| {
                        let c = (k % alphabet) as u8;
                        k /= alphabet;
                        c
                    })
                    .collect();
                for p in 0..n {
                    let had_witness = audit.witness.is_some();
                    compare(&column, p, &mut reference, &mut observed, &mut audit);
                    if !had_witness && audit.witness.is_some() {
                        eprintln!("first alias witness alphabet={alphabet} column={column:?} p={p} slot/before/after={:?}", audit.witness);
                    }
                    cases += 1;
                }
            }
        }
        audit.report(&format!("exhaustive-{alphabet}"), cases, max_len as usize);
    }
    let mut seed = 0x4d595df4d0f33173u64;
    let mut audit = Audit::default();
    let mut cases = 0;
    for n in [1, 2, 3, 16, 127, 1024, 8192] {
        for kind in 0..4 {
            let column: Vec<u8> = (0..n)
                .map(|i| match kind {
                    0 => 65,
                    1 => (i % 7) as u8,
                    2 => ((i / 23) % 13) as u8,
                    _ => {
                        seed ^= seed << 13;
                        seed ^= seed >> 7;
                        seed ^= seed << 17;
                        seed as u8
                    }
                })
                .collect();
            for p in [0, n / 2, n - 1] {
                compare(&column, p as u32, &mut reference, &mut observed, &mut audit);
                cases += 1;
            }
        }
    }
    audit.report("deterministic", cases, 8192);
}

fn corpus(path: &Path) {
    use mibz2::stream::{Event, Scanner, SliceSource};
    let data = std::fs::read(path).unwrap();
    let mut scanner = Scanner::new(SliceSource(&data));
    let (mut ll, mut syms, mut counts) = (Vec::new(), Vec::new(), [0u32; 256]);
    let mut reference = reference::Cells::default();
    let mut observed = observed::Cells::default();
    let kernels = mibz2::Kernels::detect();
    let mut blocks = 0;
    let family = path.file_stem().unwrap().to_str().unwrap();
    while let Event::Block { symbols: b, .. } = scanner.next(std::mem::take(&mut syms)).unwrap() {
        mibz2::mtf::mtf(&b, &mut ll, &mut counts, kernels).unwrap();
        let mut audit = Audit::default();
        compare(&ll, b.orig_ptr, &mut reference, &mut observed, &mut audit);
        audit.report(family, blocks, ll.len());
        syms = b.syms;
        blocks += 1;
    }
    assert!(blocks > 0);
}

fn main() {
    println!("family\tcase\trows\tequal\tunequal\tcertified\talias_ts\talias_bs\talias_fresh\tchanged\tchanged_prev\tchanged_width\tchanged_word\tchanged_other");
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["--synthetic"] {
        synthetic();
    } else {
        assert!(!args.is_empty());
        for path in args {
            corpus(Path::new(&path));
        }
    }
}
