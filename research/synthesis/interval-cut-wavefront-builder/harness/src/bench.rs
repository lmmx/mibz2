//! Exploratory single-threaded replay of dumped run records (README section 4): decides nothing.
use std::io::{Read, Write};
use std::time::Instant;

pub type Block = (Vec<u16>, u32, u32);

pub fn write(path: &str, v: &[Block]) -> std::io::Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    for (r, n, p) in v {
        f.write_all(&(r.len() as u32).to_le_bytes())?;
        f.write_all(&n.to_le_bytes())?;
        f.write_all(&p.to_le_bytes())?;
        for x in r {
            f.write_all(&x.to_le_bytes())?;
        }
    }
    Ok(())
}

pub fn read(path: &str) -> std::io::Result<Vec<Block>> {
    let mut b = Vec::new();
    std::fs::File::open(path)?.read_to_end(&mut b)?;
    let u = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let mut v = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let (len, n, p) = (u(i) as usize, u(i + 4), u(i + 8));
        i += 12;
        let r = (0..len)
            .map(|k| u16::from_le_bytes([b[i + 2 * k], b[i + 2 * k + 1]]))
            .collect();
        i += 2 * len;
        v.push((r, n, p));
    }
    Ok(v)
}

/// bench DUMP ARM REPS
pub fn run(a: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    if a[1] == "census" {
        return census(&a[0]);
    }
    let blocks = read(&a[0])?;
    crate::wave::PHASES_ON.store(true, std::sync::atomic::Ordering::SeqCst);
    crate::wave::UNSORTED.store(
        std::env::var_os("WAVE_UNSORTED").is_some(),
        std::sync::atomic::Ordering::SeqCst,
    );
    let reps: usize = a[2].parse()?;
    let arm = a[1].as_str();
    crate::wave2::PHASES_ON.store(true, std::sync::atomic::Ordering::SeqCst);
    crate::wave2::UNSORTED.store(
        std::env::var_os("WAVE_UNSORTED").is_some(),
        std::sync::atomic::Ordering::SeqCst,
    );
    if arm == "check" || arm == "check2" {
        let mut bad = 0;
        for (i, (r, n, p)) in blocks.iter().enumerate() {
            let x = crate::reference::residual(r, *n, *p);
            let y = if arm == "check" {
                crate::wave::residual(r, *n, *p)
            } else {
                crate::wave2::residual(r, *n, *p)
            };
            if !crate::same(&x, &y) {
                bad += 1;
                if bad < 5 {
                    eprintln!("mismatch block {i}: {}", crate::diff(&x, &y));
                }
            }
        }
        println!("{arm}: {} blocks, {bad} mismatches", blocks.len());
        return Ok(());
    }
    let f: fn(&[u16], u32, u32) -> Option<mibz2::ideal::construction::Substitute> = match arm {
        "fast" => crate::fast::residual,
        "wave" => crate::wave::residual,
        "wave2" => crate::wave2::residual,
        "reference" => crate::reference::residual,
        _ => return Err("unknown bench arm".into()),
    };
    for rep in 0..reps {
        crate::wave::phases_reset();
        crate::wave2::phases_reset();
        let t = Instant::now();
        let mut built = 0;
        for (r, n, p) in &blocks {
            built += usize::from(f(r, *n, *p).is_some());
        }
        let e = t.elapsed().as_nanos() as f64 / blocks.len() as f64;
        println!(
            "{arm} rep {rep}: {} blocks, built {built}, {:.1} us/block; {}",
            blocks.len(),
            e / 1e3,
            if arm == "wave2" {
                crate::wave2::phases_report(blocks.len())
            } else {
                crate::wave::phases_report(blocks.len())
            }
        );
    }
    Ok(())
}

fn snapped(counts: &[u32; 256], n: usize, k: usize) -> usize {
    let target = (k * n / 16) as i64;
    let (mut best, mut acc) = (0i64, 0i64);
    for &c in counts {
        if c > 0 {
            acc += i64::from(c);
            if (acc - target).abs() < (best - target).abs() {
                best = acc;
            }
        }
    }
    best as usize
}

