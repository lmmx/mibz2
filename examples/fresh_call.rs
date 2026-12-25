//! Research (decoder-composition--program-retained-ranks): the fresh whole-output call at a
//! forced direct cell. `fresh_call FILE WORKERS CALLS` prints each call's milliseconds and an
//! FNV-1a of 8-byte words of the output, freed between calls.
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let (w, calls): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let cell = mibz2::parallel::Machine::of(w, 2, 20 << 20);
    let mut ms = Vec::new();
    let mut h = 0u64;
    for i in 0..calls {
        let t = Instant::now();
        let out = mibz2::parallel::with_machine(cell.clone(), || {
            mibz2::parallel::with_general_from(2, || mibz2::decode_parallel(&data, w))
        })
        .unwrap();
        ms.push(format!("{:.3}", t.elapsed().as_secs_f64() * 1e3));
        if i + 1 == calls {
            h = out.chunks(8).fold(0xcbf2_9ce4_8422_2325, |h, c| {
                let mut b = [0; 8];
                b[..c.len()].copy_from_slice(c);
                (h ^ u64::from_le_bytes(b)).wrapping_mul(0x100_0000_01b3)
            }) ^ out.len() as u64;
        }
    }
    println!("{} {h:016x}", ms.join(" "));
}
