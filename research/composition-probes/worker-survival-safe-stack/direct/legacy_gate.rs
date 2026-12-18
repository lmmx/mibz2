#![forbid(unsafe_code)]
//! Independent untimed verifier. Always use the pinned, original driver
//! for costs. A flipped bit or a clipped member need not be an error.
use std::{env, fs, io::Read, sync::Arc};

fn fold(b: &[u8]) -> u64 {
    let mut s = b.chunks_exact(8);
    let sum = s.by_ref().fold(0u64, |v, word| {
        v.wrapping_add(u64::from_le_bytes(word.try_into().unwrap()))
    });
    s.remainder()
        .iter()
        .fold(sum, |v, &x| v.wrapping_add(u64::from(x)))
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let input: Arc<[u8]> = Arc::from(fs::read(&args[1]).unwrap());
    let valid = args.len() == 4;
    let check = |route: &str, r: Result<Vec<u8>, mibz2::Error>| {
        if valid {
            let expected = fs::read(&args[2]).unwrap();
            let n = args[3].parse::<usize>().unwrap();
            let bytes = r.unwrap();
            assert_eq!(bytes.len(), expected.len() * n);
            assert!(bytes.chunks(expected.len()).all(|x| x == expected));
            println!("{route} {} {:016x}", bytes.len(), fold(&bytes));
        } else {
            let Err(e) = r else {
                panic!("accepted malformed fixture")
            };
            println!("{route} {:?}", e.kind);
        }
    };
    check("seq", mibz2::decode(&input));
    check("parallel", mibz2::decode_parallel(&input, 2));
    check(
        "placed",
        mibz2::placed::contiguous::budget::guarded(&input, 2).map(|p| p.0),
    );
    if valid {
        check(
            "probe",
            mibz2::placed::contiguous::budget::probe(&input, 2, 2, usize::MAX).map(|p| p.0),
        );
    }
    let mut reader = mibz2::BzReader::parallel_in_memory_as(Arc::clone(&input), 3, Some(2));
    let mut output = Vec::new();
    match reader.read_to_end(&mut output) {
        Ok(_) => check("pool", Ok(output)),
        Err(e) => {
            assert!(!valid);
            let value = e.get_ref().unwrap().downcast_ref::<mibz2::Error>().unwrap();
            println!("pool {:?}", value.kind);
        }
    }
}
