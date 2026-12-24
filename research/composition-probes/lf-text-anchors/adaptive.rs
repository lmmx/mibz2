//! Structural oracle only: use dense adjacency for counts, never time it as a decoder.
#![forbid(unsafe_code)]
mod corpus;
#[derive(Clone, Copy, Default)]
struct Step {
    to: u32,
    right: u32,
}
#[derive(Clone, Copy, Default)]
struct Action {
    delta: u32,
    len: u32,
}
struct Measure {
    w: u32,
    cap: u32,
    extra: bool,
    entries: u32,
    bytes: u64,
    children: u32,
    table: Vec<Action>,
}
impl Measure {
    fn put(&mut self, x: u32, y: u32, width: u32, t: u32) {
        self.entries += 1;
        self.bytes += u64::from(t);
        self.table[x as usize..(x + width) as usize].fill(Action {
            delta: y.wrapping_sub(x),
            len: t,
        });
    }
    fn split(&mut self, map: &[Step], x: u32, y: u32, width: u32, t: u32) {
        if t >= self.cap || width < self.w {
            self.put(x, y, width, t);
            return;
        }
        let mut j = 0;
        let mut pending = 0;
        while j < width {
            self.children += 1;
            let step = map[(y + j) as usize];
            let span = (width - j).min(step.right - (y + j));
            if span >= self.w || self.extra {
                if j > pending {
                    self.put(x + pending, y + pending, j - pending, t);
                }
                self.split(map, x + j, step.to, span, t + 1);
                pending = j + span;
            }
            j += span;
        }
        if pending < width {
            self.put(x + pending, y + pending, width - pending, t);
        }
    }
}
fn census(b: &corpus::Block, dir: usize, map: &[Step], choices: &[[u32; 4]]) {
    let mut table = vec![Action::default(); b.n];
    for cap in [8, 32, 128] {
        for w in [2, 4, 8, 16, 32, 64, u32::MAX] {
            for extra in [false, true] {
                if !choices.is_empty() && !choices.contains(&[dir as u32, cap, w, u32::from(extra)])
                {
                    continue;
                }
                let mut m = Measure {
                    w,
                    cap,
                    extra,
                    entries: 0,
                    bytes: 0,
                    children: 0,
                    table,
                };
                let mut x = 0u32;
                while (x as usize) < b.n {
                    let s = map[x as usize];
                    m.split(map, x, s.to, s.right - x, 1);
                    x = s.right;
                }
                let mut p = b.p;
                let mut q = 0;
                let mut d = 0;
                while d < b.n {
                    let a = m.table[p as usize];
                    assert!(a.len > 0);
                    q += 1;
                    let len = (a.len as usize).min(b.n - d);
                    if len != a.len as usize || (b.id % 61 == 1 && w == 4 && cap == 32) {
                        let mut y = p;
                        for _ in 0..len {
                            y = map[y as usize].to;
                        }
                        if len == a.len as usize {
                            assert_eq!(y, p.wrapping_add(a.delta));
                        }
                        p = y;
                    } else {
                        p = p.wrapping_add(a.delta);
                    }
                    d += len;
                }
                assert_eq!(p, b.p);
                println!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    b.id, b.n, b.m, dir, cap, w, extra as u8, m.entries, m.children, m.bytes, q
                );
                table = m.table;
            }
        }
    }
}
fn main() {
    let choices: Vec<[u32; 4]> = std::env::args()
        .nth(4)
        .map(|p| {
            std::fs::read_to_string(p)
                .unwrap()
                .lines()
                .map(|s| {
                    s.split_whitespace()
                        .map(|x| x.parse::<u32>().unwrap())
                        .collect::<Vec<_>>()
                        .try_into()
                        .unwrap()
                })
                .collect()
        })
        .unwrap_or_default();
    println!("id\tn\tm\tback\tcap\tw\textra\tentries\tchildren\tbytes\tqueries");
    corpus::blocks(|b| {
        let mut freq = [0u32; 256];
        for &w in &b.rec {
            freq[(w >> 8) as usize] += (w & 255) as u32;
        }
        let mut off = 0;
        for x in &mut freq {
            let c = *x;
            *x = off;
            off += c;
        }
        let mut psi = vec![Step::default(); b.n];
        let mut lf = vec![Step::default(); b.n];
        let mut i = 0;
        let mut y = 0;
        while i < b.rec.len() {
            let c = b.rec[i] >> 8;
            let mut width = 0;
            while i < b.rec.len() && b.rec[i] >> 8 == c {
                width += (b.rec[i] & 255) as u32;
                i += 1;
            }
            let x = freq[c as usize];
            for j in 0..width {
                psi[(x + j) as usize] = Step {
                    to: y + j,
                    right: x + width,
                };
                lf[(y + j) as usize] = Step {
                    to: x + j,
                    right: y + width,
                };
            }
            freq[c as usize] += width;
            y += width;
        }
        assert_eq!(b.p, (0..b.n).fold(b.p, |x, _| psi[x as usize].to));
        census(b, 0, &psi, &choices);
        census(b, 1, &lf, &choices);
    });
}
