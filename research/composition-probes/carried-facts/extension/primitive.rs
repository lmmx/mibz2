//! Synthetic 1..64 byte table updates. No decoder input in either timing fixture.
mod sliced {
    include!("sliced.rs");
}
use std::hint::black_box;
use std::time::Instant;

fn main() {
    const REPS: usize = 65536;
    let mut data = [0u8; 8192 + 64];
    let mut rng = 0x5d25367bu32;
    for byte in &mut data {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        *byte = (rng >> 24) as u8;
    }
    for len in 1..=64 {
        for i in 0..=64 {
            let bytes = &data[i..i + len];
            let crc = (i as u32).wrapping_mul(0x25f62131);
            assert_eq!(
                sliced::update(crc, bytes),
                sliced::update_bytewise(crc, bytes)
            );
        }
    }
    println!("round\tlength\tcalls\tns\tchecksum");
    for round in 0..=11 {
        for j in 0..64 {
            let len = ((round * 13 + if round % 2 == 0 { j } else { 63 - j }) % 64) + 1;
            let mut crc = !0u32;
            let t = Instant::now();
            for i in 0..REPS {
                let start = (i * 79) & 8191;
                let bytes = black_box(&data[start..start + len]);
                crc = sliced::update(crc, bytes);
            }
            let stable = black_box(crc);
            let cost = t.elapsed().as_nanos();
            if round != 0 {
                println!("{round}\t{len}\t{REPS}\t{cost}\t{stable:08x}");
            }
        }
    }
}
