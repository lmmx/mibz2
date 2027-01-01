//! Untimed stock splice replay. Keep all tested bytes separate from the model.
#![forbid(unsafe_code)]
use std::{env, fs, path::Path};

pub(crate) const ESC: usize = 8191;
pub(crate) const SPACE: usize = 1 << 19;
pub(crate) type Node = [u32; 4];
pub(crate) fn prev(a: &[Node], x: usize, d: usize) -> usize {
    a[x][d] as usize & 65535
}
pub(crate) fn next(a: &[Node], x: usize, d: usize) -> usize {
    a[x][d] as usize >> 16
}
pub(crate) fn link(a: &mut [Node], x: usize, d: usize, y: usize) {
    a[x][d] = a[x][d] & 65535 | ((y as u32) << 16);
    a[y][d] = a[y][d] & 0xffff0000 | x as u32;
}
pub(crate) fn pop(a: &mut [Node], d: usize, x: usize) {
    assert_eq!(prev(a, 0, d), x);
    link(a, prev(a, x, d), d, 0);
}
pub(crate) fn indices(a: &[Node], d: usize) -> Vec<usize> {
    let (mut x, mut ids) = (0, Vec::new());
    loop {
        let z = next(a, x, d);
        assert_eq!(prev(a, z, d), x);
        if z == 0 {
            return ids;
        }
        assert!(ids.len() < a.len());
        ids.push(z);
        x = z;
    }
}
pub(crate) fn load(b: &[u8]) -> u32 {
    u32::from_le_bytes(b.try_into().unwrap())
}
pub(crate) fn pos(w: u32) -> usize {
    w as usize & (SPACE - 1)
}
pub(crate) fn split(t: &[u8], w: u32) -> (usize, usize) {
    let (p, n) = (pos(w), w as usize >> 19);
    let n = if n == ESC {
        load(&t[p - 4..p]) as usize
    } else {
        n
    };
    assert!(p + n <= t.len());
    (p, n)
}
#[derive(Default, Debug, Clone, Copy)]
pub struct Stats {
    blocks: usize,
    steps: usize,
    joins: usize,
    cold: usize,
    logical: usize,
    hot_gift: usize,
    cold_gift: usize,
    logical_saved: usize,
    moved_saved: usize,
    left: usize,
    right: usize,
    shared: usize,
    adjacent: usize,
}
pub trait Observer: Default {
    fn begin(&mut self, _limit: usize, _tape: &[u8]) {}
    fn join(&mut self, _op: Join, _tape: &[u8]) {}
    fn check_final(&self, _p: usize, _word: &[u8]) {}
}
impl Observer for () {}

pub struct Join {
    pub a: usize,
    pub m: usize,
    pub b: usize,
    pub n: usize,
    pub at: usize,
    pub left_dead: bool,
    pub right_dead: bool,
}

