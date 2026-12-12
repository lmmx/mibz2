#![forbid(unsafe_code)]
#![allow(dead_code)]
mod chronicle;
mod cursor;
mod lap;
mod tape;
use chronicle::{Diary, Protect, Scheme};
use mibz2::Kernels;
use std::time::Instant;
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let archive = std::fs::read(&a[1]).unwrap();
    let mut file = &archive[..];
    let bz = std::fs::read(&a[2]).unwrap();
    let raw = std::fs::read(&a[3]).unwrap();
    let mut size = 0;
    let mut block = 0;
    let k = Kernels::detect();
    let crc = std::cell::Cell::new([0u32; 14]);
    println!("block\td\tmin\tN\tn\tcounts\tloops\tseed\tdummies\tmoves\tphase\tgap\tlen\tinflated_gap\twide\tcmd32\tcmd64\tprotect_ns\tcompile_ns");
    lap::scan(
        &bz,
        |b| {
            let x = Diary::read(&mut file);
            let raw_clock = Instant::now();
            let p = Protect::build(x.bytes);
            let ns = raw_clock.elapsed().as_nanos();
            let n = p.translate(x.bytes.len());
            let target = &raw[size..size + n];
            let mut crcs = crc.get();
            for d in 0..2 {
                for (i, min) in [4, 8, 16, 24, 32, 48, 64].into_iter().enumerate() {
                    let start = Instant::now();
                    let s = Scheme::compile(x.bytes, &x.act[d], &p, min, d == 1);
                    let build = start.elapsed().as_nanos();
                    s.check(&p, x.bytes, target, k);
                    let out = s.replay(true, k);
                    let c = mibz2::crc::crc32(&out, k);
                    assert_eq!(c, b.crc);
                    let j = d * 7 + i;
                    crcs[j] = crcs[j].rotate_left(1) ^ c;
                    let mut top = [0usize; 4];
                    let mut pads = 0;
                    let mut wide = 0;
                    let (mut k32, mut k64) = (0, 0);
                    for z in &s.pairs {
                        for (u, v) in top.iter_mut().zip([z.phase, z.raw_gap, z.n, z.gap]) {
                            *u = (*u).max(v);
                        }
                        pads += z.dummy;
                        wide += usize::from(
                            z.phase > 255
                                || z.n >= 32768
                                || z.raw_gap >= 1 << 20
                                || z.src >= 1 << 20,
                        );
                        k32 += z.gap.div_ceil(32) + z.n.div_ceil(32);
                        k64 += z.gap.div_ceil(64) + z.n.div_ceil(64);
                    }
                    print!(
                        "{block}\t{d}\t{min}\t{}\t{n}\t{}\t{}\t{}\t{pads}\t{}",
                        x.bytes.len(),
                        p.counts.len(),
                        p.bad.len(),
                        s.seed.len(),
                        s.pairs.len() - 1
                    );
                    for x in top {
                        print!("\t{x}");
                    }
                    println!("\t{wide}\t{k32}\t{k64}\t{ns}\t{build}");
                }
            }
            crc.set(crcs);
            block += 1;
            size += n;
        },
        |end| assert_eq!(crc.replace([0; 14]), [end; 14]),
    );
    assert!(file.is_empty() && size == raw.len());
    eprintln!("{block} histories {size} bytes both directions and seven thresholds checked");
}
