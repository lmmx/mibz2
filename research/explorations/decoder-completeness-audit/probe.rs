use std::io::{self, Read, Write};

fn main() {
    let mut data = Vec::new();
    io::stdin().read_to_end(&mut data).unwrap();
    let result = match std::env::args().nth(1).as_deref() {
        Some("recover") => {
            let expected = mibz2::decode(&data).unwrap_err();
            assert_eq!(mibz2::decode_parallel(&data, 2).unwrap_err(), expected);
            for limit in [0, 1, 1024] {
                let got = mibz2::placed::contiguous::decode_direct_within(&data, 2, 1, limit);
                assert_eq!(got.unwrap_err(), expected);
            }
            println!(
                "{:?} {:?} {:?}",
                expected.block, expected.bit, expected.kind
            );
            return;
        }
        Some("range") => {
            let mut out = Vec::new();
            let arg = |n| std::env::args().nth(n).unwrap().parse::<u64>().unwrap();
            mibz2::decode_blocks(&data, arg(2), arg(3), 1, mibz2::Kernels::detect(), &mut out).map(
                |r| {
                    assert_eq!(r.end, arg(3));
                    assert_eq!(r.blocks.len(), 1);
                    out
                },
            )
        }
        Some("place") => {
            let cap: usize = std::env::args().nth(2).unwrap().parse().unwrap();
            let mut dst = vec![0xcc; cap];
            let n = mibz2::placed::contiguous::try_decode_into(&data, &mut dst, 2);
            println!("{n:?} {dst:02x?}");
            return;
        }
        Some("budget") => {
            let cap: usize = std::env::args().nth(2).unwrap().parse().unwrap();
            mibz2::placed::contiguous::decode_direct_within(&data, 2, 1, cap).map(|(out, retry)| {
                eprintln!("retry={retry}");
                out
            })
        }
        Some("plain") => mibz2::decode_with::<mibz2::bwt::Plain>(&data, mibz2::Kernels::detect()),
        Some("segmented") => {
            mibz2::decode_with::<mibz2::bwt::Segmented>(&data, mibz2::Kernels::detect())
        }
        Some("cells") => mibz2::decode_with::<mibz2::bwt::Cells>(&data, mibz2::Kernels::detect()),
        Some("open") => {
            mibz2::decode_with::<mibz2::bwt::ForcedOpenCells>(&data, mibz2::Kernels::detect())
        }
        Some("serial") => mibz2::decode(&data),
        Some("parallel") => mibz2::decode_parallel(&data, 2),
        _ => panic!("unknown probe mode"),
    };
    match result {
        Ok(bytes) => io::stdout().write_all(&bytes).unwrap(),
        Err(e) => {
            eprintln!("{:?}", e.kind);
            std::process::exit(1);
        }
    }
}