pub fn replay(file: &Path, observer: &mut impl Observer) -> Stats {
    let data = fs::read(file).unwrap();
    let mut input = data.chunks_exact(4).map(load);
    let [_, mut mass, retained, nodes, initial, stop, limit, steps] =
        std::array::from_fn(|_| input.next().unwrap());
    assert!(nodes <= 65536 && initial == 256 && stop <= limit && limit as usize <= SPACE);
    let mut arena = || {
        (0..nodes)
            .map(|_| std::array::from_fn(|_| input.next().unwrap()))
            .collect::<Vec<Node>>()
    };
    let mut a = arena();
    let final_nodes = arena();
    let tape = &data[(8 + 8 * nodes as usize) * 4..];
    assert_eq!(tape.len(), stop as usize);
    let mut s = Stats {
        blocks: 1,
        ..Stats::default()
    };
    let mut t: Vec<u8> = (0..=255).collect();
    observer.begin(limit as usize, tape);
    let mut refs = vec![0u32; tape.len()];
    for x in indices(&a, 0) {
        assert!(pos(a[x][3]) < 256);
        refs[pos(a[x][3])] += 1;
    }
    while mass > 0 {
        let (x, y) = (prev(&a, 0, 0), prev(&a, 0, 1));
        assert!(x > 0 && y > 0);
        let (aw, bw) = (a[x][2], a[y][2]);
        let (wx, wy) = (a[x][3], a[y][3]);
        let w = aw.min(bw);
        assert!((1..=mass).contains(&w));
        mass -= w;
        s.steps += 1;
        // The observed decoder would close a common tail here. Neither A1 input has one.
        assert_ne!(x, y);
        let ((p, m), (q, n)) = (split(&t, wx), split(&t, wy));
        if aw <= bw {
            refs[p] = refs[p].checked_sub(1).unwrap();
        }
        if aw >= bw {
            refs[q] = refs[q].checked_sub(1).unwrap();
        }
        let word = if wx == 0 || wy == 0 {
            wx | wy
        } else {
            s.joins += 1;
            s.logical += m + n;
            let cold = m > 32 || n > 32;
            s.cold += cold as usize;
            s.adjacent += (p + m == q) as usize;
            let dx = p >= 256 && aw <= bw;
            let dy = q >= 256 && aw >= bw;
            let left = if dx && refs[p] == 0 { m } else { 0 };
            let right = if dy && refs[q] == 0 { n } else { 0 };
            s.shared += ((dx && left == 0) || (dy && right == 0)) as usize;
            let gift = left.max(right);
            if gift > 0 {
                s.logical_saved += gift;
                s.moved_saved += 64 * gift.div_ceil(32);
                s.cold_gift += cold as usize;
                s.hot_gift += (!cold) as usize;
                s.left += (left >= right) as usize;
                s.right += (right > left) as usize;
            }
            if m + n >= ESC {
                t.extend_from_slice(&((m + n) as u32).to_le_bytes());
            }
            let start = t.len();
            t.extend_from_within(p..p + m);
            t.extend_from_within(q..q + n);
            assert!(t.len() <= tape.len());
            observer.join(
                Join {
                    a: p,
                    m,
                    b: q,
                    n,
                    at: start,
                    left_dead: left > 0,
                    right_dead: right > 0,
                },
                &t,
            );

            (((m + n).min(ESC) as u32) << 19) | start as u32
        };
        refs[pos(word)] += 1;
        if aw <= bw {
            pop(&mut a, 0, x);
            let after = next(&a, y, 0);
            let before = if aw < bw { y } else { prev(&a, y, 0) };
            link(&mut a, before, 0, x);
            link(&mut a, x, 0, after);
            a[x][3] = word;
            a[y][2] = bw - aw;
        }
        if aw >= bw {
            pop(&mut a, 1, y);
            if aw > bw {
                let after = next(&a, x, 1);
                link(&mut a, x, 1, y);
                link(&mut a, y, 1, after);
                a[y][3] = word;
                a[x][2] = aw - bw;
            }
        }
    }
    assert_eq!(s.steps, steps as usize);
    assert_eq!(t, tape);
    let mut bottom = 0;
    for y in indices(&a, 1) {
        a[y][1] = bottom;
        bottom += a[y][2];
    }
    assert_eq!(bottom, retained);
    assert_eq!(a[0][0], final_nodes[0][0]);
    for x in indices(&a, 0) {
        assert_eq!(a[x], final_nodes[x]);
        let (p, n) = split(&t, a[x][3]);
        observer.check_final(p, &t[p..p + n]);
        let r = &mut refs[pos(a[x][3])];
        *r = r.checked_sub(1).unwrap();
    }
    assert!(refs.iter().all(|&n| n == 0));
    s
}
fn main() {
    println!("blocks steps joins cold logical hot_gift cold_gift logical_saved moved_saved left right shared adjacent");
    let mut rows: Vec<_> = fs::read_dir(env::args().nth(1).unwrap())
        .unwrap()
        .map(|entry| {
            let s = replay(&entry.unwrap().path(), &mut ());
            [
                s.blocks,
                s.steps,
                s.joins,
                s.cold,
                s.logical,
                s.hot_gift,
                s.cold_gift,
                s.logical_saved,
                s.moved_saved,
                s.left,
                s.right,
                s.shared,
                s.adjacent,
            ]
        })
        .collect();
    rows.sort();
    for row in rows {
        println!("{}", row.map(|n| n.to_string()).join(" "));
    }
}