/// Untimed census (README section 5): per exit group, the birth-depth payload (letters acquired
/// since the lineage's birth: the leftmost child in first-target order inherits, the others are
/// born with the whole current history), and per block the peak floor.
/// Prints one line per block: block n groups subpieces sum_delta sum_delta2 max_delta
/// overflow8 overflow16 peak_floor_pieces peak_floor_subpieces, then a histogram.
pub fn census(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let blocks = read(path)?;
    let mut hist = vec![0u64; 257];
    println!("block\tn\tgroups\tsubpieces\tsum_delta\tsum_delta2\tmax_delta\toverflow8\toverflow16\tpeak_floor\tpeak_sub");
    for (bi, (records, n, _p)) in blocks.iter().enumerate() {
        let n = *n;
        let (mut start, mut byte) = (Vec::new(), Vec::new());
        let mut counts = [0u32; 256];
        let (mut row, mut prev) = (0u32, u32::MAX);
        for &r in records {
            let (c, w) = (u32::from(r >> 8), u32::from(r & 255));
            if w == 0 {
                continue;
            }
            if c != prev {
                start.push(row);
                byte.push(c as u8);
                prev = c;
            }
            counts[c as usize] += w;
            row += w;
        }
        start.push(n);
        let runs = byte.len();
        let mut nextf = [0u32; 256];
        let mut acc = 0;
        for c in 0..256 {
            nextf[c] = acc;
            acc += counts[c];
        }
        let lfs: Vec<u32> = (0..runs)
            .map(|j| {
                let c = usize::from(byte[j]);
                let v = nextf[c];
                nextf[c] += start[j + 1] - start[j];
                v
            })
            .collect();
        let run_of = |x: u32| start.partition_point(|&s| s <= x) - 1;
        let (lo, hi) = (snapped(&counts, n as usize, 1) as u32, snapped(&counts, n as usize, 4) as u32);
        let (mut first, mut stop) = ([u32::MAX; 256], [0u32; 256]);
        let mut j = run_of(lo);
        while start[j] < hi {
            let (a, b) = (start[j].max(lo), start[j + 1].min(hi));
            let c = usize::from(byte[j]);
            if first[c] == u32::MAX {
                first[c] = lfs[j] + (a - start[j]);
            }
            stop[c] = lfs[j] + (b - start[j]);
            j += 1;
        }
        // pieces: (x, w, o, birth length); floors in row order by letter lists
        let mut floor: Vec<(u32, u32, u32, u32)> = (0..256)
            .filter(|&c| first[c] != u32::MAX)
            .map(|c| (first[c], stop[c] - first[c], first[c], 0))
            .collect();
        let mut h = 0u32;
        let (mut groups, mut subs, mut sd, mut sd2, mut md, mut o8, mut o16) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
        let (mut peak, mut peak_sub) = (0usize, 0usize);
        while !floor.is_empty() {
            peak = peak.max(floor.len());
            let mut lists: Vec<Vec<(u32, u32, u32, u32)>> = vec![Vec::new(); 256];
            let mut ns = 0usize;
            for &(x0, w0, o0, bl) in &floor {
                let end0 = x0 + w0;
                let a = x0.max(lo).min(end0);
                let b = end0.min(hi).max(a);
                // children of this piece in first-target order: [x0,a), [a,b) exit, [b,end0)
                let mut inherit = true;
                let mut parts = Vec::new();
                for (x, e, exit) in [(x0, a, false), (a, b, true), (b, end0, false)] {
                    if x < e {
                        let pbl = if inherit { bl } else { h + 1 };
                        inherit = false;
                        parts.push((x, e, exit, pbl));
                    }
                }
                for (x, e, exit, pbl) in parts {
                    if exit {
                        let d = u64::from(h + 1 - pbl);
                        groups += 1;
                        sd += d;
                        sd2 += d * d;
                        md = md.max(d);
                        o8 += d.saturating_sub(1) / 8;
                        o16 += d.saturating_sub(1) / 16;
                        hist[(d as usize).min(256)] += 1;
                        continue;
                    }
                    let (mut x, mut o) = (x, o0 + (x - x0));
                    let mut j = run_of(x);
                    let mut first_sub = true;
                    loop {
                        let en = start[j + 1].min(e);
                        let c = usize::from(byte[j]);
                        let sbl = if first_sub { pbl } else { h + 1 };
                        first_sub = false;
                        lists[c].push((lfs[j] + (x - start[j]), en - x, o, sbl));
                        ns += 1;
                        if en == e {
                            break;
                        }
                        o += en - x;
                        x = en;
                        j += 1;
                    }
                }
            }
            subs += ns as u64;
            peak_sub = peak_sub.max(ns);
            floor = lists.into_iter().flatten().collect();
            h += 1;
        }
        println!("{bi}\t{n}\t{groups}\t{subs}\t{sd}\t{sd2}\t{md}\t{o8}\t{o16}\t{peak}\t{peak_sub}");
    }
    print!("# delta histogram (delta: groups; 256 = 256 or more):");
    for (d, &c) in hist.iter().enumerate() {
        if c > 0 {
            print!(" {d}:{c}");
        }
    }
    println!();
    Ok(())
}
