// Offline reference and logical census. The arena and counters are not a timed kernel.
#![forbid(unsafe_code)]
use std::{env, fs};

type Id = usize;
#[derive(Default, Debug, Clone, PartialEq, Eq)]
struct Node {
    prev: [Id; 2],
    next: [Id; 2],
    w: usize,
    word: Vec<u8>,
}
type Arena = Vec<Node>; // sentinel zero on each axis
fn join(a: &mut Arena, s: usize, u: Id, v: Id) {
    a[u].next[s] = v;
    a[v].prev[s] = u;
}
fn order(a: &mut Arena, s: usize, ids: &[Id]) {
    let mut x = 0;
    for &id in ids {
        join(a, s, x, id);
        x = id;
    }
    join(a, s, x, 0);
}
fn list(a: &Arena, s: usize) -> Vec<Id> {
    let mut ids = vec![];
    let mut x = 0;
    while a[x].next[s] != 0 {
        let y = a[x].next[s];
        assert_eq!(a[y].prev[s], x);
        ids.push(y);
        assert!(ids.len() < a.len());
        x = y;
    }
    assert_eq!(x, a[0].prev[s]);
    ids
}

#[derive(Default, Debug)]
struct Counts {
    steps: usize,
    self_close: usize,
    groups: usize,
    mixed: usize,
    both: usize,
    probes: usize,
    compares: usize,
    depth: usize,
    useful_depth: usize,
    fallback: usize,
    edits: usize,
    scalar_links: usize,
    links: usize,
    strict: usize,
    width_stores: usize,
    words: usize,
    bytes: usize,
    max_nodes: usize,
    max_temp: usize,
    dp_reads: usize,
    dp_tests: usize,
    dp_arcs: usize,
}
fn scalar(a: &mut Arena) -> (Id, Id, usize) {
    let [x, y] = a[0].prev;
    let (h, k) = (a[x].w, a[y].w);
    if x == y {
        for s in 0..2 {
            join(a, s, a[x].prev[s], 0);
        }
    } else {
        let word = [&a[x].word[..], &a[y].word[..]].concat();
        let (s, i, j) = if h <= k { (0, x, y) } else { (1, y, x) };
        join(a, s, a[i].prev[s], 0);
        let after = a[j].next[s];
        if h == k {
            join(a, 1, a[y].prev[1], 0);
            join(a, 0, a[y].prev[0], x);
        } else {
            join(a, s, j, i);
            a[j].w -= h.min(k);
        }
        join(a, s, i, after);
        a[i].word = word;
    }
    (x, y, h.min(k))
}
#[derive(Clone, Copy, Debug)]
struct Cut {
    id: Id,
    end: usize,
}
#[derive(Debug)]
struct Cell {
    pair: [Id; 2],
    len: usize,
    out: Id,
}
fn read(a: &Arena, s: usize, k: usize, limit: usize) -> Vec<Cut> {
    let (mut id, mut end) = (0, 0);
    let mut v = Vec::new();
    while v.len() < k && end < limit {
        id = a[id].prev[s];
        assert_ne!(id, 0);
        end += a[id].w;
        v.push(Cut { id, end });
    }
    v
}
// Merge old cut distances, right to left. Reject a repeated name across
// sides, even when the current two names are different.
fn overlay(
    lists: &[Vec<Cut>; 2],
    limit: usize,
    mask: bool,
    c: &mut Counts,
) -> (Vec<Cell>, [usize; 2], usize) {
    let mut ends = [0, 0];
    let mut pos = 0;
    let mut cells = vec![];
    let mut seen = [0u64; 2];
    let mut entered = [0, 0];
    'outer: while pos < limit && (0..2).all(|s| ends[s] < lists[s].len()) {
        let [x, y] = [lists[0][ends[0]], lists[1][ends[1]]];
        for s in 0..2 {
            if entered[s] == ends[s] {
                let id = [x.id, y.id][s];
                let bit = 1u64 << (id % 64);
                if mask {
                    c.compares += 1;
                    if seen[1 - s] & bit != 0 {
                        break 'outer;
                    }
                    seen[s] |= bit;
                } else {
                    for old in &lists[1 - s][..entered[1 - s]] {
                        c.compares += 1;
                        if old.id == id {
                            break 'outer;
                        }
                    }
                }
                entered[s] += 1;
            }
        }
        let next = x.end.min(y.end);
        assert!(next <= limit);
        let out = if x.end <= y.end { x.id } else { y.id };
        cells.push(Cell {
            pair: [x.id, y.id],
            len: next - pos,
            out,
        });
        pos = next;
        for s in 0..2 {
            ends[s] += usize::from([x, y][s].end == next);
        }
    }
    (cells, ends, pos)
}

