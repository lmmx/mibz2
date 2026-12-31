//! Partial demand projection on actual rank, band and link values.
//! The model boundary, approximations and controls are in README.md.
#![forbid(unsafe_code)]
use std::{
    collections::HashMap,
    env, fs,
    io::{BufWriter, Write},
    path::Path,
};
const REG: usize = 1 << 23;
const SYM: usize = REG;
const Q: usize = 2 * REG;
const EDGE: usize = 3 * REG;
const DICT: usize = 4 * REG;
const OUT: usize = 5 * REG;
const AUX: usize = 6 * REG;
const NONE: u32 = u32::MAX;
const STAGES: [&str; 11] = [
    "symbols", "front", "induce", "wire", "chase", "pages", "evac", "spell", "crc", "lf",
    "assemble",
];
struct Trace(Vec<u8>);
impl Trace {
    fn op(&mut self, s: u8, addr: usize, size: usize, store: bool, dep: u32) -> u32 {
        assert!((1..=u16::MAX as usize).contains(&size));
        let index = u32::try_from(self.0.len() / 16).unwrap();
        self.0.extend((addr as u64).to_le_bytes());
        self.0.extend(dep.to_le_bytes());
        self.0.extend((size as u16).to_le_bytes());
        self.0.extend([u8::from(store), s]);
        index
    }
    fn region(&mut self, s: u8, addr: usize, n: usize, store: bool) {
        for offset in (0..n).step_by(64) {
            self.op(s, addr + offset, 64.min(n - offset), store, NONE);
        }
    }
    fn save(&self, to: &Path, kind: &str, block: usize) {
        let mut f = BufWriter::new(fs::File::create(to).unwrap());
        writeln!(f,"dstl 1\nmeta source 139e39d3 verified reader, partial replay.rs model\nmeta sample {kind} block {block}\nmeta model synthetic aligned regions, logical spans, raw cursor, no stacks or prefetch").unwrap();
        for (i, r) in ["symbols", "queue", "links", "dictionary", "out", "scratch"]
            .iter()
            .enumerate()
        {
            writeln!(f, "region {i} {r} {:#x} {REG}", (i + 1) * REG).unwrap()
        }
        for (i, s) in STAGES.iter().enumerate() {
            writeln!(f, "stage {i} {s}").unwrap()
        }
        writeln!(f, "records {}\nend", self.0.len() / 16).unwrap();
        f.write_all(&self.0).unwrap();
        f.flush().unwrap();
    }
}
fn words(d: &[u8]) -> Vec<usize> {
    d.chunks_exact(4)
        .map(|a| u32::from_le_bytes(a.try_into().unwrap()) as usize)
        .collect()
}
type Row<'a> = HashMap<&'a str, usize>;
fn front(t: &mut Trace, r: &Row, src: &Path, links: &[usize], bands: &[u8], wire: usize) {
    let ops = fs::read(src.with_extension("queue")).unwrap();
    let mut chunk = [0; 256];
    let mut offset = [1008; 256];
    let mut slots = vec![vec![]; 256];
    let mut space = 0;
    let mut rank = 0;
    let mut writes = 0;
    t.region(1, SYM, r["syms"], false);
    t.region(1, AUX, r["bitmaps"], true);
    for op in ops.chunks_exact(2) {
        let a = op[0] as usize;
        let mut left = op[1] as usize;
        while left > 0 {
            if offset[a] == 1008 {
                chunk[a] = space;
                space += 2048;
                offset[a] = 0;
            }
            let base = Q + chunk[a] + 2 * offset[a];
            t.op(1, base, 32, true, NONE);
            writes += 32;
            let n = left.min(1008 - offset[a]);
            for j in 0..n {
                slots[a].push((base + 2 * j, rank + j));
            }
            offset[a] += n;
            left -= n;
            rank += n;
        }
    }
    assert_eq!(space, r["queued_bytes"]);
    assert_eq!(writes, r["issued"]);
    assert_eq!(rank, r["m"]);
    t.region(1, AUX + (1 << 19), 12 * r["strips"], true);
    t.region(2, AUX + (1 << 19), 12 * r["strips"], false);
    t.region(2, EDGE, 20 * r["strips"] + r["node_bytes"], true);
    t.region(2, Q + space, r["tape"], true);
    t.region(2, DICT, r["dict_bytes"], true);
    t.region(2, AUX + (1 << 20), 8 * r["bands"], true);
    let mut stream = slots.into_iter().flatten();
    let mut k = 0;
    for (i, v) in bands.chunks_exact(8).enumerate() {
        let band = u64::from_le_bytes(v.try_into().unwrap());
        let end = (band & 0xfffff) as usize;
        let dst = ((band >> 20) & 0xfffff) as usize;
        let high = ((band >> 40) as usize) << r["bits"];
        t.op(3, AUX + (1 << 20) + i * 8, 8, false, NONE);
        for j in 0..end - k {
            let (loc, rank) = stream.next().unwrap();
            assert_eq!(links[dst + j], high | rank);
            t.op(3, loc, 2, false, NONE);
            t.op(3, wire + 4 * (dst + j), 4, true, NONE);
        }
        k = end;
    }
    assert!(stream.next().is_none());
}
#[derive(Default)]
struct Page {
    addr: usize,
    words: Vec<usize>,
}
fn rank(r: &Row, src: &Path, kind: &str) -> Trace {
    let retire = kind != "stock";
    let overlay = kind == "overlay";
    if overlay {
        assert!(4 * r["m"] <= r["n"] + 16);
    }
    let wire = if overlay { OUT } else { EDGE };
    let mut t = Trace(vec![]);
    let (m, n, bits, mark) = (r["m"], r["n"], r["bits"], r["mark"]);
    let (raw, c) = (fs::read(src.with_extension("bin")).unwrap(), r["codes"]);
    let edges = words(&raw[..4 * m]);
    let data = 4 * m + 8 * r["bands"];
    let widths = &raw[data..data + c];
    let slots = words(&raw[data + c..data + 17 * c]);
    t.region(0, SYM, r["syms"], true);
    front(&mut t, r, src, &edges, &raw[4 * m..data], wire);
    let mut links = edges.clone();
    let mut head = [0; 96];
    let mut at = [0; 96];
    for i in 0..96 {
        let a = (mark + i * m / 96) % m;
        head[i] = links[a];
        at[i] = a;
        links[a] = (65535 << bits) | a;
        t.op(4, wire + 4 * a, 4, false, NONE);
        t.op(4, wire + 4 * a, 4, true, NONE);
    }
    let lanes = if bits == 17 || bits == 18 { 12 } else { 8 };
    let mut owners: Vec<_> = (0..lanes).collect();
    let mut states = head[..lanes].to_vec();
    let mut deps = vec![NONE; lanes];
    let mut next = lanes;
    let mut follow = [96; 96];
    let mut pages: Vec<Vec<Page>> = (0..96).map(|_| vec![]).collect();
    let top = if retire {
        (if overlay { EDGE } else { Q }) + r["max_page_bytes"]
    } else {
        OUT + n
    };
    let mut np = 0;
    let mut taken = 0;
    while owners.iter().any(|&a| a < 96) {
        let mut batch = [[0; 32]; 12];
        for j in 0..32 {
            for i in 0..lanes {
                let x = states[i];
                let e = x & ((1 << bits) - 1);
                batch[i][j] = x >> bits;
                deps[i] = t.op(4, wire + 4 * e, 4, false, deps[i]);
                states[i] = links[e];
            }
        }
        for lane in 0..lanes {
            let id = owners[lane];
            if id >= 96 {
                continue;
            }
            let len = batch[lane].iter().position(|&w| w == 65535).unwrap_or(32);
            taken += len;
            assert!(len > 0 && taken <= m);
            if pages[id].last().is_none_or(|p| p.words.len() == 256) {
                np += 1;
                pages[id].push(Page {
                    addr: top - np * 512,
                    words: vec![],
                });
            }
            let p = pages[id].last_mut().unwrap();
            t.op(5, p.addr + p.words.len() * 2, len * 2, true, NONE);
            p.words.extend(&batch[lane][..len]);
            if states[lane] >> bits == 65535 {
                let target = states[lane] & ((1 << bits) - 1);
                follow[id] = at.iter().position(|&row| row == target).unwrap();
                owners[lane] = next;
                if next < 96 {
                    states[lane] = head[next];
                    deps[lane] = NONE;
                    next += 1;
                }
            }
        }
    }
    assert_eq!((np, taken), (r["pages"], m));
    for a in at {
        t.op(4, wire + 4 * a, 4, true, NONE);
    }
    let mut ordered = vec![];
    let mut id = 0;
    for _ in 0..96 {
        ordered.extend(&pages[id]);
        id = follow[id];
    }
    assert_eq!(id, 0);
    let cross = if retire { m } else { m - r["evac"] };
    let (mut seen, mut cursor, mut crc) = (0, 0, 0);
    for (pi, p) in ordered.iter().enumerate() {
        let p: &&Page = p;
        for (j, &w) in p.words.iter().enumerate() {
            if seen == cross {
                let mut pos = 0;
                for (i, s) in ordered[pi..].iter().enumerate() {
                    let start = if i == 0 { j } else { 0 };
                    let width = 2 * (s.words.len() - start);
                    t.region(6, s.addr + 2 * start, width, false);
                    t.region(6, EDGE + pos, width, true);
                    pos += width;
                }
                assert_eq!(pos, 2 * r["evac"]);
            }
            let loc = if seen < cross {
                p.addr + 2 * j
            } else {
                EDGE + 2 * (seen - cross)
            };
            let dep = t.op(7, loc, 2, false, NONE);
            t.op(7, DICT + w, 1, false, dep);
            let slot = t.op(7, DICT + c + w * 16, 16, false, dep);
            let len = if widths[w] == 255 {
                let start = slots[4 * w];
                let bytes = slots[4 * w + 1] - start;
                for j in (0..bytes).step_by(64) {
                    t.op(7, DICT + 17 * c + start + j, 64.min(bytes - j), false, slot);
                }
                t.region(7, OUT + cursor, bytes, true);
                bytes
            } else {
                t.op(7, OUT + cursor, 16, true, NONE);
                widths[w] as usize
            };
            cursor += len;
            seen += 1;
        }
        if cursor - crc >= 8192 || seen == m {
            t.region(8, OUT + crc, cursor - crc, false);
            crc = cursor;
        }
    }
    assert_eq!((seen, cursor), (m, n));
    t
}
fn text(r: &Row, src: &Path) -> Trace {
    let n = r["n"];
    let tt = words(&fs::read(src.with_extension("tt")).unwrap());
    assert_eq!(n, tt.len());
    let mut t = Trace(vec![]);
    t.region(0, SYM, r["syms"], true);
    t.region(1, SYM, r["syms"], false);
    t.region(1, Q, r["records"] * 2, true);
    t.region(3, Q, r["records"] * 2, false);
    t.region(3, EDGE, n * 4, true);
    let mut x = 0x2545_f491_4f6c_dd1du64 ^ n as u64;
    let mut starts = vec![r["orig"]];
    for _ in 0..511 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        starts.push((x % n as u64) as usize);
    }
    starts.sort_unstable();
    starts.dedup();
    let mut mark = vec![false; n];
    for &a in &starts {
        mark[a] = true
    }
    let mut lanes = starts[..32].to_vec();
    let mut dep = [NONE; 32];
    let mut next = 32;
    let mut seen = 0;
    while lanes.iter().any(|&a| a < n) {
        for (l, a) in lanes.iter_mut().enumerate() {
            if *a == n {
                continue;
            }
            dep[l] = t.op(9, EDGE + 4 * (*a), 4, false, dep[l]);
            *a = tt[*a] >> 8;
            if mark[*a] {
                *a = starts.get(next).copied().unwrap_or(n);
                dep[l] = NONE;
                next += 1;
            }
            if seen % 64 == 0 {
                t.op(9, AUX + seen, 64.min(n - seen), true, NONE);
            }
            seen += 1;
        }
    }
    assert_eq!(seen, n);
    t.region(10, AUX, n, false);
    t.region(10, OUT, n, true);
    t.region(8, OUT, n, false);
    t
}
fn main() {
    let a: Vec<_> = env::args().collect();
    let tab = fs::read_to_string(&a[1]).unwrap();
    let mut lines = tab.lines();
    let keys: Vec<_> = lines.next().unwrap().split('\t').collect();
    let mut sets = [vec![], vec![]];
    for line in lines {
        let parts: Vec<_> = line.split('\t').collect();
        let id = if parts[3] == "rank" {
            0
        } else if parts[0] == "text" {
            1
        } else {
            continue;
        };
        sets[id].push(
            keys.iter()
                .zip(parts)
                .filter_map(|(&k, v)| v.parse().ok().map(|x| (k, x)))
                .collect::<Row>(),
        );
    }
    sets[0].sort_by_key(|r| r["m"]);
    let root = Path::new(&a[2]);
    let dst = Path::new(&a[3]);
    fs::create_dir_all(dst).unwrap();
    for i in 0..10 {
        let r = &sets[0][(2 * i + 1) * sets[0].len() / 20];
        let path = root.join("wikidata").join(r["bit"].to_string());
        for kind in ["stock", "q", "overlay"] {
            let t = rank(r, &path, kind);
            t.save(&dst.join(format!("{kind}{i}")), kind, r["block"]);
        }
    }
    for (i, r) in sets[1].iter().enumerate() {
        let t = text(r, &root.join("text").join(r["bit"].to_string()));
        t.save(&dst.join(format!("text{i}")), "text", r["block"]);
    }
}
