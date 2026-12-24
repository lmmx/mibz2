#![forbid(unsafe_code)]
#[path = "../../../tests/common/mod.rs"]
mod common;
use std::{env, fs, hint::black_box, time::Instant};

fn check(a: &[u8], b: &[u8], fact: usize) {
    assert_eq!(a.len(), fact * b.len());
    for (i, slice) in a.chunks(b.len().max(1)).enumerate() {
        if slice != b {
            panic!(
                "copy {i} differs at {:?}",
                slice.iter().zip(b).position(|(x, y)| x != y)
            )
        }
    }
}

fn bench(data: &[u8], raw: &[u8], repeat: usize, reps: usize, threads: usize) {
    println!("route,threads,rep,arm,workers,ns,out,attempts,built,finished");
    for mode in [0, 1] {
        let route = if mode == 0 { "public" } else { "budget" };
        for rep in 0..=reps {
            for k in 0..2 {
                let candidate = (rep + k) % 2 == 1;
                let arm = if candidate { "moving" } else { "shipped" };
                let _ = trial::research_hits();
                let start = Instant::now();
                let (decoded, workers) = match (mode, candidate) {
                    (0, false) => (mibz2::decode_parallel(black_box(data), threads).unwrap(), 0),
                    (0, true) => (trial::decode_parallel(black_box(data), threads).unwrap(), 0),
                    (_, false) => {
                        mibz2::research_direct(black_box(data), threads).expect("control budget")
                    }
                    (_, true) => {
                        trial::research_direct(black_box(data), threads).expect("trial budget")
                    }
                };
                black_box(&decoded);
                let ns = start.elapsed().as_nanos();
                let [a, b, c] = trial::research_hits();
                check(&decoded, raw, repeat);
                println!(
                    "{route},{threads},{rep},{arm},{workers},{ns},{},{a},{b},{c}",
                    decoded.len()
                );
                drop(decoded);
            }
        }
    }
}

#[derive(Default)]
struct Audit {
    count: usize,
    errors: usize,
    budget: usize,
    passed: usize,
    attempts: [usize; 3],
}
impl Audit {
    fn one(&mut self, input: &[u8], original: Option<&[u8]>) {
        let ctrl = mibz2::decode_parallel(input, 4).map_err(|e| format!("{e:?}"));
        let got = trial::decode_parallel(input, 4).map_err(|e| format!("{e:?}"));
        if ctrl != got {
            panic!(
                "case {} out {} vs {}, errors {:?} {:?}",
                self.count,
                ctrl.as_ref().map_or(0, Vec::len),
                got.as_ref().map_or(0, Vec::len),
                ctrl.err(),
                got.err()
            );
        }
        if let Some(expect) = original {
            check(got.as_ref().unwrap(), expect, 1)
        }
        if let Some((raw, _)) = trial::research_direct(input, 4) {
            self.budget += 1;
            check(
                &raw,
                ctrl.as_ref()
                    .expect("speculative attempt accepted an error"),
                1,
            )
        }
        self.errors += usize::from(got.is_err());
        self.count += 1;
        let v = trial::research_hits();
        self.passed += usize::from(v[2] > 0);
        for (i, a) in v.into_iter().enumerate() {
            self.attempts[i] += a
        }
    }
    fn report(&mut self, category: &str) {
        println!("{category}, cases {}, errors {}, direct accepted {}, cases exercising new path {}, attempts/built/accepted {:?}",self.count,self.errors,self.budget,self.passed,self.attempts);
        *self = Self::default();
    }
}
fn audit() {
    let mut a = Audit::default();
    let mut seed = 0x589de86b12a537u64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as usize
    };
    let mut records = Vec::new();
    for k in 0..12000 {
        records.extend_from_slice(
            format!(
                "<key id={:04} slot={:05}>mixed example {}</key>\n",
                k % 47,
                random() % 18000,
                random() % 198
            )
            .as_bytes(),
        );
        if k % 31 == 0 {
            records.resize(
                records.len() + [4, 5, 6, 7, 254, 255, 256, 259, 260, 1203][(k / 31) % 10],
                b'3',
            )
        }
    }
    let raw_cases = [
        vec![],
        vec![255],
        vec![3; 1300000],
        b"aba".repeat(300000),
        (0..1300000).map(|i| (i & 255) as u8).collect(),
        (0..900011).map(|_| random() as u8).collect(),
        records.clone(),
    ];
    let mut cat = Vec::new();
    let mut expect = Vec::new();
    for (i, raw) in raw_cases.iter().enumerate() {
        for level in [1, 4, 9] {
            let data = common::compress(raw, level);
            a.one(&data, Some(raw));
            if level == [1, 4, 9][i % 3] {
                cat.extend_from_slice(&data);
                expect.extend_from_slice(raw)
            }
        }
    }
    a.one(&cat, Some(&expect));
    a.report("breadth and concatenation");
    // Free choice of last column, including multiply represented rotations.
    for n in [65536, 89999, 100002, 300003] {
        for k in 0..12 {
            let mut v = Vec::with_capacity(n);
            while v.len() < n {
                let d = match k % 4 {
                    0 => 1 + random() % 31,
                    1 => 1 + random() % 127,
                    2 => 1 + random() % 15,
                    _ => [1, 2, 4, 8, 127, 128, 254][random() % 7],
                };
                let c = b'A' + (random() % 13) as u8;
                v.resize(n.min(v.len() + d), c);
            }
            let p = [0, (n - 1) as u32, (random() % n) as u32, n as u32][k % 4];
            let known = common::reference(&v, p);
            let mut s = common::Spec::of(v, p);
            s.crc = Some(known.as_ref().map_or(0, |v| common::crc32(v)));
            let data = common::craft(9, &[s], None);
            a.one(&data, known.as_deref());
        }
    }
    for n in [90000, 148999] {
        for v in [
            vec![b'a'; n],
            b"bbaa".repeat(n / 4),
            b"baabababaabb".repeat(n / 12),
        ] {
            for p in [0, 1, (v.len() - 1) as u32] {
                let known = common::reference(&v, p);
                let data = common::craft(9, &[common::Spec::of(v.clone(), p)], None);
                a.one(&data, known.as_deref());
            }
        }
    }
    a.report("crafted columns");
    let c = common::compress(&records[..260000], 9);
    for j in [
        0,
        1,
        2,
        3,
        4,
        5,
        10,
        12,
        14,
        17,
        50,
        100,
        c.len() / 2,
        c.len() - 10,
        c.len() - 1,
    ] {
        a.one(&c[..j], None);
    }
    for i in (0..145)
        .chain(c.len() * 8 - 80..c.len() * 8)
        .chain((0..144).map(|_| random() % (c.len() * 8)))
    {
        let mut v = c.clone();
        v[i / 8] ^= 1 << (7 - i % 8);
        a.one(&v, None);
    }
    for idx in [0, 1, 4, 10, 12, 17, c.len() / 3, c.len() - 2] {
        let mut v = cat.clone();
        let mut y = c.clone();
        y[idx] ^= 0x80;
        v.extend_from_slice(&y);
        v.extend_from_slice(&c);
        a.one(&v, None)
    }
    a.report("corruption and truncation");
}
fn main() {
    let v: Vec<_> = env::args().collect();
    if v[1] == "audit" {
        audit();
        return;
    }
    let repeat = v[3].parse().unwrap();
    let data = fs::read(&v[1]).unwrap().repeat(repeat);
    let raw = fs::read(&v[2]).unwrap();
    bench(
        &data,
        &raw,
        repeat,
        v[4].parse().unwrap(),
        v[5].parse().unwrap(),
    );
}
