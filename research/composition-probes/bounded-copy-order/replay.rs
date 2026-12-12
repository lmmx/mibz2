//! Bounded replay of III's exact first-use histories. See PLAN.md.
#![forbid(unsafe_code)]
use std::{env, fs, hint::black_box, time::Instant};

#[allow(dead_code)]
mod lengths {
    include!(concat!(env!("CJ"), "/lengths.rs"));
}
use lengths::{Book, Forms, Request, Schedule, Width, GUARD};
// Only CJ's chronology, spread, fixed and fold, extracted by run.sh.
include!(concat!(env!("CJ"), "/pieces.rs"));

const W: usize = 256;
const GRADES: usize = 7;

struct Item {
    book: Book,
    fresh: Vec<u32>,
    natural: Vec<u64>,
    full: Schedule,
    local: Schedule,
}

// A bucket is monotone in length. A donor's constituent copies have
// no greater length and occur earlier. Sorting any consecutive batch
// stably by bucket therefore cannot invert a dependency.
fn batches(copies: &[Request]) -> Schedule {
    let mut out = Schedule {
        ops: Vec::with_capacity(copies.len()),
        stop: vec![],
    };
    for slice in copies.chunks(W) {
        let batch = Forms {
            gaps: vec![],
            copies: slice.to_vec(),
        };
        let schedule = Schedule::from(&batch, Width::Hybrid);
        let start = out.ops.len() as u32;
        out.stop.extend(schedule.stop.iter().map(|s| start + s));
        out.ops.extend(schedule.ops);
    }
    out
}

// Audit every destination at the actual replay boundary, without
// using its bytes as a substitute for the fact of a previous write.
fn check_ready(f: &Forms, size: usize, order: &[u64]) {
    let mut ready = vec![false; size];
    for r in &f.gaps {
        assert!(!ready[r.dst..r.dst + r.n].iter().any(|&x| x));
        ready[r.dst..r.dst + r.n].fill(true);
    }
    for &op in order {
        let r = Request::unpack(op);
        assert_eq!(op, r.pack());
        assert!(ready[r.src..r.src + r.n].iter().all(|&x| x));
        assert!(!ready[r.dst..r.dst + r.n].iter().any(|&x| x));
        ready[r.dst..r.dst + r.n].fill(true);
    }
    assert!(ready.iter().all(|&x| x));
}

fn check_order(natural: &[u64], order: &[u64], limit: usize) {
    assert_eq!(natural.len(), order.len());
    for (a, b) in natural.chunks(limit).zip(order.chunks(limit)) {
        let mut expected = a.to_vec();
        expected.sort_by_key(|&v| Width::Hybrid.bucket(Request::unpack(v).n));
        assert_eq!(expected, b);
    }
}

#[inline(never)]
fn variable(out: &mut [u8], ops: &[u64]) {
    for &op in ops {
        let r = Request::unpack(op);
        out.copy_within(r.src..r.src + r.n, r.dst);
    }
}

// Identical fixed ends in H and T. The number of stops changes.
#[inline(never)]
fn hybrid(out: &mut [u8], plan: &Schedule) {
    let mut pos = 0;
    for group in plan.stop.chunks_exact(GRADES) {
        let spans = |k: usize| &plan.ops[group[k - 1] as usize..group[k] as usize];
        fixed::<8, 8>(out, &plan.ops[pos..group[0] as usize]);
        fixed::<16, 16>(out, spans(1));
        fixed::<32, 32>(out, spans(2));
        fixed::<64, 32>(out, spans(3));
        fixed::<96, 32>(out, spans(4));
        fixed::<128, 32>(out, spans(5));
        for &op in spans(6) {
            let r = Request::unpack(op);
            out.copy_within(r.src..r.src + r.n, r.dst);
        }
        pos = group[6] as usize;
    }
    assert_eq!(pos, plan.ops.len());
}

fn load(bytes: &[u8], reference: &[u8]) -> Vec<Item> {
    let mut cursor = bytes;
    let mut off = 0;
    let mut items = Vec::new();
    let (mut arcs, mut equal, mut used, mut peak) = (0, 0, 0, 0);
    let (mut packed, mut c, mut h, mut t) = (0, 0, 0, 0);
    let (mut seed_bytes, mut variable_bytes, mut hybrid_bytes, mut fresh_bytes) = (0, 0, 0, 0);
    for i in 0..431 {
        let book = Book::load(&mut cursor, i);
        let f = book.forms();
        let checked = f.check(book.size);
        let truth = &reference[off..off + book.size];
        off += book.size;
        f.verify(&book, Width::Hybrid, 32, truth);
        arcs += checked.arcs;
        equal += checked.equal;
        used += f.copies.len();
        peak = peak.max(f.copies.len());
        let fresh = f.fresh(32);
        let natural: Vec<u64> = f.copies.iter().map(|r| r.pack()).collect();
        let full = Schedule::from(&f, Width::Hybrid);
        let local = batches(&f.copies);
        check_order(&natural, &full.ops, usize::MAX);
        check_order(&natural, &local.ops, W);
        check_ready(&f, book.size, &local.ops);
        assert_eq!(local.stop.len(), GRADES * f.copies.len().div_ceil(W));
        assert_eq!(full.stop.len(), GRADES);
        let common = book.literal.len() + 4 * fresh.len() + 4;
        packed += book.bytes();
        c += common + natural.len() * 8;
        h += common + full.bytes();
        t += common + local.bytes();
        fresh_bytes += 32 * fresh.len();
        seed_bytes += checked.gap;
        variable_bytes += checked.reads;
        hybrid_bytes += f
            .copies
            .iter()
            .map(|r| Width::Hybrid.price(r.n))
            .sum::<usize>();
        items.push(Item {
            book,
            fresh,
            natural,
            full,
            local,
        });
    }
    assert!(cursor.is_empty());
    assert_eq!(off, reference.len());
    assert_eq!((arcs, equal), (2_507_784, 22));
    assert_eq!(seed_bytes + variable_bytes, off);
    eprintln!(
        "blocks {} raw {} copies {used} peak {peak} arcs {arcs} equal {equal}",
        items.len(),
        off
    );
    eprintln!("CJ payload N {packed} C {c} H {h} T {t}");
    eprintln!("seed {seed_bytes} requested {fresh_bytes}, variable {variable_bytes}, hybrid {hybrid_bytes}");
    items
}

