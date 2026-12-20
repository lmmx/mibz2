//! Optimistic consumer screen. Build every ticket and source rank out of time.
//! Only selected rows are live after this operation. Normal wiring must populate
//! every other row afterwards. Padding protects the next byte's destinations.
#[path = "../columns.rs"]
mod columns;
mod intervals;

use intervals::{cost, Table, K};
use std::hint::black_box;
use std::time::Instant;

const BITS: usize = 18;
const PAD: usize = 16;

struct Job {
    // One destination and packed (tag, width) per interval, no sentinels.
    tickets: Vec<[u32; 2]>,
    queue: Vec<u32>,
    // Independent expanded contract for live slots only.
    expected: Vec<(usize, u32)>,
    size: usize,
}

fn job(t: &Table, l: &[u8], split: bool) -> Job {
    let chosen = t.select(K[0], split);
    t.check(K[0], &chosen);
    let [n, rows, labels] = cost(chosen.iter());
    let mut drop = vec![false; l.len()];
    let mut table = vec![0; 65536];
    let mut code = 256;
    for s in &chosen {
        drop[s.v..s.v + s.len].fill(true);
        if table[s.pair as usize] == 0 {
            table[s.pair as usize] = code;
            code += 1;
        }
    }
    assert_eq!(code, 256 + labels);
    assert!(code < (1 << (32 - BITS)) && !drop[t.p]);

    let mut rank = vec![usize::MAX; l.len()];
    let mut d = 0;
    for v in 0..l.len() {
        if t.keep[v] && !drop[v] {
            let f = l[t.fl[v]] as usize;
            rank[v] = d + PAD * f;
            d += 1;
        }
    }
    let size = d + 256 * PAD;
    assert_eq!(d + rows, t.m);
    assert!(size < (1 << BITS));

    let mut queue = Vec::with_capacity(rows + PAD);
    let mut tickets = Vec::with_capacity(n);
    let mut expected = Vec::with_capacity(rows);
    let mut next_dst = [0usize; 256];
    for s in chosen {
        let tag = (table[s.pair as usize] as u32) << BITS;
        let dst = rank[t.lf[s.v]];
        let byte = l[s.v] as usize;
        assert!(dst >= next_dst[byte] && dst + PAD <= size);
        next_dst[byte] = dst + s.len;
        tickets.push([dst as u32, tag | s.len as u32]);
        for v in s.v..s.v + s.len {
            let w = t.fl[v];
            assert!(rank[w] < size);
            queue.push(rank[w] as u32);
        }
    }
    // Recompute the two hops in u order without consulting tickets or queue.
    for u in 0..l.len() {
        let v = t.fl[u];
        if drop[v] {
            let w = t.fl[v];
            let pair = u16::from_be_bytes([l[v], l[w]]);
            assert!(!drop[u] && !drop[w] && t.keep[u] && t.keep[w]);
            let tag = table[pair as usize];
            assert!(tag >= 256);
            expected.push((rank[u], ((tag as u32) << BITS) | rank[w] as u32));
        }
    }
    assert_eq!(expected.len(), rows);
    queue.resize(rows + PAD, 0);
    Job {
        tickets,
        queue,
        expected,
        size,
    }
}

#[inline(never)]
fn scatter<const FIXED: bool>(tickets: &[[u32; 2]], queue: &[u32], out: &mut [u32]) {
    let mut q = 0;
    for &[d, packed] in tickets {
        let dst = d as usize;
        let w = (packed & 31) as usize;
        let tag = packed & !31;
        let n = if FIXED { PAD } else { w };
        let src = &queue[q..q + n];
        let dest = &mut out[dst..dst + n];
        for (e, &x) in dest.iter_mut().zip(src.iter()) {
            *e = tag | x;
        }
        q += w;
    }
    assert_eq!(q + PAD, queue.len());
}

fn run<const FIXED: bool>(jobs: &[Job], out: &mut [u32], check: bool) -> u64 {
    let mut elapsed = 0;
    for j in jobs {
        let dst = &mut out[..j.size];
        if check {
            dst.fill(u32::MAX);
        }
        let t = Instant::now();
        scatter::<FIXED>(&j.tickets, &j.queue, dst);
        black_box(&*dst);
        elapsed += t.elapsed().as_nanos() as u64;
        if check {
            for &(index, next) in &j.expected {
                assert_eq!(dst[index], next);
            }
        }
    }
    elapsed
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let range = match args[1].as_str() {
        "training" => 0..117,
        "held" => 117..233,
        "all" => 0..233,
        _ => panic!("training | held | all"),
    };
    let mut index = 0;
    let mut both = [Vec::new(), Vec::new()];
    columns::visit(|_, l, p, costs| {
        if range.contains(&index) {
            let info = Table::new(l, p, 16);
            assert_eq!(info.m, costs[6]);
            for (i, dst) in both.iter_mut().enumerate() {
                dst.push(job(&info, l, i == 1));
            }
        }
        index += 1;
    });
    assert_eq!(index, 233);
    let mut out = vec![u32::MAX; 1 << BITS];
    println!("form\tblocks\tgroups\trows\tround\twidth\tns");
    for (jobs, form) in both.into_iter().zip(["whole", "pieces"]) {
        assert_eq!(jobs.len(), range.len());
        let groups = jobs.iter().map(|j| j.tickets.len()).sum::<usize>();
        let rows = jobs.iter().map(|j| j.expected.len()).sum::<usize>();
        run::<false>(&jobs, &mut out, true);
        run::<true>(&jobs, &mut out, true);
        for i in 0..11 {
            for fixed in [i % 2 == 1, i % 2 == 0] {
                let (width, time) = if fixed {
                    ("padded", run::<true>(&jobs, &mut out, false))
                } else {
                    ("exact", run::<false>(&jobs, &mut out, false))
                };
                println!(
                    "{form}\t{}\t{groups}\t{rows}\t{i}\t{width}\t{time}",
                    jobs.len()
                );
            }
        }
    }
}
