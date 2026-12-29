//! Diagnostic over shipped LF, no packed table or translated consumer.
//! Find repeated band itineraries by reading an ordinary trace and checking
//! every predicted row and byte against the shipped table.
use std::io::{self, Read};
fn main() {
    let mut f = io::BufReader::new(io::stdin());
    let mut w = [0u8; 4];
    println!("n p runs charged_steps copied laps");
    while f.read_exact(&mut w).is_ok() {
        let n = u32::from_le_bytes(w) as usize;
        f.read_exact(&mut w).unwrap();
        let p = u32::from_le_bytes(w) as usize;
        let mut t = vec![0u32; n];
        for e in &mut t {
            f.read_exact(&mut w).unwrap();
            *e = u32::from_le_bytes(w);
        }
        let mut starts = vec![0];
        for i in 1..n {
            if t[i] as u8 != t[i - 1] as u8 {
                starts.push(i)
            }
        }
        let mut seen = vec![None; starts.len()];
        let mut path = Vec::<(usize, usize)>::new();
        let mut row = p;
        let mut laps = 0;
        let mut visited = 0;
        let mut copied = 0;
        while visited + copied < n {
            let j = starts.partition_point(|&s| s <= row) - 1;
            if let Some(at) = seen[j] {
                let seg: &[(usize, usize)] = &path[at..];
                let delta = row as isize - seg[0].0 as isize;
                let mut k = (n - visited - copied) / seg.len();
                for &(r, b) in seg {
                    if delta < 0 {
                        k = k.min((r - starts[b]) / delta.unsigned_abs());
                    }
                    if delta > 0 {
                        k = k.min(
                            (starts.get(b + 1).copied().unwrap_or(n) - 1 - r) / delta as usize,
                        );
                    }
                }
                if k > 0 {
                    for m in 1..=k {
                        for &(r, _) in seg {
                            assert_eq!(row as isize, r as isize + m as isize * delta);
                            assert_eq!(t[row] as u8, t[r] as u8);
                            row = (t[row] >> 8) as usize;
                        }
                    }
                    copied += k * seg.len();
                    laps += k;
                    seen.fill(None);
                    path.clear();
                    continue;
                }
            }
            seen[j] = Some(path.len());
            path.push((row, j));
            row = (t[row] >> 8) as usize;
            visited += 1;
        }
        assert_eq!(row, p);
        println!("{n} {p} {} {visited} {copied} {laps}", starts.len());
    }
}