// Replace in axis s each opposite old anchor by its residual (if any)
// followed by that anchor's cells in increasing coordinate order.
fn scatter(a: &mut Arena, s: usize, opp: &[Cut], cells: &[Cell], total: usize, c: &mut Counts) {
    let mut i = 0;
    for &Cut { id, end } in opp {
        if i == cells.len() {
            break;
        }
        let start = i;
        while i < cells.len() && cells[i].pair[1 - s] == id {
            i += 1;
        }
        assert!(i > start);
        let keep = end > total;
        // The old anchor survives also when the leftmost output uses its name.
        let same = keep || cells[i - 1].out == id;
        let mut left = if same { id } else { a[id].prev[s] };
        let right = a[id].next[s];
        let stop = i - usize::from(!keep && same);
        if stop > start {
            c.edits += 1;
            for cell in cells[start..stop].iter().rev() {
                join(a, s, left, cell.out);
                left = cell.out;
                c.links += 2;
            }
            join(a, s, left, right);
            c.links += 2;
        }
    }
}

// Every admissible arc is a prefix of the exact 32x32 read at this
// scalar position. Record costs and incoming arc, then replay the path.
fn oracle(mut a: Arena, mut rem: usize, tax: usize, c: &mut Counts) -> (usize, Vec<[usize; 2]>) {
    let mut best = vec![(0usize, 0usize, [0usize; 2])];
    let mut i = 0;
    while rem > 0 {
        let lists = [read(&a, 0, 32, rem), read(&a, 1, 32, rem)];
        c.dp_reads += lists[0].len() + lists[1].len();
        let mut probes = Counts::default();
        let (cells, _, _) = overlay(&lists, rem, false, &mut probes);
        c.dp_tests += probes.compares;
        let mut touched = [1usize, 1usize];
        for j in 0..cells.len().max(1) {
            if j > 0 {
                for s in 0..2 {
                    touched[s] += usize::from(cells[j].pair[s] != cells[j - 1].pair[s]);
                }
            }
            let dest = i + j + 1;
            if dest == best.len() {
                best.push((usize::MAX, 0, [0; 2]));
            }
            let proposal = (best[i].0 + touched[0].max(touched[1]) + tax, i, touched);
            if proposal < best[dest] {
                best[dest] = proposal;
            }
            c.dp_arcs += 1;
        }
        rem -= scalar(&mut a).2;
        i += 1;
    }
    assert_eq!(best.len(), i + 1);
    let score = best[i].0;
    let mut path = vec![];
    while i != 0 {
        let (_, from, cap) = best[i];
        path.push(cap);
        i = from;
    }
    path.reverse();
    (score, path)
}

fn bands(a: &Arena, b: &Block) -> usize {
    let (mut i, mut count) = (0, 0);
    for id in list(a, 0) {
        let rows = &b.q[i..i + a[id].w];
        count += 1 + rows.windows(2).filter(|w| w[0].1 != w[1].1).count();
        i += a[id].w;
    }
    count
}

