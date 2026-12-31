//! Release anchor paths before any page choice, including the inactive-lane drain.
#![forbid(unsafe_code)]
use std::{collections::HashMap, env, fs, path::Path};

fn text_starts(n: usize, root: usize) -> Vec<usize> {
    let mut x = 0x2545_f491_4f6c_dd1du64 ^ n as u64;
    let mut s = vec![root];
    for _ in 0..511 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.push((x % n as u64) as usize);
    }
    s.sort_unstable();
    s.dedup();
    s
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let tbl = fs::read_to_string(&args[1]).unwrap();
    let mut lines = tbl.lines();
    let cols: Vec<_> = lines.next().unwrap().split('\t').collect();
    println!("corpus\tblock\troute\trows\tanchors\tlanes\tmax_path\tspan_lower\tquanta_rounds\tissued\toverrun\tidle");
    for line in lines {
        let row: HashMap<_, _> = cols.iter().copied().zip(line.split('\t')).collect();
        let number = |k: &str| row[k].parse::<usize>().unwrap();
        let (corpus, route) = (row["corpus"], row["route"]);
        let text = corpus == "text";
        if !text && !matches!(route, "open" | "rank") {
            continue;
        }
        let path = Path::new(&args[2]).join(corpus).join(row["bit"]);
        let n = number(if text { "n" } else { "m" });
        let raw = fs::read(path.with_extension(if text { "tt" } else { "bin" })).unwrap();
        let (starts, lanes, shift, mask) = if text {
            (text_starts(n, number("orig")), 32, 8, usize::MAX)
        } else {
            let root = number("mark");
            let s = (0..96).map(|i| (root + i * n / 96) % n).collect();
            let bits = number("bits");
            (
                s,
                if matches!(bits, 17 | 18) { 12 } else { 8 },
                0,
                (1 << bits) - 1,
            )
        };
        let mut stop = vec![false; n];
        for &s in &starts {
            stop[s] = true;
        }
        let mut visited = vec![false; n];
        let mut lengths = vec![];
        for &s in &starts {
            let mut pos = s;
            let mut len = 0usize;
            loop {
                assert!(!visited[pos]);
                visited[pos] = true;
                let e = u32::from_le_bytes(raw[pos * 4..pos * 4 + 4].try_into().unwrap());
                len += 1;
                pos = ((e as usize) >> shift) & mask;
                if stop[pos] {
                    break;
                }
            }
            lengths.push(len);
        }
        assert!(visited.iter().all(|&v| v));
        let max = *lengths.iter().max().unwrap();
        let lower = max.max(n.div_ceil(lanes));
        print!(
            "{corpus}\t{}\t{route}\t{n}\t{}\t{lanes}\t{max}\t{lower}\t",
            row["block"],
            starts.len()
        );
        if text {
            // LF has a different handover, so no 32-step approximation here.
            println!("-\t-\t-\t-");
            continue;
        }
        let mut work = vec![0usize; lanes];
        let mut rounded = 0;
        let mut pages = 0;
        for &v in &lengths {
            let free = work.iter_mut().min().unwrap();
            *free += v.div_ceil(32);
            rounded += v.div_ceil(32) * 32;
            pages += v.div_ceil(256);
        }
        assert_eq!(pages, number("pages"));
        let rounds = work.into_iter().max().unwrap();
        let issued = 32 * lanes * rounds;
        println!("{rounds}\t{issued}\t{}\t{}", rounded - n, issued - rounded);
    }
}
