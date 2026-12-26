//! The marked build's program.
//! meter_run bits FILE                   the bit of every block the pool would be given
//! meter_run check FILE RAW              the pool with one worker against the bytes that are right
//! meter_run range FILE FROM TO BIT...   the pool with one worker; blocks FROM..TO of those listed count
use mibz2::placed::contiguous::{meter_bits, meter_drive};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let data = std::fs::read(&a[1]).unwrap();
    // zero pages, as the decoder's own destination is; more than any range here decodes to
    let mut out = vec![0u8; 3 << 30];
    match a[0].as_str() {
        "bits" => meter_bits(&data).iter().for_each(|b| println!("{b}")),
        "check" => {
            let raw = std::fs::read(&a[2]).unwrap();
            let bits = meter_bits(&data);
            let n = meter_drive(&data, &bits, usize::MAX, usize::MAX, &mut out).expect("sound file");
            assert!(out[..n] == raw[..], "wrong bytes");
            println!("{} blocks, {n} bytes the same", bits.len());
        }
        "range" => {
            let (from, to) = (a[2].parse().unwrap(), a[3].parse().unwrap());
            let bits: Vec<u64> = a[4..].iter().map(|x| x.parse().unwrap()).collect();
            assert!(from < to && to <= bits.len());
            meter_drive(&data, &bits, from, to, &mut out);
            assert_eq!(mibz2::meter::counted(), (from, to), "the pool did not stand still at the range's ends");
            println!("counted {from}..{to}");
        }
        _ => panic!("bits, check or range"),
    }
}