fn reduce(
    mut a: Arena,
    mut remaining: usize,
    k: usize,
    mask: bool,
    full: bool,
    c: &mut Counts,
) -> Arena {
    let mut control = a.clone();
    let plan = if k <= 1 {
        Some(oracle(a.clone(), remaining, k, c))
    } else {
        None
    };
    c.max_nodes = c.max_nodes.max(a.len());
    while remaining > 0 {
        let caps = plan.as_ref().map_or([k, k], |(_, path)| path[c.groups]);
        let lists = [
            read(&a, 0, caps[0], remaining),
            read(&a, 1, caps[1], remaining),
        ];
        c.probes += lists[0].len() + lists[1].len();
        c.depth += lists[0].len().max(lists[1].len());
        let (cells, ends, amount) = overlay(&lists, remaining, mask, c);
        c.groups += 1;
        // Integration check: logical joins for the scatter law in README.md.
        let before = (c.links, c.edits, c.strict);
        if cells.is_empty() {
            c.fallback += 1;
            let [u, v] = a[0].prev;
            let equal = a[u].w == a[v].w;
            if u != v {
                if !equal {
                    c.strict += 1;
                    c.width_stores += 1;
                }
                if !a[u].word.is_empty() && !a[v].word.is_empty() {
                    c.words += 1;
                    c.bytes += a[u].word.len() + a[v].word.len();
                }
            }
            let step = scalar(&mut a);
            assert_eq!(scalar(&mut control), step);
            let (x, y, w) = step;
            c.self_close += usize::from(x == y);
            let links = if x == y {
                4
            } else {
                6 + 2 * usize::from(equal)
            };
            c.links += links;
            c.scalar_links += links;
            c.steps += 1;
            // One cell, one group, plus a replacement on a non-self tie.
            assert!(links >= 2 * (2 + usize::from(x != y && equal)));
            c.useful_depth += 1;
            remaining -= w;
        } else {
            let mut strict = [false; 2];
            c.steps += cells.len();
            let mut touched = [0, 0];
            let mut temp = 0;
            for cell in &cells {
                let [x, y] = cell.pair;
                assert_eq!((x, y, cell.len), scalar(&mut control));
                if !a[x].word.is_empty() && !a[y].word.is_empty() {
                    c.words += 1;
                    c.bytes += a[x].word.len() + a[y].word.len();
                }
                temp += a[x].word.len() + a[y].word.len();
            }
            c.max_temp = c.max_temp.max(temp);
            for s in 0..2 {
                touched[s] = 1 + cells
                    .windows(2)
                    .filter(|w| w[0].pair[s] != w[1].pair[s])
                    .count();
                let cut = lists[s][touched[s] - 1];
                if ends[s] > 0 {
                    let left = a[lists[s][ends[s] - 1].id].prev[s];
                    join(&mut a, s, left, 0);
                    c.links += 2;
                }
                if cut.end > amount {
                    a[cut.id].w = cut.end - amount;
                    c.width_stores += 1;
                }
            }
            c.useful_depth += touched[0].max(touched[1]);
            c.both += usize::from(touched[0] > 1 && touched[1] > 1);
            for s in 0..2 {
                scatter(&mut a, s, &lists[1 - s], &cells, amount, c);
            }
            // An output reuses only a name ending here, so its old word has no later use.
            let output_cells = cells.len();
            let mut offsets = [0, 0];
            let mut t = 0;
            for cell in cells {
                let [x, y] = cell.pair;
                t += cell.len;
                let mut hits = 0;
                for s in 0..2 {
                    if lists[s][offsets[s]].end == t {
                        offsets[s] += 1;
                        hits += 1;
                    }
                }
                if hits == 1 {
                    strict[usize::from(cell.out == y)] = true;
                    c.strict += 1;
                }
                c.scalar_links += if hits == 2 { 8 } else { 6 };
                if a[cell.out].w != cell.len {
                    a[cell.out].w = cell.len;
                    c.width_stores += 1;
                }
                a[cell.out].word = [&a[x].word[..], &a[y].word[..]].concat();
                assert_eq!(a[cell.out].word, control[cell.out].word);
            }
            let crops = ends.iter().filter(|&&count| count != 0).count();
            let edits = c.edits - before.1;
            let ties = output_cells - (c.strict - before.2);
            assert!(crops >= 1 && edits >= ties);
            assert_eq!(c.links - before.0, 2 * (output_cells + edits + crops));
            c.mixed += usize::from(strict == [true, true]);
            remaining -= amount;
        }
        if full || remaining == 0 {
            for s in 0..2 {
                let ids = list(&a, s);
                assert_eq!(ids, list(&control, s));
                for id in ids {
                    assert_eq!(a[id], control[id]);
                }
            }
        }
    }
    if let Some((score, path)) = plan {
        assert_eq!(c.groups, path.len());
        assert_eq!(c.depth + c.groups * k, score);
    }
    a
}

