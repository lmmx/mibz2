//! Cost interpreter of the two-list induction in src/open/endpoint.rs,
//! allowing sorted symbol IDs of arbitrary size and variable atom lengths.
//! No spelling bytes, LF array, timing claims or early terminations here.
use crate::phrase::Column;

#[derive(Default, Clone, Copy, Debug)]
pub struct Counts {
    pub records: usize,
    pub m: usize,
    pub strips: usize,
    pub init_nodes: usize,
    pub final_nodes: usize,
    pub steps: usize,
    pub self_close: usize,
    pub bot_wins: usize,
    pub top_wins: usize,
    pub equal: usize,
    pub puts: usize,
    pub put_bytes: usize,
    pub bands: usize,
    pub long_bands: usize,
    pub long_spells: usize,
    pub long_bytes: usize,
    pub closed_bytes: usize,
    pub widest: usize,
}
#[derive(Clone, Copy, Default)]
struct Node {
    width: usize,
    len: usize,
    prev: [usize; 2],
    next: [usize; 2],
}
#[derive(Clone, Copy)]
struct Strip {
    start: [usize; 2],
    width: usize,
    len: usize,
}
fn cut(v: &mut [Node], i: usize, s: usize) {
    let (p, q) = (v[i].prev[s], v[i].next[s]);
    v[p].next[s] = q;
    v[q].prev[s] = p;
}
fn after(v: &mut [Node], p: usize, i: usize, s: usize) {
    let q = v[p].next[s];
    v[i].prev[s] = p;
    v[i].next[s] = q;
    v[p].next[s] = i;
    v[q].prev[s] = i;
}
pub fn measure(u: &Column) -> Counts {
    let mut c = Counts::default();
    let mut occ = vec![0; u.words.len()];
    let mut thin = vec![0; u.words.len()];
    let mut spelled = 0;
    for r in &u.runs {
        occ[r.id] += r.width;
        c.records += r.width.div_ceil(127);
        spelled += r.width * u.words[r.id].len();
    }
    let mut k = 0;
    for x in &mut occ {
        let y = *x;
        *x = k;
        k += y;
    }
    assert_eq!(k, u.n);
    let mut strips = Vec::new();
    let mut pos = 0;
    for r in &u.runs {
        let end = pos + r.width;
        let mut strip = |off, width| {
            if width != 0 {
                strips.push(Strip {
                    start: [pos + off, occ[r.id] + off],
                    width,
                    len: u.words[r.id].len(),
                });
            }
        };
        if r.width <= 16 {
            thin[r.id] += r.width;
        } else if (pos..end).contains(&u.p) {
            thin[r.id] += 1;
            strip(0, u.p - pos);
            strip(u.p - pos + 1, end - u.p - 1);
        } else {
            strip(0, r.width);
        }
        pos = end;
        occ[r.id] += r.width;
    }
    c.m = thin.iter().sum();
    c.strips = strips.len();
    assert!(c.m > 0 && c.m <= u.n);
    let mut nodes = vec![Node::default()];
    for t in &strips {
        nodes.push(Node {
            width: t.width,
            len: t.len,
            ..Default::default()
        });
    }
    let mut ordered: [Vec<usize>; 2] = Default::default();
    let mut terminals: [Vec<usize>; 2] = Default::default();
    let mut order: Vec<usize> = (0..strips.len()).collect();
    for s in 0..2 {
        if s == 1 {
            order.sort_unstable_by_key(|&i| strips[i].start[1]);
        }
        let mut x = 0;
        for &i in order.iter().chain([strips.len()].iter()) {
            let start = if i == strips.len() {
                u.n
            } else {
                strips[i].start[s]
            };
            assert!(start >= x);
            if start > x {
                let id = nodes.len();
                nodes.push(Node {
                    width: start - x,
                    ..Default::default()
                });
                ordered[s].push(id);
                terminals[1 - s].push(id);
            }
            if i < strips.len() {
                ordered[s].push(i + 1);
                x = start + strips[i].width;
            }
        }
    }
    c.init_nodes = nodes.len() - 1;
    c.widest = nodes.iter().map(|t| t.width).max().unwrap();
    for s in 0..2 {
        let mut last = 0;
        for &id in terminals[s].iter().chain(&ordered[s]) {
            after(&mut nodes, last, id, s);
            last = id;
        }
    }
    // Each step erases min(aw,bw) units from both lists.
    let mut left = u.n;
    while left != 0 {
        let [x, y] = nodes[0].prev;
        let (a, b) = (nodes[x], nodes[y]);
        let w = a.width.min(b.width);
        assert!(w > 0 && w <= left);
        left -= w;
        c.steps += 1;
        if x == y {
            c.self_close += 1;
            c.closed_bytes += w * a.len;
            cut(&mut nodes, x, 0);
            cut(&mut nodes, y, 1);
            continue;
        }
        let len = a.len + b.len;
        if a.len != 0 && b.len != 0 {
            c.puts += 1;
            c.put_bytes += len;
        }
        if a.width <= b.width {
            cut(&mut nodes, x, 0);
            after(&mut nodes, y, x, 0);
            nodes[x].len = len;
            if a.width == b.width {
                c.equal += 1;
                cut(&mut nodes, y, 0);
                cut(&mut nodes, y, 1);
            } else {
                c.bot_wins += 1;
                nodes[y].width -= w;
            }
        } else {
            c.top_wins += 1;
            cut(&mut nodes, y, 1);
            after(&mut nodes, x, y, 1);
            nodes[y].len = len;
            nodes[x].width -= w;
        }
    }
    let (mut id, mut offset, mut bytes) = (nodes[0].next[0], 0, 0);
    for (i, mut count) in thin.into_iter().enumerate() {
        while count > 0 {
            assert!(id != 0);
            let t = nodes[id];
            let width = (t.width - offset).min(count);
            let len = t.len + u.words[i].len();
            bytes += width * len;
            c.bands += 1;
            if len > 16 {
                c.long_bands += 1;
                c.long_spells += width;
                c.long_bytes += len * width;
            }
            count -= width;
            offset += width;
            if offset == t.width {
                id = t.next[0];
                offset = 0;
                c.final_nodes += 1;
            }
        }
    }
    assert_eq!((id, offset), (0, 0));
    assert_eq!(c.steps, c.bot_wins + c.top_wins + c.self_close + c.equal);
    assert_eq!(c.init_nodes, c.final_nodes + c.self_close + c.equal);
    assert_eq!(c.closed_bytes + bytes, spelled);
    c
}
