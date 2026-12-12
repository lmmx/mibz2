#![forbid(unsafe_code)]
#![allow(dead_code, unused_imports)]
mod erase;
mod lap;
mod order;
mod splices;
use mibz2::{Kernels, Supply};
use order::{Segments, Table};
use splices::{Sheet, Workspace};
use std::time::Instant;
include!("fold.rs");
#[derive(Default)]
struct Bench {
    supply: Supply,
    order: Segments,
    tab: Table,
    sheet: Sheet,
    tmp: Workspace,
    out: Vec<u8>,
    lap: Vec<u8>,
}
impl Bench {
    fn run(&mut self, r: usize, mode: usize, h: u32, data: &[u8], raw: &[u8]) -> u64 {
        let mut times = [0u128; 8];
        let mut stat = [0; 7];
        let k = Kernels::detect();
        let start = Instant::now();
        let mut now = start;
        let mut split = |i: usize| {
            let t = Instant::now();
            times[i] += (t - now).as_nanos();
            now = t;
        };
        let mut total = 0;
        let mut sum = 0u64;
        let combined = std::cell::Cell::new(0u32);
        lap::scan(
            data,
            |b| {
                split(0);
                self.supply.front(b, k);
                split(1);
                self.supply.construct(b.orig_ptr, h);
                let v = self.supply.view();
                let m = v.edges.len();
                stat[0] += 1;
                stat[1] += m;
                split(2);
                let ordered = mode != 0 && self.order.build(&mut self.supply);
                if ordered {
                    stat[2] += m;
                    stat[3] += self.order.advances;
                }
                split(3);
                let v = self.supply.view();
                let tab = ordered && mode == 2 && self.tab.build(&v, &mut self.sheet);
                split(4);
                let use_sheet = tab && self.tab.fill(&self.order, &mut self.sheet, m);
                let direct = mode == 1 && ordered && self.order.direct(&v, &mut self.lap);
                if use_sheet {
                    stat[4] += 1;
                    stat[5] += self.sheet.size();
                    stat[6] += m;
                    if r == 0 {
                        let mut check = Sheet::default();
                        check.build(&v, 8);
                        assert!(
                            self.sheet.pool == check.pool
                                && self.sheet.border == check.border
                                && self.sheet.ends == check.ends
                                && self.sheet.sites == check.sites
                        );
                    }
                    split(5);
                    self.sheet
                        .render::<true>(&mut self.tmp, k, &mut self.out, 0)
                        .unwrap();
                } else {
                    let lap = if direct {
                        &self.lap[..]
                    } else {
                        self.supply.walk()
                    };
                    split(5);
                    self.out.clear();
                    mibz2::rle::unrle(lap, &mut self.out, k).unwrap();
                }
                split(6);
                let crc = mibz2::crc::crc32(&self.out, k);
                assert_eq!(crc, b.crc);
                combined.set(combined.get().rotate_left(1) ^ crc);
                if r == 0 {
                    assert!(self.out == raw[total..total + self.out.len()]);
                }
                sum = fold(sum, std::hint::black_box(&self.out));
                total += self.out.len();
                split(7);
            },
            |end| assert_eq!(combined.replace(0), end),
        );
        let wall = start.elapsed().as_secs_f64() * 1000.;
        assert_eq!(total, raw.len());
        if r > 0 {
            print!("{r}\t{h}\t{mode}\t{wall:.4}");
            for t in times {
                print!("\t{:.4}", t as f64 * 1e-6);
            }
            for q in stat {
                print!("\t{q}");
            }
            println!("\t{total}\t{sum}");
        } else {
            eprintln!("h {h} mode {mode} blocks m ordered_m lane_advances sheet_blocks payload sheet_m {stat:?}");
        }
        sum
    }
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let raw = std::fs::read(&a[2]).unwrap();
    let mut jobs = vec![];
    for h in [8, 16] {
        for mode in 0..3 {
            jobs.push((mode, h, Bench::default()));
        }
    }
    let mut rng = 202612121u64;
    let mut want = None;
    println!("round\th\tmode\tms\tscan\tfront\topen\torder\ttrim\tproduce\tfinish\tcrc_fold\tblocks\tm\tordered\tadvances\tsheet_blocks\tpayload\tsheet_m\tbytes\tfold");
    for r in 0..=a[3].parse::<usize>().unwrap() {
        for j in (1..jobs.len()).rev() {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            jobs.swap(j, rng as usize % (j + 1));
        }
        for (mode, h, b) in &mut jobs {
            let x = b.run(r, *mode, *h, &data, &raw);
            assert_eq!(*want.get_or_insert(x), x);
        }
    }
}
