//! Chain steps a window of B bits and at most K codes takes, by walking every block's real code
//! lengths. No timing. Usage: census PARITY DUMP...  (PARITY 0, 1 or all)
#![allow(dead_code)]
#[path = "../a/mod.rs"]
mod a;
#[path = "../dump.rs"]
mod dump;
#[path = "../sink.rs"]
mod sink;
use a::huff::GROUP;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let parity: Option<usize> = args[1].parse().ok();
    // (B, K, steps a refill): the refill adds one cycle to the chain
    let shapes = [(10, 3, 4), (11, 3, 4), (11, 4, 4), (12, 3, 3), (12, 4, 3), (13, 4, 3), (13, 6, 3)];
    for p in &args[2..] {
        let mut blocks = Vec::new();
        dump::load(p, &mut blocks);
        let (mut syms, mut runs, mut slow) = (0u64, 0u64, 0u64);
        let mut steps = [0u64; 7];
        let mut groups_of_table = Vec::new();
        for (_, b) in blocks.iter().enumerate().filter(|(i, _)| parity.is_none_or(|q| i % 2 == q)) {
            let out = dump::reference(b);
            let mut at = 0usize;
            let mut per = [0u64; 6];
            for &(g, n) in &b.runs {
                per[g as usize] += n as u64;
                let lens = &b.lens[g as usize];
                let eob = lens.len() - 1;
                let end = (at + n as usize * GROUP).min(out.len());
                let l = |i: usize| if i < out.len() { lens[out[i] as usize] as u32 } else { lens[eob] as u32 };
                runs += 1;
                for (si, &(bw, k, _)) in shapes.iter().enumerate() {
                    let mut i = at;
                    while i < end {
                        let first = l(i);
                        steps[si] += 1;
                        i += 1;
                        if first > 10 || out[i - 1] == 256 {
                            slow += (si == 0) as u64;
                            continue;
                        }
                        let (mut tot, mut c) = (first, 1);
                        while i < end && c < k && l(i) <= 10 && out[i] != 256 && tot + l(i) <= bw {
                            tot += l(i);
                            c += 1;
                            i += 1;
                        }
                    }
                }
                syms += (end - at) as u64;
                at = end;
                if at == out.len() {
                    break;
                }
            }
            groups_of_table.extend(per.iter().filter(|&&x| x > 0));
        }
        groups_of_table.sort_unstable();
        let total: u64 = groups_of_table.iter().sum();
        println!("## {p} parity {:?}: {syms} symbols, {runs} runs, {slow} slow steps, {} used tables", parity, groups_of_table.len());
        for t in [16u64, 32, 64, 128, 256] {
            let kept: Vec<_> = groups_of_table.iter().filter(|&&x| x >= t).collect();
            println!("tables of >= {t} groups: {} holding {:.1}% of groups", kept.len(), 100.0 * kept.iter().copied().sum::<u64>() as f64 / total as f64);
        }
        println!("B\tK\tsteps\tsyms_a_step\tsteps_vs_A\tchain_cycles_vs_A");
        let cyc = |i: usize| steps[i] as f64 * (7.0 + 1.0 / shapes[i].2 as f64);
        for (i, (bw, k, _)) in shapes.iter().enumerate() {
            println!("{bw}\t{k}\t{}\t{:.3}\t{:.4}\t{:.4}", steps[i], syms as f64 / steps[i] as f64, steps[i] as f64 / steps[0] as f64, cyc(i) / cyc(0));
        }
    }
}
