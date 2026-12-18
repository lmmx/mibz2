//! xform: what-if transforms of `dstl 1` access logs (research/projectors/FORMAT.md). A log goes
//! in, a log comes out, and any projector (footprint, cache, latency) reads the result. Like the
//! projectors, it knows nothing of the code that made a log: every transform is stated in terms
//! of stages, regions, address ranges and access kinds.
//!
//!   xform clusters LOG [GAP]        address clusters (runs of touched lines with gaps < GAP bytes,
//!                                   default 1 MiB): lines, loads and stores per stage; for logs
//!                                   without regions (Valgrind Lackey's)
//!   xform apply LOG OUT OP...       apply the operations in order and write the result
//!   xform cat OUT LOG...            one log after another, on one core (stages merged by name,
//!                                   regions replaced by one covering the address space)
//!   xform count LOG [SEL]           records, loads, stores, bytes, lines of the selection
//!   xform zipq OUT A B Q            (reconcile-screens) `zip` in turns of Q records of each
//!   xform zip OUT A B [OFFSET]      two logs interleaved one record each in turn on one core (two
//!                                   blocks' walks in one thread); B's addresses moved up by OFFSET
//!                                   (hex, default 0x100000000000) so the blocks' buffers are apart
//!
//! OP (SEL selects records; see below):
//!   drop:SEL           the records disappear: a pass removed, or a value kept in a register. A
//!                      record that depended on a dropped load depends on what that load did
//!   ring:SEL:BYTES     addresses folded into a ring of BYTES at the selection's base: a buffer
//!                      reused in place of a whole array (an output tile, a streaming consumer)
//!   move:SEL:0xBASE    addresses moved, offsets kept, to a new base: a structure placed in its
//!                      own buffer (or onto another, to merge two)
//!   lines:SEL          stores coalesced: of consecutive selected stores to one line only the
//!                      first is kept, widened to the whole line (full-line or write-combined
//!                      stores: the same lines, fewer stores)
//!   stage:SEL:NAME     the records' stage renamed (to merge two passes' accounting)
//!   scale:SEL:N/D      addresses scaled about the selection's base, sizes with them (elements
//!                      N/D their size): `--scale` for part of a region (one-byte codes in a tape)
//!
//! SEL is a comma-separated list of conditions, all of which must hold:
//!   stage=A|B   kind=load|store   region=NAME   range=0xLO-0xHI   off=LO-HI (byte offsets
//!   within the named region; needs region=)   every (no condition)
use projectors::log::{Log, Rec, Region, LINE, NONE};
use std::path::Path;

fn load(p: &str) -> Log {
    Log::read(Path::new(p)).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1)
    })
}

fn write(l: &Log, path: &str) {
    use std::io::Write;
    let mut w = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    writeln!(w, "dstl 1").unwrap();
    for (k, v) in &l.meta {
        writeln!(w, "meta {k} {}", v.replace('\n', " ")).unwrap();
    }
    for r in &l.regions {
        writeln!(w, "region {} {} {:#x} {}", r.id, r.name, r.base, r.bytes).unwrap();
    }
    for (i, s) in l.stages.iter().enumerate() {
        if !s.is_empty() {
            writeln!(w, "stage {i} {s}").unwrap();
        }
    }
    writeln!(w, "records {}", l.recs.len()).unwrap();
    writeln!(w, "end").unwrap();
    for r in &l.recs {
        w.write_all(&r.addr.to_le_bytes()).unwrap();
        w.write_all(&r.dep.to_le_bytes()).unwrap();
        w.write_all(&r.size.to_le_bytes()).unwrap();
        w.write_all(&[r.kind, r.stage]).unwrap();
    }
    w.flush().unwrap();
}

fn hex(s: &str) -> u64 {
    u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or_else(|_| panic!("not hex: {s}"))
}

#[derive(Default, Clone)]
struct Sel {
    stages: Option<Vec<String>>,
    kind: Option<u8>,
    region: Option<Region>,
    range: Option<(u64, u64)>,
    off: Option<(u64, u64)>,
}

