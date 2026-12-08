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