fn run(arm: u8, items: &[Item], buf: &mut [u8], truth: Option<&[u8]>) -> (usize, u64) {
    let mut sum = 0;
    let mut bytes = 0;
    for item in items {
        let b = &item.book;
        let mem = &mut buf[..GUARD + b.size];
        if arm == b'N' {
            chronology(b, &mut mem[GUARD..]);
        } else {
            spread::<32>(&item.fresh, &b.literal, mem);
            let out = &mut mem[GUARD..];
            match arm {
                b'C' => variable(out, &item.natural),
                b'L' => variable(out, &item.full.ops),
                b'V' => variable(out, &item.local.ops),
                b'H' => hybrid(out, &item.full),
                b'T' => hybrid(out, &item.local),
                _ => unreachable!(),
            }
        }
        let out = &mem[GUARD..];
        if let Some(raw) = truth {
            assert!(out == &raw[bytes..bytes + b.size], "wrong bytes at {bytes}");
        }
        bytes += b.size;
        sum = fold(sum, black_box(out));
    }
    (bytes, sum)
}

fn main() {
    let files: Vec<_> = env::args().skip(1).collect();
    let truth = fs::read(&files[1]).unwrap();
    let items = load(&fs::read(&files[0]).unwrap(), &truth);
    let mut buf = vec![0; GUARD + items.iter().map(|i| i.book.size).max().unwrap()];
    let expected = (
        truth.len(),
        items
            .iter()
            .scan(0, |p, i| {
                let start = *p;
                *p += i.book.size;
                Some(&truth[start..*p])
            })
            .fold(0, fold),
    );
    let mut order = *b"NCLVHT";
    for a in order {
        buf.fill(a);
        assert_eq!(run(a, &items, &mut buf, Some(&truth)), expected);
    }
    eprintln!("parity all arms, fold {}, loan {}", expected.1, buf.len());
    println!("round\tposition\tarm\tns\tbytes\tfold");
    for r in 0..12 {
        if r == 6 {
            order.reverse()
        }
        for (j, &a) in order.iter().enumerate() {
            let now = Instant::now();
            let out = run(black_box(a), &items, &mut buf, None);
            let ns = now.elapsed().as_nanos();
            assert_eq!(out, expected);
            println!("{r}\t{j}\t{}\t{ns}\t{}\t{}", a as char, out.0, out.1);
        }
        order.rotate_left(1);
    }
}

#[cfg(test)]
mod test {
    use super::*;
    fn op(src: usize, dst: usize, n: usize) -> Request {
        Request { src, dst, n }
    }

    #[test]
    fn equal_lengths_preserve_latest_last() {
        let copies = vec![op(27, 18, 9), op(18, 9, 9), op(9, 0, 9)];
        let f = Forms {
            gaps: vec![op(0, 27, 9)],
            copies,
        };
        let mut h = batches(&f.copies);
        check_ready(&f, 36, &h.ops);
        h.ops.reverse();
        assert!(std::panic::catch_unwind(|| check_ready(&f, 36, &h.ops)).is_err());
    }

    #[test]
    fn boundaries_and_partial_final_group() {
        let v = [9, 15, 16, 31, 32, 63, 64, 95, 96, 127, 128, 159, 160, 241];
        let n = 2 * W + 1;
        let copies: Vec<_> = (0..n)
            .map(|i| op(i * 256, i * 256 + n * 256, v[i % v.len()]))
            .collect();
        let natural: Vec<_> = copies.iter().map(|r| r.pack()).collect();
        let p = batches(&copies);
        check_order(&natural, &p.ops, W);
        let mut a: Vec<_> = (0..2 * n * 256)
            .map(|i| ((i * 19 + i / 13) % 251) as u8)
            .collect();
        let mut b = a.clone();
        variable(&mut a, &natural);
        hybrid(&mut b, &p);
        assert_eq!(a, b);
    }
}
