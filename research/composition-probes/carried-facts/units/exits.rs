//! Extra time per variable loop. No decoder work in the loop body.
#![forbid(unsafe_code)]
#[allow(dead_code)]
mod fixture;
use std::hint::black_box as keep;
use std::time::Instant;

#[inline(never)]
fn count(groups: &[u32]) -> u32 {
    let mut acc = 0u32;
    for &n in groups {
        for _ in 0..n {
            acc = keep(acc + 1);
        }
    }
    acc
}

fn main() {
    let mut inputs = Vec::new();
    for mut x in fixture::read() {
        let large = x
            .clips
            .iter()
            .filter(|&&c| c >= 8)
            .map(|&c| c.div_ceil(8))
            .collect::<Vec<_>>();
        x.sequence.sort_unstable();
        let all = x
            .sequence
            .iter()
            .map(|&(_, c)| c.div_ceil(8))
            .collect::<Vec<_>>();
        inputs.push([large, all]);
    }
    println!("round\tunit\tcount\tflat_ns\tnested_ns");
    for round in 0..=11 {
        let mut totals = [[0u128; 2]; 2];
        let mut cnt = [0; 2];
        for (idx, x) in inputs.iter().enumerate() {
            for k in [round % 2, 1 - round % 2] {
                let flat = [x[k].iter().sum::<u32>()];
                let choices = [&flat[..], x[k].as_slice()];
                cnt[k] += x[k].len() * 16;
                for i in 0..2 {
                    let which = (idx + round + i) % 2;
                    let a = choices[which];
                    let start = Instant::now();
                    let mut confirmed = 0;
                    for _ in 0..16 {
                        confirmed += count(keep(a));
                    }
                    totals[k][which] += start.elapsed().as_nanos();
                    assert_eq!(confirmed, 16 * flat[0]);
                }
            }
        }
        if round > 0 {
            for (k, name) in ["large", "all"].iter().enumerate() {
                println!(
                    "{round}\t{name}\t{}\t{}\t{}",
                    cnt[k], totals[k][0], totals[k][1]
                );
            }
        }
    }
}