impl Sel {
    fn parse(l: &Log, s: &str) -> Sel {
        let mut sel = Sel::default();
        for c in s.split(',') {
            if c == "every" || c.is_empty() {
                continue;
            }
            let (k, v) = c
                .split_once('=')
                .unwrap_or_else(|| panic!("bad condition {c}"));
            match k {
                "stage" => sel.stages = Some(v.split('|').map(String::from).collect()),
                "kind" => {
                    sel.kind = Some(if v == "load" {
                        0
                    } else if v == "store" {
                        1
                    } else {
                        panic!("kind {v}")
                    })
                }
                "region" => {
                    sel.region = Some(
                        l.regions
                            .iter()
                            .find(|g| g.name == v)
                            .unwrap_or_else(|| panic!("no region {v}"))
                            .clone(),
                    )
                }
                "range" => {
                    let (a, b) = v.split_once('-').unwrap();
                    sel.range = Some((hex(a), hex(b)));
                }
                "off" => {
                    let (a, b) = v.split_once('-').unwrap();
                    sel.off = Some((a.parse().unwrap(), b.parse().unwrap()));
                }
                _ => panic!("unknown condition {k}"),
            }
        }
        assert!(
            sel.off.is_none() || sel.region.is_some(),
            "off= needs region="
        );
        sel
    }
    fn hit(&self, l: &Log, r: &Rec) -> bool {
        if let Some(st) = &self.stages {
            if !st.iter().any(|s| s == l.stage_name(r.stage)) {
                return false;
            }
        }
        if self.kind.is_some_and(|k| k != r.kind) {
            return false;
        }
        if let Some(g) = &self.region {
            if r.addr < g.base || r.addr >= g.base + g.bytes {
                return false;
            }
            if let Some((a, b)) = self.off {
                let o = r.addr - g.base;
                if o < a || o >= b {
                    return false;
                }
            }
        }
        if let Some((a, b)) = self.range {
            if r.addr < a || r.addr >= b {
                return false;
            }
        }
        true
    }
    /// the first byte of the selected address space, for ring and move
    fn base(&self) -> u64 {
        match (&self.region, self.off, self.range) {
            (Some(g), Some((a, _)), _) => g.base + a,
            (Some(g), None, _) => g.base,
            (None, _, Some((a, _))) => a,
            _ => panic!("ring and move need region= or range="),
        }
    }
}

/// keep the records `keep` says; a dependence on a dropped load becomes that load's own
fn retain(l: &mut Log, keep: &[bool]) {
    let mut idx = vec![NONE; l.recs.len()];
    let mut inherited = vec![NONE; l.recs.len()];
    let mut out = Vec::with_capacity(l.recs.len());
    for (i, r) in l.recs.iter().enumerate() {
        // where this record's address really came from, in the new numbering
        let dep = if r.dep == NONE {
            NONE
        } else if idx[r.dep as usize] != NONE {
            idx[r.dep as usize]
        } else {
            inherited[r.dep as usize]
        };
        if keep[i] {
            idx[i] = out.len() as u32;
            let mut r = *r;
            r.dep = dep;
            out.push(r);
        } else {
            inherited[i] = dep;
        }
    }
    l.recs = out;
}

