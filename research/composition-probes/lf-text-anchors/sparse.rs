//! Oracle. Count only labelled interval compositions needed on the marked orbit.
//! The dense data below is for a lower bound, never an input to a decoder.
#![forbid(unsafe_code)]
mod corpus;
const T: usize = 32;
const SCALE: u64 = 1 << 32;

fn main() {
    println!("id\tn\tm\tu1\tu2\tu4\tu8\tu16\tu32\tprobes\tvariable_lb\tperiod");
    corpus::blocks(|b| {
        let mut counts = [0usize; 256];
        for &w in &b.rec {
            counts[(w >> 8) as usize] += (w & 255) as usize;
        }
        let mut sum = 0;
        for x in &mut counts {
            let tmp = *x;
            *x = sum;
            sum += tmp;
        }
        let n = b.n;
        let mut psi = vec![(0u32, 0u32); n];
        let mut prev = None;
        let mut start = 0;
        let mut y = 0;
        for &w in &b.rec {
            let c = (w >> 8) as usize;
            if prev != Some(c) {
                start = counts[c];
                prev = Some(c);
            }
            for _ in 0..w & 255 {
                let x = counts[c];
                psi[x] = (y, (x - start) as u32);
                counts[c] += 1;
                y += 1;
            }
        }
        let mut trace = Vec::with_capacity(n + T);
        let mut x = b.p;
        let mut period = 0;
        for i in 0..n + T {
            let (next, offset) = psi[x as usize];
            trace.push((x, offset));
            x = next;
            if x == b.p && period == 0 {
                period = i + 1;
            }
        }
        // The start of the maximal labelled interval is the source row
        // minus the smallest distance to a left cut along its trajectory.
        let mut u = vec![0; 6];
        let mut touched = vec![false; n];
        for log in 0..=5 {
            touched.fill(false);
            let k = 1 << log;
            for i in (0..n.div_ceil(T) * T).step_by(k) {
                let l = trace[i..i + k].iter().map(|p| p.1).min().unwrap();
                touched[(trace[i].0 - l) as usize] = true;
            }
            u[log] = touched.iter().filter(|&&b| b).count();
        }
        let probes = n.div_ceil(T) + 2 * u[1..].iter().sum::<usize>();
        // At each length count all legal occurrences inside a single
        // segment. No occurrence can be used twice by one parse tree.
        let mut freq = vec![vec![0u32; n]; T + 1];
        for tile in trace[..n].chunks(T) {
            for i in 0..tile.len() {
                let mut l = tile[i].1;
                for j in i + 1..tile.len() {
                    l = l.min(tile[j].1);
                    freq[j - i + 1][(tile[i].0 - l) as usize] += 1;
                }
            }
        }
        // Dynamic programming with downward rounding. Sum 1/frequency
        // across all uses of a node type is at most one, even if the
        // optimal parsing differs between occurrences of the same node.
        let mut total = 0;
        let mut cost = [[0u64; T + 1]; T];
        for tile in trace[..n].chunks(T) {
            for i in (0..tile.len()).rev() {
                let mut l = tile[i].1;
                for j in i + 1..tile.len() {
                    l = l.min(tile[j].1);
                    let count = freq[j - i + 1][(tile[i].0 - l) as usize];
                    let mut best = u64::MAX;
                    for k in i + 1..=j {
                        best = best.min(cost[i][k] + cost[k][j + 1]);
                    }
                    cost[i][j + 1] = best + SCALE / (count as u64);
                }
            }
            total += cost[0][tile.len()];
        }
        let lower = n.div_ceil(T) + 2 * total.div_ceil(SCALE) as usize;
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.id, n, b.m, u[0], u[1], u[2], u[3], u[4], u[5], probes, lower, period
        );
    });
}