struct Block {
    a: Arena,
    q: Vec<(usize, u8)>,
    start: usize,
    n: usize,
}
fn build(l: &[u8], p: usize, limit: usize) -> Block {
    let mut a = vec![Node::default()];
    let mut positions = [0; 256];
    for &b in l {
        positions[b as usize] += 1;
    }
    let mut n = 0;
    for x in &mut positions {
        let freq = *x;
        *x = n;
        n += freq;
    }
    let mut strips = [vec![], vec![]];
    let mut thin = vec![];
    let mut i = 0;
    while i < n {
        let b = l[i];
        let mut end = i + 1;
        while end < n && l[end] == b {
            end += 1;
        }
        let dest = &mut positions[b as usize];
        let mut add = |s: usize, t: usize| {
            if s < t {
                let id = a.len();
                a.push(Node {
                    w: t - s,
                    word: vec![b],
                    ..Default::default()
                });
                strips[0].push((s, id));
                strips[1].push((*dest + s - i, id));
            }
        };
        if end - i <= limit {
            thin.extend(i..end);
        } else if (i..end).contains(&p) {
            add(i, p);
            thin.push(p);
            add(p + 1, end);
        } else {
            add(i, end);
        }
        *dest += end - i;
        i = end;
    }
    let start = thin.binary_search(&p).unwrap();
    let mut q: Vec<_> = thin
        .iter()
        .enumerate()
        .map(|(j, &row)| (j, l[row]))
        .collect();
    q.sort_by_key(|&(_, b)| b);
    strips[1].sort_unstable();
    let mut axis = [vec![], vec![]];
    let mut gaps = [vec![], vec![]];
    for s in 0..2 {
        let mut pos = 0;
        strips[s].push((n, 0));
        for &(t, id) in &strips[s] {
            if t > pos {
                let name = a.len();
                a.push(Node {
                    w: t - pos,
                    ..Default::default()
                });
                axis[s].push(name);
                gaps[s].push(name);
            }
            if id != 0 {
                axis[s].push(id);
            }
            pos = t + a[id].w;
        }
    }
    for s in 0..2 {
        gaps[1 - s].append(&mut axis[s]);
        order(&mut a, s, &gaps[1 - s]);
    }
    Block { a, q, start, n }
}
fn spell(b: &Block, a: &Arena) -> Vec<u8> {
    let mut src = vec![0; a.len()];
    let mut i = 0;
    for id in list(a, 0) {
        src[id] = i;
        i += a[id].w;
    }
    assert_eq!(i, b.q.len());
    let mut links = vec![];
    for id in list(a, 1) {
        for &(to, byte) in &b.q[src[id]..src[id] + a[id].w] {
            links.push((to, byte, id));
        }
    }
    let mut r = b.start;
    let mut raw = Vec::with_capacity(b.n);
    while raw.len() < b.n {
        let (to, byte, id) = links[r];
        raw.extend_from_slice(&a[id].word);
        raw.push(byte);
        r = to;
    }
    raw.truncate(b.n);
    raw
}
fn plain(l: &[u8], p: usize) -> Vec<u8> {
    let mut psi: Vec<_> = (0..l.len()).collect();
    psi.sort_by_key(|&i| l[i]);
    let mut r = p;
    (0..l.len())
        .map(|_| {
            r = psi[r];
            l[r]
        })
        .collect()
}
#[derive(Debug, PartialEq, Eq)]
enum Error {
    RunUnfinished,
    BadCrc,
}
fn settle(raw: &[u8], expected: Option<u32>) -> Result<(Vec<u8>, u32), Error> {
    let mut out = vec![];
    let mut n = 0;
    let mut prev = 0;
    for &c in raw {
        if n == 4 {
            out.resize(out.len() + c as usize, prev);
            n = 0;
        } else {
            n = if c == prev { n + 1 } else { 1 };
            prev = c;
            out.push(c);
        }
    }
    if n == 4 {
        return Err(Error::RunUnfinished);
    }
    let mut crc = !0u32;
    for &c in &out {
        crc ^= (c as u32) << 24;
        for _ in 0..8 {
            crc = (crc << 1) ^ if crc >> 31 != 0 { 0x04c11db7 } else { 0 };
        }
    }
    if expected.is_some_and(|x| x != !crc) {
        return Err(Error::BadCrc);
    }
    Ok((out, !crc))
}