fn apply(l: &mut Log, op: &str) {
    let parts: Vec<&str> = op.splitn(3, ':').collect();
    let (verb, sel) = (
        parts[0],
        Sel::parse(l, parts.get(1).copied().unwrap_or("every")),
    );
    match verb {
        "drop" => {
            let keep: Vec<bool> = l.recs.iter().map(|r| !sel.hit(l, r)).collect();
            retain(l, &keep);
        }
        "ring" => {
            let bytes: u64 = parts[2].parse().unwrap();
            let base = sel.base();
            let hits: Vec<bool> = l.recs.iter().map(|r| sel.hit(l, r)).collect();
            for (r, h) in l.recs.iter_mut().zip(hits) {
                if h {
                    // an access may not wrap: it starts where its offset falls in the ring
                    r.addr = base + (r.addr - base) % bytes;
                }
            }
        }
        "move" => {
            let to = hex(parts[2]);
            let base = sel.base();
            let hits: Vec<bool> = l.recs.iter().map(|r| sel.hit(l, r)).collect();
            for (r, h) in l.recs.iter_mut().zip(hits) {
                if h {
                    r.addr = to + (r.addr - base);
                }
            }
            // a moved structure leaves the region list: regions are documentation here
            l.regions = vec![Region {
                id: 0,
                name: "address-space".into(),
                base: 0,
                bytes: 1 << 62,
            }];
        }
        "lines" => {
            let mut last = u64::MAX;
            let mut keep = vec![true; l.recs.len()];
            let hits: Vec<bool> = l
                .recs
                .iter()
                .map(|r| r.kind == 1 && sel.hit(l, r))
                .collect();
            for (i, r) in l.recs.iter_mut().enumerate() {
                if !hits[i] {
                    continue;
                }
                let (a, b) = r.lines();
                if a == last && b == last {
                    keep[i] = false;
                } else {
                    last = b;
                    if a == b {
                        r.addr = a * LINE;
                        r.size = LINE as u16;
                    }
                }
            }
            retain(l, &keep);
        }
        "scale" => {
            let (n, d) = parts[2].split_once('/').unwrap();
            let (n, d): (u64, u64) = (n.parse().unwrap(), d.parse().unwrap());
            let base = sel.base();
            let hits: Vec<bool> = l.recs.iter().map(|r| sel.hit(l, r)).collect();
            for (r, h) in l.recs.iter_mut().zip(hits) {
                if h {
                    r.addr = base + (r.addr - base) * n / d;
                    r.size = ((u64::from(r.size) * n / d).max(1)) as u16;
                }
            }
        }
        "stage" => {
            let name = parts[2].to_string();
            let id = match l.stages.iter().position(|s| *s == name) {
                Some(i) => i as u8,
                None => {
                    l.stages.push(name);
                    (l.stages.len() - 1) as u8
                }
            };
            let hits: Vec<bool> = l.recs.iter().map(|r| sel.hit(l, r)).collect();
            for (r, h) in l.recs.iter_mut().zip(hits) {
                if h {
                    r.stage = id;
                }
            }
        }
        _ => panic!("unknown op {verb}"),
    }
    l.meta.push(("xform".into(), op.to_string()));
}

fn count(l: &Log, sel: &Sel) -> (u64, u64, u64, u64, u64) {
    let (mut n, mut ld, mut st, mut bytes) = (0u64, 0u64, 0u64, 0u64);
    let mut lines = std::collections::HashSet::new();
    for r in &l.recs {
        if sel.hit(l, r) {
            n += 1;
            if r.is_load() {
                ld += 1
            } else {
                st += 1
            }
            bytes += u64::from(r.size);
            let (a, b) = r.lines();
            for x in a..=b {
                lines.insert(x);
            }
        }
    }
    (n, ld, st, bytes, lines.len() as u64)
}

fn clusters(l: &Log, gap: u64) {
    use std::collections::BTreeMap;
    // per line: (loads, stores) per stage
    let ns = l.stages.len();
    let mut per: BTreeMap<u64, Vec<[u64; 2]>> = BTreeMap::new();
    for r in &l.recs {
        let (a, b) = r.lines();
        for x in a..=b {
            per.entry(x).or_insert_with(|| vec![[0, 0]; ns])[usize::from(r.stage)]
                [usize::from(r.kind)] += 1;
        }
    }
    println!("cluster\tlo\thi\tKiB\tstage\tlines\tloads\tstores");
    let mut groups: Vec<(u64, u64, Vec<(u64, [u64; 2])>)> = Vec::new();
    let mut prev = None;
    for (&line, v) in &per {
        let new = prev.map_or(true, |p: u64| (line - p) * LINE > gap);
        if new {
            groups.push((line, line, vec![(0, [0, 0]); ns]));
        }
        let g = groups.last_mut().unwrap();
        g.1 = line;
        for (s, c) in v.iter().enumerate() {
            if c[0] + c[1] > 0 {
                g.2[s].0 += 1;
                g.2[s].1[0] += c[0];
                g.2[s].1[1] += c[1];
            }
        }
        prev = Some(line);
    }
    for (i, (lo, hi, v)) in groups.iter().enumerate() {
        for (s, (lines, c)) in v.iter().enumerate() {
            if *lines > 0 {
                println!(
                    "{i}\t{:#x}\t{:#x}\t{:.1}\t{}\t{}\t{}\t{}",
                    lo * LINE,
                    (hi + 1) * LINE,
                    ((hi - lo + 1) * LINE) as f64 / 1024.0,
                    l.stages[s],
                    lines,
                    c[0],
                    c[1]
                );
            }
        }
    }
}

