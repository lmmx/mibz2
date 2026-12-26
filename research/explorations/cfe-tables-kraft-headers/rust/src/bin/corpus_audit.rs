//! Full corpus audit across real bzip2 files: checks Kraft stats, second-level cell usage,
//! `Decoder<Quick>` vs `Decoder<Plain>` vs `cfe::bz::blocks` parity, and `Maker` vs shipped `Table`.

use cfe::bz;
use cfe_lanes::{Block, Decoder};
use cfe_lanes::tree::{Build, Plain, Tree};
use cfe_tables::fast::Maker;
use cfe_tables::sets::{cells, kraft};
use cfe_tables::{Lean, Lens, Tab, Wide};
use cfe_tables_with_lanes::Quick;
use mibz2::cfe::Table;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: corpus_audit FILE.bz2...");
        std::process::exit(2);
    }

    let mut maker = Maker::new().expect("AVX2/BMI1/BMI2/LZCNT");
    let mut dec_q = Decoder::<Quick>::default();
    let mut dec_p = Decoder::<Plain>::default();
    let mut blk_q = Block::default();
    let mut blk_p = Block::default();
    let mut quick = Quick::default();
    let mut plain = Plain;
    let mut t_q = Box::<Tree>::default();
    let mut t_p = Box::<Tree>::default();
    let mut shipped = Table::default();
    let mut wide = Box::<Tab<Wide>>::default();
    let mut lean = Box::<Tab<Lean>>::default();

    println!("file\tblocks\ttables\tcomplete\tincomplete\tover\tgt1024\tmax_cells\tmin_l\tmax_l\thead_ok\thead_fail\tparity_err");

    for path in &args {
        let data = std::fs::read(path).expect("read corpus");
        let blocks = bz::blocks(&data);
        let mut n_tables = 0usize;
        let mut n_complete = 0usize;
        let mut n_incomplete = 0usize;
        let mut n_over = 0usize;
        let mut n_gt1024 = 0usize;
        let mut max_cells = 0usize;
        let mut min_l = 255u8;
        let mut max_l = 0u8;
        let mut head_ok = 0usize;
        let mut head_fail = 0usize;
        let mut parity_err = 0usize;

        for b in &blocks {
            dec_q.one(&data, b.start_bit as u64, b.level, &mut blk_q);
            dec_p.one(&data, b.start_bit as u64, b.level, &mut blk_p);
            match (&blk_q.head, &blk_p.head) {
                (Some(hq), Some(hp)) => {
                    head_ok += 1;
                    if hq.crc != hp.crc
                        || hq.orig_ptr != hp.orig_ptr
                        || hq.orig_ptr != b.orig_ptr
                        || hq.alpha != hp.alpha
                        || hq.alpha != b.alpha()
                        || hq.runs != hp.runs
                        || hq.bit != hp.bit
                        || hq.bit != b.data_bit as u64
                        || hq.seq[..b.seq.len()] != b.seq[..]
                        || blk_q.end != blk_p.end
                        || blk_q.end != b.end_bit as u64
                        || blk_q.bytes != blk_p.bytes
                        || blk_q.pos256 != blk_p.pos256
                    {
                        parity_err += 1;
                    }
                }
                (None, None) => {
                    head_fail += 1;
                }
                _ => {
                    parity_err += 1;
                }
            }

            // Check every table (including unused ones) against shipped Table and all fast layouts
            for l in &b.lens {
                n_tables += 1;
                let k = kraft(l);
                if k == 1 << 20 {
                    n_complete += 1;
                } else if k < 1 << 20 {
                    n_incomplete += 1;
                } else {
                    n_over += 1;
                }
                let c = cells(l);
                if c > 1024 {
                    n_gt1024 += 1;
                }
                if c > max_cells {
                    max_cells = c;
                }
                for &x in l {
                    min_l = min_l.min(x);
                    max_l = max_l.max(x);
                }
                let mut lens = Lens([0xa5; 288]);
                lens.0[..l.len()].copy_from_slice(l);
                for (pairs, triples) in [(true, true), (true, false), (false, false)] {
                    shipped.build(l, pairs, triples);
                    maker.build(&mut wide, &lens, l.len(), pairs, triples);
                    maker.build(&mut lean, &lens, l.len(), pairs, triples);
                    if !(wide.sound() && lean.sound() && maker.sound()) {
                        parity_err += 1;
                    }
                    if wide.root != shipped.root()
                        || wide.sub[..wide.cells as usize] != shipped.sub()[..wide.cells as usize]
                        || &wide.limit[..23] != shipped.limit()
                        || &wide.base[..23] != shipped.base()
                        || wide.perm[..l.len()] != shipped.perm()[..l.len()]
                    {
                        parity_err += 1;
                    }
                }
                quick.build(l, &mut t_q);
                plain.build(l, &mut t_p);
                if t_q.root != t_p.root
                    || t_q.len != t_p.len
                    || t_q.limit != t_p.limit
                    || t_q.base != t_p.base
                    || t_q.perm[..l.len()] != t_p.perm[..l.len()]
                {
                    parity_err += 1;
                }
            }
        }

        println!(
            "{path}\t{}\t{n_tables}\t{n_complete}\t{n_incomplete}\t{n_over}\t{n_gt1024}\t{max_cells}\t{min_l}\t{max_l}\t{head_ok}\t{head_fail}\t{parity_err}",
            blocks.len()
        );
        assert_eq!(parity_err, 0, "parity errors found in {path}");
    }
}
