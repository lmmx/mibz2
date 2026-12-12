#![forbid(unsafe_code)]
mod program;

fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let mut feasible = [true; 20];
    println!("block s visits line_lines changes worst overflow_banks stride_lines group_lines stride_words group_words");
    program::each(&dir, |block, g| {
        let visits = g.spelling.len();
        assert!(visits <= program::MASK as usize + 1);
        assert_eq!(
            (g.names.len(), g.edge[0].len(), g.raw.len()),
            (visits, visits, g.exact[0].n)
        );
        assert!((g.root[0] as usize) < visits);
        for (s, works) in feasible.iter_mut().enumerate().take(20).skip(13) {
            let banks = 1usize << (19 - s);
            let mut a = vec![false; 8192 * banks / 16];
            let mut b = vec![false; a.len()];
            let mut max_a = 0;
            let mut max_b = 0;
            let mut changes = 0;
            let mut worst = 0;
            let mut failures = 0;
            for (bank, run) in g.spelling.chunks(1usize << s).enumerate() {
                let count = 1 + run.windows(2).filter(|x| x[0] != x[1]).count();
                worst = worst.max(count);
                changes += count;
                if count > 8192 {
                    failures += 1;
                    continue;
                }
                for k in 0..count {
                    let i = bank + banks * k;
                    let j = bank * 8192 + k;
                    a[i / 16] = true;
                    b[j / 16] = true;
                    max_a = max_a.max(1 + i);
                    max_b = max_b.max(1 + j);
                }
            }
            let lines = |x: &[bool]| x.iter().filter(|&&v| v).count();
            let (na, nb) = if failures > 0 {
                *works = false;
                max_a = 0;
                max_b = 0;
                (0, 0)
            } else {
                (lines(&a), lines(&b))
            };
            println!(
                "{block} {s} {visits} {} {changes} {worst} {failures} {na} {nb} {max_a} {max_b}",
                g.exact[0].storage.len() / 16
            );
        }
    });
    eprintln!("{}", (13..=16).rev().find(|&s| feasible[s]).unwrap());
}
