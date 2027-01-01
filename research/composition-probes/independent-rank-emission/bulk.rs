#![forbid(unsafe_code)]
mod specimen;
use specimen::{blocks, Block};
use std::path::Path;

fn add(n: usize, row: &mut [usize]) {
    for (limit, count) in [1, 2, 4, 8, 16].into_iter().zip(row.iter_mut()) {
        if n >= limit {
            *count += n;
        }
    }
}

fn coverage(b: &Block) -> [usize; 13] {
    let mut map = vec![usize::MAX; b.m];
    let mut counts = [0; 13];
    for (i, &(dst, span, _)) in b.bands.iter().enumerate() {
        for x in dst..dst + span {
            assert_eq!(map[x], usize::MAX);
            map[x] = i;
        }
    }
    // Count all equal-labelled contiguous runs within each band, including any tail.
    for (i, &(dst, span, code)) in b.bands.iter().enumerate() {
        let mut last = None;
        let (mut loose, mut earlier) = (0, 0);
        for x in dst..dst + span {
            let y = b.target(x);
            let c = b.code(x);
            let t = b.code(y);
            counts[0] += usize::from(c < 256);
            counts[1] += usize::from(c != code);
            counts[2] += usize::from(b.lens[c] == 255);
            let eligible = c < 256 && t < 256;
            if !eligible || last != Some((y, c, t)) {
                add(loose, &mut counts[3..8]);
                add(earlier, &mut counts[8..13]);
                (loose, earlier) = (0, 0);
            }
            if eligible {
                loose += 1;
                if map[y] < i {
                    earlier += 1;
                } else {
                    add(earlier, &mut counts[8..13]);
                    earlier = 0;
                }
                last = Some((y + 1, c, t));
            } else {
                last = None;
            }
        }
        add(loose, &mut counts[3..8]);
        add(earlier, &mut counts[8..13]);
    }
    counts
}

fn main() {
    println!("root m bits end nstrip bands words nlong literal edited longvisit any1 any2 any4 any8 any16 prior1 prior2 prior4 prior8 prior16");
    for b in blocks(Path::new(&std::env::args().nth(1).unwrap())) {
        print!(
            "{} {} {} {} {} {} {} {}",
            b.root,
            b.m,
            b.bits,
            b.end,
            b.thick,
            b.bands.len(),
            b.lens.len(),
            b.long.len()
        );
        for n in coverage(&b) {
            print!(" {n}");
        }
        println!();
    }
}
