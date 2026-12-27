use std::io::{self, Read, Write};

fn main() {
    let mut data = Vec::new();
    io::stdin().read_to_end(&mut data).unwrap();
    let result = match std::env::args().nth(1).as_deref() {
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
        Some("serial") => mibz2::decode(&data),
        Some("parallel") => mibz2::decode_parallel(&data, 2),
        _ => panic!("expected serial or parallel"),
    };
    match result {
        Ok(bytes) => io::stdout().write_all(&bytes).unwrap(),
        Err(e) => {
            eprintln!("{:?}", e.kind);
            std::process::exit(1);
        }
    }
}