fn small() {
    assert_eq!(settle(b"123456789", None).unwrap().1, 0xfc891918);
    let mut cases = 0;
    let mut witness = false;
    for n in 1..=5 {
        for mut z in 0..3usize.pow(n as u32) {
            let mut nodes = vec![Node::default()];
            for x in 1..=n {
                nodes.push(Node {
                    w: 1 + z % 3,
                    word: vec![x as u8],
                    ..Default::default()
                });
                z /= 3;
            }
            let width = nodes.iter().map(|x| x.w).sum();
            let mut bot: Vec<_> = (1..=n).collect();
            order(&mut nodes, 0, &bot);
            loop {
                order(&mut nodes, 1, &bot);
                if !witness {
                    let l = read(&nodes, 0, n, width);
                    let r = read(&nodes, 1, n, width);
                    let (mut i, mut j, mut t) = (0, 0, 0);
                    let mut a = nodes.clone();
                    while t < width && l[i].id != r[j].id {
                        let end = l[i].end.min(r[j].end);
                        let expect = (l[i].id, r[j].id, end - t);
                        let actual = scalar(&mut a);
                        if expect != actual {
                            println!("weak guard fails: top 1..={n} bot {bot:?} widths {:?} at {t} predicted {expect:?} scalar {actual:?}",nodes[1..].iter().map(|v|v.w).collect::<Vec<_>>());
                            witness = true;
                            break;
                        }
                        i += usize::from(l[i].end == end);
                        j += usize::from(r[j].end == end);
                        t = end;
                    }
                }
                for k in [2, 4, 8, 16, 32, 0, 1] {
                    reduce(nodes.clone(), width, k, false, true, &mut Counts::default());
                }
                cases += 1;
                let Some(i) = (1..n).rev().find(|&j| bot[j] > bot[j - 1]) else {
                    break;
                };
                let j = (i..n).rev().find(|&j| bot[j] > bot[i - 1]).unwrap();
                bot.swap(i - 1, j);
                bot[i..].reverse();
            }
        }
    }
    assert!(witness);
    println!("{cases} exchanges x 7 schedules");
    let (mut count, mut unfinished, mut periodic) = (0, 0, 0);
    for n in 1..=9 {
        for z in 0..(1 << n) {
            let l: Vec<u8> = (0..n)
                .map(|i| if z & (1 << i) == 0 { 0 } else { 255 })
                .collect();
            for p in 0..n {
                let oracle = plain(&l, p);
                for limit in [0, 1, 2] {
                    let b = build(&l, p, limit);
                    for mask in [false, true] {
                        let mut c = Counts::default();
                        let a = reduce(b.a.clone(), n, 4, mask, true, &mut c);
                        let raw = spell(&b, &a);
                        assert_eq!(raw, oracle);
                        let out = settle(&raw, None);
                        assert_eq!(out, settle(&oracle, None));
                        match out {
                            Ok((_, crc)) => {
                                assert_eq!(settle(&raw, Some(!crc)), Err(Error::BadCrc))
                            }
                            Err(Error::RunUnfinished) => unfinished += 1,
                            _ => unreachable!(),
                        }
                        periodic += usize::from(c.self_close > 0);
                        count += 1;
                    }
                }
            }
        }
    }
    println!("{count} column cases, {unfinished} RunUnfinished, {periodic} with closed components");
}
fn main() {
    let Some(w) = env::args().nth(1) else {
        return small();
    };
    println!("split\tid\tk\tmask\tn\tm\tfinal_nodes\tsteps\tself\tgroups\tmixed\tboth\tprobes\tcompares\tdepth\tuseful_depth\tfallback\tedits\tscalar_links\tlinks\tstrict\twidth_stores\twords\tbytes\tnodes\tmax_temp\tbands\tdp_reads\tdp_tests\tdp_arcs");
    for (split, size) in [("train", 117), ("heldout", 116)] {
        for id in 0..size {
            let f = format!("{w}/cols/{split}/{id}");
            let l = fs::read(format!("{f}.L")).unwrap();
            let p = fs::read_to_string(format!("{f}.primary"))
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            let b = build(&l, p, 16);
            let file = fs::read_to_string(format!("{f}.name")).unwrap();
            let block = format!("{w}/blocks/{}", file.trim());
            let coded = fs::read(block.replace(".block", ".coded")).unwrap();
            let crc = u32::from_be_bytes(coded[10..14].try_into().unwrap());
            let expected = fs::read(&block).unwrap();
            let mut reference = None;
            for mask in [false, true] {
                for k in [2, 4, 8, 16, 32, 0, 1] {
                    if mask && k <= 1 {
                        continue;
                    }
                    let mut c = Counts::default();
                    let a = reduce(b.a.clone(), b.n, k, mask, false, &mut c);
                    // Full equality of both live lists, widths and words transfers the
                    // independent libbz2 differential from the first arm to every other.
                    if reference.is_none() {
                        let raw = spell(&b, &a);
                        let (out, _) = settle(&raw, Some(crc)).unwrap();
                        assert_eq!(&out[..], &expected[4..]);
                        reference = Some(a.clone());
                    }
                    let ra = reference.as_ref().unwrap();
                    for s in 0..2 {
                        assert_eq!(list(ra, s), list(&a, s));
                    }
                    for i in list(&a, 0) {
                        assert_eq!(a[i], ra[i]);
                    }
                    print!("{split}\t{id}\t{k}\t{}", mask as u8);
                    for v in [
                        b.n,
                        b.q.len(),
                        list(&a, 0).len(),
                        c.steps,
                        c.self_close,
                        c.groups,
                        c.mixed,
                        c.both,
                        c.probes,
                        c.compares,
                        c.depth,
                        c.useful_depth,
                        c.fallback,
                        c.edits,
                        c.scalar_links,
                        c.links,
                        c.strict,
                        c.width_stores,
                        c.words,
                        c.bytes,
                        c.max_nodes,
                        c.max_temp,
                        bands(&a, &b),
                        c.dp_reads,
                        c.dp_tests,
                        c.dp_arcs,
                    ] {
                        print!("\t{v}");
                    }
                    println!();
                }
            }
        }
    }
}
