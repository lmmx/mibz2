#[path = "/home/user/mibz2/research/explorations/compressed-front-end/cfe/src/bz.rs"]
#[allow(dead_code)]
mod bz;
fn main() { for f in ["text", "cargo", "rustc"] { let d = std::fs::read(format!("/home/user/mibz2/corpora/other/{f}.bz2")).unwrap();
    let (mut n, mut k, mut short, mut far) = (0u64, 0u64, 0u64, 0u64); for b in bz::blocks(&d).iter() { for (i, &s) in b.syms.iter().enumerate() { n += 1; if s == 255 { k += 1; if b.bits[i] < 10 { short += 1 } } if b.bits[i] > 10 { far += 1 } } }
    println!("{f}: symbols {n}, symbol 255 {k} ({:.3}%), with a code under 10 bits {short} ({:.3}%), codes over 10 bits {:.2}%", 100.0 * k as f64 / n as f64, 100.0 * short as f64 / n as f64, 100.0 * far as f64 / n as f64); } }
