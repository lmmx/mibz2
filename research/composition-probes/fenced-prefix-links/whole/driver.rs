//! Matched whole-call laboratory. No private cache, reuse or input shortcut.
#![forbid(unsafe_code)]
use std::{fs, hint::black_box, time::Instant};

type Outcome = Result<Vec<u8>, String>;

#[inline(never)]
fn run(challenger: bool, direct: bool, b: &[u8], workers: usize) -> (Outcome, usize) {
    if challenger {
        let (r, n) = if direct {
            trial::priced_call(b, workers)
        } else {
            (trial::decode_parallel(b, workers), 0)
        };
        (r.map_err(|e| format!("{e:?}")), n)
    } else {
        let (r, n) = if direct {
            stock::priced_call(b, workers)
        } else {
            (stock::decode_parallel(b, workers), 0)
        };
        (r.map_err(|e| format!("{e:?}")), n)
    }
}
fn equal(a: &Outcome, b: &Outcome, label: &str) {
    match (a, b) {
        (Ok(x), Ok(y)) => {
            assert_eq!(x.len(), y.len(), "{label}");
            if x != y {
                let at = x.iter().zip(y).position(|(a, b)| a != b).unwrap();
                panic!("{label} offset {at}, {} != {}", x[at], y[at]);
            }
        }
        (Err(x), Err(y)) => assert_eq!(x, y, "{label}"),
        (Err(x), Ok(_)) | (Ok(_), Err(x)) => panic!("{label} different acceptance {x}"),
    }
}

fn audit(b: &[u8], name: &str, threads: usize) {
    let expected = run(false, false, b, threads).0;
    let length = expected.as_ref().unwrap().len();
    let mut reach = [0; 2];
    for (i, (c, d)) in [(false, true), (true, true), (true, false)]
        .into_iter()
        .enumerate()
    {
        let (actual, n) = run(c, d, b, threads);
        equal(&expected, &actual, name);
        if d {
            reach[i] = n;
        }
    }
    println!(
        "exact {name} {threads} {} {length} {} {}",
        b.len(),
        reach[0],
        reach[1]
    );
}
fn mutate(b: &[u8], name: &str, n: usize) {
    let mut common = 0;
    let mut errors = 0;
    let mut ok = 0;
    let mut check = |x: &[u8]| {
        let a = run(false, false, x, 1).0;
        let (b, _) = run(false, true, x, 1);
        let (c, _) = run(true, true, x, 1);
        let d = run(true, false, x, 1).0;
        let tag = format!("{name} case {common}, size {}", x.len());
        equal(&a, &b, &tag);
        equal(&a, &c, &tag);
        equal(&a, &d, &tag);
        common += 1;
        errors += usize::from(a.is_err());
        ok += usize::from(a.is_ok());
    };
    check(b);
    for cut in [
        0,
        1,
        2,
        3,
        4,
        8,
        10,
        12,
        b.len() / 2,
        b.len().saturating_sub(3),
        b.len() - 1,
    ] {
        if cut < b.len() {
            check(&b[..cut]);
        }
    }
    let mut x = b.to_vec();
    // Header, block and combined CRC, randomisation, origPtr,
    // Huffman payload and the end of stream. Preserve every error field.
    for i in [
        0,
        3,
        4,
        10,
        11,
        12,
        13,
        14,
        15,
        16,
        17,
        20,
        21,
        b.len() - 5,
        b.len() - 1,
    ] {
        if i < b.len() {
            for bit in [1, 128] {
                x[i] ^= bit;
                check(&x);
                x[i] ^= bit;
            }
        }
    }
    let mut s = 0x24df_2729_1234_5678u64;
    for _ in 0..n {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        let bit = s as usize % (b.len() * 8);
        x[bit / 8] ^= 1 << (bit % 8);
        check(&x);
        x[bit / 8] ^= 1 << (bit % 8);
    }
    println!("mutations {name} {common} {errors} {ok}");
}
fn bench(b: &[u8], name: &str, d: bool, workers: usize, reps: usize, offset: usize) {
    let mut expected = None;
    for round in 0..=reps {
        for j in 0..2 {
            let arm = (round + offset + j) % 2;
            let start = Instant::now();
            let (v, used) = run(arm == 1, d, black_box(b), workers);
            let ns = start.elapsed().as_nanos();
            let output = v.unwrap();
            let n = black_box(&output).len();
            assert_eq!(*expected.get_or_insert(n), n);
            drop(output);
            println!(
                "time {name} {} {workers} {round} {j} {arm} {used} {n} {ns}",
                if d { "direct" } else { "public" }
            );
        }
    }
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let b = fs::read(&args[2]).unwrap();
    match args[1].as_str() {
        "audit" => audit(&b, &args[3], args[4].parse().unwrap()),
        "mutate" => mutate(&b, &args[3], args[4].parse().unwrap()),
        "bench" => bench(
            &b,
            &args[3],
            args[4] == "direct",
            args[5].parse().unwrap(),
            args[6].parse().unwrap(),
            args[7].parse().unwrap(),
        ),
        _ => panic!(),
    }
}
