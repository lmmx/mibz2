#![forbid(unsafe_code)]
#![allow(dead_code)]
mod lap;
mod loan;
mod packet;
use loan::Loan;
use mibz2::{crc, Kernels, Sheet, Snapshots};
use packet::{table, Packet, Powers};
use std::hint::black_box;
use std::time::Instant;
struct Material {
    s: Sheet,
    data: Vec<u8>,
    crc: u32,
    h: Vec<u64>,
    y: Vec<Packet>,
    t: Loan,
}
fn sum(d: &[u8]) -> u64 {
    let mut n = 0u64;
    let mut a = d.chunks_exact(8);
    for z in &mut a {
        n = n.wrapping_add(u64::from_le_bytes(z.try_into().unwrap()));
    }
    let mut tmp = [0; 8];
    let r = a.remainder();
    tmp[..r.len()].copy_from_slice(r);
    n.wrapping_add(u64::from_le_bytes(tmp))
}
fn main() {
    let g = Powers::new(8 * (16384 + 8));
    let mut snap = Snapshots::default();
    let k = Kernels::detect();
    let mut mat = vec![];
    let raw = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut charge = 0usize;
    let mut capacity = 0;
    let mut maximum = 0.;
    let mut seed = 0u64;
    lap::scan(
        &raw,
        |b| {
            if let Some((_, s)) = snap.read(b, k) {
                let h = table(&s);
                let mut y = vec![];
                packet::compile(&s, &h, &mut y);
                let mut t = Loan::default();
                t.encode(&y, s.ids.len());
                let mut data = vec![];
                s.render(&mut data, 0);
                assert_eq!(crc::crc32(&data, k), b.crc);
                let size = s.resident() - 2 * s.ids.len() + t.resident();
                charge += size;
                capacity += s.raw.capacity()
                    + 16 * s.slots.capacity()
                    + s.lens.capacity()
                    + 2 * t.ops.capacity()
                    + t.literals.capacity();
                maximum = f64::max(maximum, size as f64 / s.n as f64);
                seed = seed.wrapping_add(sum(&data));
                mat.push(Material {
                    s,
                    data,
                    crc: b.crc,
                    h,
                    y,
                    t,
                });
            }
        },
        |_| {},
    );
    assert_eq!(mat.len(), 233);
    eprintln!("x1 edited words 233 blocks. projected loan plus dict {charge} bytes, vec capacities {capacity}, peak {maximum:.6}. fold {seed:016x}");
    let mut choices = [
        "bytes",
        "packets",
        "lane4",
        "lane8",
        "headers",
        "make",
        "save",
        "loan",
        "id_emit",
        "reg_emit",
        "tag_emit",
        "old",
        "prepaid",
        "prepaid_tag",
        "both",
        "both_tag",
    ];
    let mut order = 11479872326usize;
    let mut out = vec![];
    let mut t = Loan::default();
    let mut y = vec![];
    let trials = std::env::args().nth(2).unwrap().parse::<usize>().unwrap();
    println!("round,position,arm,us");
    for r in 0..=trials {
        for i in 1..choices.len() {
            order ^= order << 13;
            order ^= order >> 7;
            order ^= order << 17;
            choices.swap(i, order % (i + 1));
        }
        for (j, &arm) in choices.iter().enumerate() {
            let start = Instant::now();
            let mut v = 0u64;
            for m in &mat {
                let s = &m.s;
                let c = m.crc;
                match arm {
                    "bytes" => assert_eq!(crc::crc32(&m.data, k), c),
                    "packets" => assert_eq!(packet::check(&m.y, &g), c),
                    "lane4" => assert_eq!(packet::lanes::<4>(&m.y, &g), c),
                    "lane8" => assert_eq!(packet::lanes::<8>(&m.y, &g), c),
                    "headers" => {
                        black_box(table(s));
                    }
                    "make" => assert_eq!(loan::generate::<false>(&g, s, &m.h, &mut y), c),
                    "save" => {
                        assert_eq!(loan::generate::<true>(&g, s, &m.h, &mut y), c);
                        black_box(&y);
                    }
                    "loan" => {
                        assert_eq!(t.checked(&g, s, &m.h), c);
                        black_box(&t);
                    }
                    "id_emit" => {
                        s.render(&mut out, 0);
                        black_box(&out);
                    }
                    "reg_emit" => {
                        packet::write(s, &m.y, &mut out);
                        black_box(&out);
                    }
                    "tag_emit" => {
                        m.t.write(s, &mut out);
                        black_box(&out);
                    }
                    "old" => {
                        s.render(&mut out, 0);
                        assert_eq!(crc::crc32(&out, k), c);
                        v = v.wrapping_add(sum(&out));
                    }
                    "prepaid" => {
                        assert_eq!(packet::check(&m.y, &g), c);
                        packet::write(s, &m.y, &mut out);
                        v = v.wrapping_add(sum(&out));
                    }
                    "prepaid_tag" => {
                        assert_eq!(packet::check(&m.y, &g), c);
                        m.t.write(s, &mut out);
                        v = v.wrapping_add(sum(&out));
                    }
                    "both" => {
                        assert_eq!(loan::generate::<true>(&g, s, &table(s), &mut y), c);
                        packet::write(s, &y, &mut out);
                        v = v.wrapping_add(sum(&out));
                    }
                    "both_tag" => {
                        assert_eq!(t.checked(&g, s, &table(s)), c);
                        t.write(s, &mut out);
                        v = v.wrapping_add(sum(&out));
                    }
                    _ => unreachable!(),
                }
            }
            let cost = start.elapsed().as_micros();
            if matches!(arm, "old" | "prepaid" | "prepaid_tag" | "both" | "both_tag") {
                assert_eq!(v, seed);
            }
            println!("{r},{j},{arm},{cost}");
        }
    }
}