fn cat(paths: &[String]) -> Log {
    let mut out = Log {
        meta: vec![],
        regions: vec![Region {
            id: 0,
            name: "address-space".into(),
            base: 0,
            bytes: 1 << 62,
        }],
        stages: vec![],
        recs: vec![],
    };
    for p in paths {
        let l = load(p);
        let off = out.recs.len() as u32;
        let map: Vec<u8> = l
            .stages
            .iter()
            .map(|s| match out.stages.iter().position(|t| t == s) {
                Some(i) => i as u8,
                None => {
                    out.stages.push(s.clone());
                    (out.stages.len() - 1) as u8
                }
            })
            .collect();
        for r in &l.recs {
            let mut r = *r;
            r.dep = if r.dep == NONE { NONE } else { r.dep + off };
            r.stage = map[usize::from(r.stage)];
            out.recs.push(r);
        }
        out.meta.push(("part".into(), p.clone()));
    }
    out
}

fn zip(a: &Log, b: &Log, off: u64) -> Log {
    zipq(a, b, off, 1)
}

/// reconcile-screens: `zip` in turns of `q` records of each log (q = 1 is `zip`)
fn zipq(a: &Log, b: &Log, off: u64, q: usize) -> Log {
    let mut out = Log {
        meta: vec![(
            "zip".into(),
            "two logs interleaved one record each in turn".into(),
        )],
        regions: vec![Region {
            id: 0,
            name: "address-space".into(),
            base: 0,
            bytes: 1 << 62,
        }],
        stages: a.stages.clone(),
        recs: vec![],
    };
    let smap: Vec<u8> = b
        .stages
        .iter()
        .map(|s| match out.stages.iter().position(|t| t == s) {
            Some(i) => i as u8,
            None => {
                out.stages.push(s.clone());
                (out.stages.len() - 1) as u8
            }
        })
        .collect();
    let (mut ia, mut ib) = (vec![NONE; a.recs.len()], vec![NONE; b.recs.len()]);
    let (mut i, mut j) = (0usize, 0usize);
    while i < a.recs.len() || j < b.recs.len() {
        for _ in 0..q {
        if i < a.recs.len() {
            let mut r = a.recs[i];
            r.dep = if r.dep == NONE {
                NONE
            } else {
                ia[r.dep as usize]
            };
            ia[i] = out.recs.len() as u32;
            out.recs.push(r);
            i += 1;
        }
        }
        for _ in 0..q {
        if j < b.recs.len() {
            let mut r = b.recs[j];
            r.dep = if r.dep == NONE {
                NONE
            } else {
                ib[r.dep as usize]
            };
            r.addr += off;
            r.stage = smap[usize::from(r.stage)];
            ib[j] = out.recs.len() as u32;
            out.recs.push(r);
            j += 1;
        }
        }
    }
    out
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("clusters") => clusters(
            &load(&a[2]),
            a.get(3).map_or(1 << 20, |g| g.parse().unwrap()),
        ),
        Some("apply") => {
            let mut l = load(&a[2]);
            for op in &a[4..] {
                apply(&mut l, op);
            }
            write(&l, &a[3]);
        }
        Some("cat") => write(&cat(&a[3..]), &a[2]),
        Some("zip") => write(
            &zip(
                &load(&a[3]),
                &load(&a[4]),
                a.get(5).map_or(1 << 44, |o| hex(o)),
            ),
            &a[2],
        ),
        Some("zipq") => write(
            &zipq(
                &load(&a[3]),
                &load(&a[4]),
                1 << 44,
                a[5].parse().unwrap(),
            ),
            &a[2],
        ),
        Some("count") => {
            let l = load(&a[2]);
            let sel = Sel::parse(&l, a.get(3).map_or("every", |s| s.as_str()));
            let (n, ld, st, b, lines) = count(&l, &sel);
            println!("records\t{n}\nloads\t{ld}\nstores\t{st}\nbytes\t{b}\nlines\t{lines}");
        }
        _ => {
            eprintln!("usage: xform clusters|apply|cat|count ... (see src/main.rs)");
            std::process::exit(2);
        }
    }
}
