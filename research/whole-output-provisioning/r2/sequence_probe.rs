//! Sequence study, staged only: `sequence_probe ARM WORKERS FILE...`. One process decodes each
//! FILE once, in order, and reports every call: what a caller sees with different files, the
//! first call included.
//!   fresh  a new destination per call (`decode_parallel`'s direct route), freed after use
//!   into   the proposed function used as documented: the first output is kept and later calls
//!          decode into it; one that does not fit is refused, decoded fresh, and replaces it
//!   roomy  as `into`, but the caller starts with a 1 GiB zeroed buffer
use mibz2::placed::contiguous::{attempt_kept, try_decode_into};
use std::time::Instant;

fn hash(b: &[u8]) -> u64 {
    let mut h = b.len() as u64;
    let mut it = b.chunks_exact(8);
    for c in &mut it {
        h = (h ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    }
    it.remainder().iter().fold(h, |h, &x| (h ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3))
}
fn hwm() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    s.lines().find_map(|l| l.strip_prefix("VmHWM:")?.split_whitespace().next()?.parse().ok()).unwrap()
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (arm, workers) = (a[0].as_str(), a[1].parse::<usize>().unwrap());
    let files: Vec<Vec<u8>> = a[2..].iter().map(|f| std::fs::read(f).unwrap()).collect();
    let fresh = |d: &[u8]| attempt_kept(d, workers, None, None, None).expect("direct route").0.unwrap();
    let mut kept: Option<Vec<u8>> = None;
    let mut calls = Vec::new();
    for (i, d) in files.iter().enumerate() {
        let t = Instant::now();
        if arm == "roomy" && i == 0 {
            kept = Some(vec![0; 1 << 30]);
        }
        let fit = kept.as_mut().and_then(|v| try_decode_into(d, v, workers));
        let refused = kept.is_some() && fit.is_none();
        let mut own = None;
        let n = match fit {
            Some(n) => n,
            None => {
                if refused {
                    // too small: let it go before asking for a larger one
                    kept = None;
                }
                let v = fresh(d);
                let n = v.len();
                if arm == "fresh" { own = Some(v) } else { kept = Some(v) }
                n
            }
        };
        let call = t.elapsed().as_secs_f64() * 1e3;
        let h = hash(&own.as_ref().or(kept.as_ref()).unwrap()[..n]);
        let t = Instant::now();
        drop(own);
        let free = t.elapsed().as_secs_f64() * 1e3;
        calls.push(format!("{{\"file\":\"{}\",\"out\":{n},\"hash\":\"{h:016x}\",\"call_ms\":{call:.3},\"free_ms\":{free:.3},\"refused\":{refused}}}", a[2 + i].rsplit('/').next().unwrap()));
    }
    let t = Instant::now();
    drop(kept);
    println!("{{\"arm\":\"{arm}\",\"hwm_kib\":{},\"last_free_ms\":{:.3},\"calls\":[{}]}}", hwm(), t.elapsed().as_secs_f64() * 1e3, calls.join(","));
}
