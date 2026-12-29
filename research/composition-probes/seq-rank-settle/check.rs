use std::{fs, io::Read, sync::atomic::Ordering};
fn mode(a: usize) {
    mibz2::MODE.store(a, Ordering::Relaxed);
}
fn drain(data: &[u8], size: usize) -> (Vec<u8>, String) {
    let mut r = mibz2::BzReader::new(data);
    let mut out = vec![];
    let mut buf = vec![0; size];
    loop {
        match r.read(&mut buf) {
            Ok(0) => return (out, String::new()),
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(e) => {
                let msg = format!("{e:?}");
                assert_eq!(format!("{:?}", r.read(&mut buf).unwrap_err()), msg);
                return (out, msg);
            }
        }
    }
}
fn parity(data: &[u8], i: usize) {
    mode(0);
    let base = mibz2::decode(data);
    let before = drain(data, 4093);
    for a in 1..=3 {
        mode(a);
        let x = mibz2::decode(data);
        assert!(
            x == base,
            "decode {i} arm {a} {:?} {:?}",
            base.as_ref().err(),
            x.err()
        );
        let after = drain(data, 4093);
        assert!(
            before == after,
            "read {i} arm {a}: {:?} {:?}",
            before.1,
            after.1
        );
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = fs::read(&args[1]).unwrap();
    if args[2] == "mutate" {
        let mut seed = 1234567u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as usize
        };
        for i in 0..1024 {
            let mut d = data.clone();
            match i % 5 {
                0 => d[4 + next() % 14] ^= 1 << (next() % 8),
                1 => d.truncate(next() % d.len()),
                2 => {
                    let j = d.len() - 1 - next() % 10;
                    d[j] ^= 1 << (next() % 8);
                }
                _ => d[next() % data.len()] ^= 1 << (next() % 8),
            }
            if i % 17 == 0 {
                d = [&data[..], &d[..]].concat();
            }
            parity(&d, i);
        }
        println!(
            "1024 edits including concatenations, identical bytes or errors and delivered prefixes"
        );
    } else {
        let want = fs::read(&args[2]).unwrap();
        for a in 0..=3 {
            mode(a);
            assert!(mibz2::decode(&data).unwrap() == want, "decode {a}");
            let (got, err) = drain(&data, 65536);
            assert!(err.is_empty() && got == want, "read {a} {err}");
            drop(got);
            if want.len() < 300_000_000 {
                let mut r = mibz2::BzReader::new(&data[..]);
                let mut first = [0; 37];
                r.read_exact(&mut first).unwrap();
                assert_eq!(first, want[..37]);
                let mut v = vec![11, 12];
                r.read_to_end(&mut v).unwrap();
                assert!(v[..2] == [11, 12] && v[2..] == want[37..]);
            }
        }
        println!("{} {} exact in four arms", args[1], want.len());
    }
}
