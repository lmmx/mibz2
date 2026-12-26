//! usage: price LANES[xCALL][+] FILE.bz2 LEVEL WARM BIT... : the stage over the blocks at these bits, as many at once as LANES, for `trace` and `sim`. The
//! blocks are given to the decoder all in one call, so that a lane whose block ends takes the next, or CALL at a time. LANES 0: the shipped stage.
//! `+`: the shipped front runs over each block as soon as it ends, as it would in a decoder.
//! The first WARM blocks come before, on their own, under marks 100 higher: caches and predictors are warm then.
//! Marks: 1 the header and the rest, 7 the tables (the shipped stage's are under 1), 6 the lookup loop with its set-up, 2 the front.
use crate::tree::Build;
use crate::{Block, Decoder};
use mibz2::cfe::{mark, on, Shipped, Stage, Syms};
use std::mem::ManuallyDrop;

/// The program, with the tables built by `B`
pub fn run<B: Build + Default>() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (what, with_front) = a[0].strip_suffix('+').map_or((&a[0][..], false), |x| (x, true));
    let (lanes, call) = what.split_once('x').unwrap_or((what, "1000000"));
    let (lanes, call): (usize, usize) = (lanes.parse().unwrap(), call.parse().unwrap());
    let d = std::fs::read(&a[1]).unwrap();
    let (level, warm): (u32, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let bits: Vec<u64> = a[4..].iter().map(|x| x.parse().unwrap()).collect();
    let (mut s, mut stage) = (Decoder::<B>::default(), Stage::default());
    let mut o: Vec<Block> = (0..lanes).map(|_| Block::default()).collect();
    let mut shipped = Shipped::default();
    let mut front = |s: &Syms| {
        mark(2);
        // (it refuses tiny blocks)
        shipped.front(s);
    };
    let mut said = vec![String::new(); bits.len()];
    for (part, from, add) in [(&bits[..warm], 0, 100), (&bits[warm..], warm, 0)] {
        on(true, add);
        if lanes == 0 {
            for (k, &b) in part.iter().enumerate() {
                mark(1);
                let (Some(Ok(syms)), end) = stage.read(&d, b, level) else { panic!("no block at {b}") };
                if with_front {
                    front(&syms);
                }
                mark(0);
                said[from + k] = format!("{} symbols, end bit {end}", syms.bytes().len());
                stage.give(syms);
            }
            continue;
        }
        for (c, jobs) in part.chunks(call).enumerate() {
            s.each(level, &mut o, jobs.iter().map(|&b| (&d[..], b)), |k, o| {
                let h = o.head.as_ref().expect("a sound block");
                if with_front {
                    // SAFETY: a second owner of the symbols that is neither written through nor dropped
                    let v = unsafe { Vec::from_raw_parts(o.bytes.as_mut_ptr(), o.bytes.len(), o.bytes.capacity()) };
                    front(&ManuallyDrop::new(Syms::new(v, h.seq, h.alpha as u16 - 1, h.orig_ptr, h.max_len)));
                }
                mark(0);
                said[from + c * call + k] = format!("{} symbols, end bit {}, {} runs, {:?}", o.bytes.len(), o.end, h.runs, o.exits);
            });
        }
        mark(0);
    }
    said.iter().for_each(|s| println!("{s}"));
}
