//! Correctness transcript only. The clock never links this program.
#![forbid(unsafe_code)]
use mibz2::pooled::par_fused::{decode_into_with_stats, RECOVERY};
use std::io::{self, Read, Write};
use std::sync::atomic::Ordering;

fn main() {
    let mut args = std::env::args().skip(1);
    if let Some(path) = args.next() {
        let data = std::fs::read(path).unwrap();
        let reference = std::fs::read(args.next().unwrap()).unwrap();
        let copies: usize = args.next().unwrap().parse().unwrap();
        let expected: u64 = args.next().unwrap().parse().unwrap();
        let mut at = 0;
        let stats = decode_into_with_stats(&data.repeat(copies), 10, |b| {
            let offset = at % reference.len();
            assert!(b == &reference[offset..offset + b.len()]);
            at += b.len();
        })
        .unwrap();
        assert_eq!(stats.blocks_delivered, expected * copies as u64);
        assert_eq!(at, reference.len() * copies);
        assert!(!stats.fallback && !RECOVERY.load(Ordering::Relaxed));
        println!("{at}");
        return;
    }
    let mut input = io::stdin().lock();
    let mut stream = io::stdout().lock();
    let mut header = [0; 5];
    while input.read_exact(&mut header).is_ok() {
        let mut compressed = vec![0; u32::from_le_bytes(header[1..].try_into().unwrap()) as usize];
        input.read_exact(&mut compressed).unwrap();
        let mut bytes = vec![];
        let outcome = decode_into_with_stats(&compressed, header[0] as usize, |s| {
            bytes.extend_from_slice(s);
        })
        .map(|stats| (stats.blocks_delivered, stats.fallback));
        let fell_back = RECOVERY.swap(false, Ordering::Relaxed);
        writeln!(stream, "{} {fell_back} {outcome:?}", bytes.len()).unwrap();
        stream.write_all(&bytes).unwrap();
        stream.flush().unwrap();
    }
}
