use super::*;
use mibz2::{bwt::Segmented, Error, Scratch};
use std::collections::BTreeSet;

fn records(l: &[u8]) -> Vec<u16> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < l.len() {
        let mut j = i + 1;
        while j < l.len() && j - i < 127 && l[j] == l[i] {
            j += 1;
        }
        out.push((u16::from(l[i]) << 8) | (j - i) as u16);
        i = j;
    }
    out
}
fn audit_column(l: &[u8], p: usize, parse: Parse) -> phrase::Column {
    let r = records(l);
    let orig = Original::new(&r, p);
    let u = construct(&r, p, parse);
    orig.check(&u, parse);
    assert_eq!(u.walk(l.len()), orig.walk());
    if parse.arm == "a+" {
        let mut z = crate::zipper::Zipper::default();
        let mut counts = [0u32; 256];
        for &a in l {
            counts[usize::from(a)] += 1;
        }
        z.build(&r, &counts, p as u32);
        assert!(z.occupied()[0] <= l.len());
        let mut idx = 0;
        let mut offset = 0;
        z.check(u.p, u.skip, |word, width| {
            let run = u.runs[idx];
            assert_eq!(word, u.words[run.id]);
            offset += width;
            assert!(offset <= run.width);
            if offset == run.width {
                offset = 0;
                idx += 1;
            }
        });
        assert_eq!((idx, offset), (u.runs.len(), 0));
    }
    if parse.arm == "d+" {
        let mut z = crate::direct::Zipper::default();
        let mut counts = [0u32; 256];
        for &a in l {
            counts[usize::from(a)] += 1;
        }
        z.build(&r, &counts, p as u32);
        assert!(z.occupied()[0] <= l.len());
        let mut idx = 0;
        let mut offset = 0;
        z.check(u.p, u.skip, |word, width| {
            let run = u.runs[idx];
            assert_eq!(word, u.words[run.id]);
            offset += width;
            assert!(offset <= run.width);
            if offset == run.width {
                offset = 0;
                idx += 1;
            }
        });
        assert_eq!((idx, offset), (u.runs.len(), 0));
    }
    measure(&u);
    u
}

#[test]
fn exhaustive() {
    let (mut columns, mut marks, mut checked) = (0, 0, 0);
    for (letters, limit) in [(2usize, 10), (3, 7)] {
        for n in 1..=limit {
            for mut word in 0..letters.pow(n) {
                let mut l = Vec::new();
                for _ in 0..n {
                    l.push([48, 52, 79][word % letters]);
                    word /= letters;
                }
                columns += 1;
                for p in 0..l.len() {
                    marks += 1;
                    let r = records(&l);
                    for b in [0, 48, 52, 79, 255] {
                        let orig = Original::new(&r, p);
                        let (u, d) = crate::singleton::transplant(&r, p, b);
                        crate::singleton::check(&orig, &u, b);
                        assert_eq!(u.walk(l.len()), orig.walk());
                        assert!(l.len() <= measure(&u).m + d.exterior_thin + 1);
                    }
                    for parse in ARMS {
                        audit_column(&l, p, parse);
                        checked += 1;
                    }
                }
            }
        }
    }
    eprintln!("{columns} columns {marks} marks {checked} arm/mark pairs");
}

#[test]
fn sharp_contracts() {
    // Reverse prefix order is essential on a fall.
    let u = audit_column(&[1, 0, 1], 0, ARMS[2]);
    assert_eq!(u.words, [vec![1, 0], vec![1]]);
    assert_eq!((u.p, u.skip), (0, 1));
    assert_eq!(u.walk(3), [0, 1, 0]);
    // A disconnected marked 2-cycle. Applying the initial skip again,
    // or walking n' steps once, gives the wrong truncation.
    let u = audit_column(&[0, 0, 1, 0], 3, ARMS[1]);
    assert_eq!((u.p, u.skip, u.n), (2, 1, 3));
    assert_eq!(u.walk(4), [1, 0, 1, 0]);
    // Two deleted rows turn three runs into four.
    let u = audit_column(&[2, 0, 0, 1, 1, 1], 0, ARMS[1]);
    assert_eq!(
        (u.work.input_runs, u.runs.len(), u.work.internal),
        (3, 4, 2)
    );
    // Widest legal monotone path, maximum possible skip.
    let l: Vec<u8> = std::iter::once(255).chain(0..255).collect();
    let u = audit_column(&l, 255, ARMS[1]);
    assert_eq!((u.n, u.skip, u.words[0].len()), (1, 255, 256));
    // Capped runs are never word boundaries.
    let mut l = vec![2; 257];
    l.extend([0; 127]);
    l.extend([1; 16]);
    l.extend([2; 17]);
    l.extend([0; 128]);
    for p in 0..l.len() {
        for parse in [ARMS[0], ARMS[1], ARMS[2]] {
            audit_column(&l, p, parse);
        }
    }
}

#[test]
fn nonmonotone_cannot_use_one_terminator() {
    // No fixed terminator works for tiers 0,2,1.
    let r = records(&[0, 1, 0, 2, 1, 2]);
    let o = Original::new(&r, 0);
    let g = |a: u8| [0, 2, 1][a as usize];
    let d = |z: usize| g(o.l[z]) < g(o.f[z]);
    let mut words = Vec::new();
    for x in (0..6).filter(|&x| !d(x)) {
        let mut z = x;
        let mut word = vec![];
        loop {
            word.push(o.f[z]);
            z = o.psi[z];
            if !d(z) {
                break;
            }
        }
        assert_eq!(z, x);
        words.push(word);
    }
    assert_eq!(words, [vec![0], vec![0, 1], vec![2, 1], vec![2]]);
    for term in [-1i16, 3] {
        let keys: Vec<Vec<_>> = words
            .iter()
            .map(|w| w.iter().copied().map(i16::from).chain([term]).collect())
            .collect();
        assert!(!keys.is_sorted());
    }
}

/// Oracle decode with the new inverse only where Open admits the block.
/// Scanner owns concatenation and the stored stream checksum. The block
/// still checks the checksum it was given before output is committed.
fn decode(data: &[u8], parse: Parse, accepts: &mut usize) -> Result<Vec<u8>, Error> {
    let k = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(data));
    let mut runs = Runs::default();
    let mut scratch = Scratch::<Segmented>::default();
    let mut out = Vec::new();
    let mut syms = Vec::new();
    while let Event::Block {
        index,
        bit,
        symbols: b,
        ..
    } = scanner.next(syms)?
    {
        let block = || Error {
            kind: ErrorKind::BadOrigPtr,
            block: Some(index),
            bit: Some(bit),
        };
        let err = |kind| Error { kind, ..block() };
        let mut done = false;
        if runs::takes_runs(&b) {
            let n = runs::front(&b, &mut runs, k).map_err(err)?;
            let p = b.orig_ptr as usize;
            if p >= n {
                return Err(block());
            }
            let records = runs.records();
            let c0 = measure(&construct(records, p, ARMS[0]));
            if route(&b, n, records.len(), c0).starts_with("open_") {
                *accepts += 1;
                let u = construct(records, p, parse);
                out.extend(finish(&u.walk(n), b.crc, k).map_err(err)?);
                done = true;
            }
        }
        if !done {
            mibz2::decode_block(&b, k, &mut scratch, &mut out).map_err(err)?;
        }
        syms = b.syms;
    }
    Ok(out)
}

#[test]
fn full_stream_errors() {
    let data = std::fs::read(std::env::var("PHRASE_FIXTURE").unwrap()).unwrap();
    let mut accepts = 0;
    let mut trials = 0;
    let mut errors = BTreeSet::new();
    let mut check = |v: &[u8]| {
        let stock = mibz2::decode(v);
        let r = decode(v, ARMS[1 + trials % 8], &mut accepts);
        if let Err(e) = &stock {
            errors.insert(
                format!("{:?}", e.kind)
                    .split([' ', '('])
                    .next()
                    .unwrap()
                    .to_owned(),
            );
        }
        assert_eq!(r, stock);
        if trials % 127 == 0 {
            assert_eq!(r, mibz2::decode_parallel(v, 10));
        }
        trials += 1;
    };
    check(&data);
    check(&[&data[..], &data[..]].concat());
    check(&[&data[..], b"!"].concat());
    for n in 0..data.len() {
        check(&data[..n]);
    }
    for bit in 0..data.len() * 8 {
        let mut copy = data.clone();
        copy[bit / 8] ^= 128 >> (bit % 8);
        check(&copy);
    }
    assert!(accepts > 30);
    for name in [
        "BlockCrc",
        "StreamCrc",
        "Truncated",
        "BadOrigPtr",
        "TrailingData",
    ] {
        assert!(errors.contains(name), "{errors:?}");
    }
    eprintln!("{trials} streams, {accepts} admitted blocks, errors {errors:?}");
    let k = Kernels::detect();
    for n in [4, 9, 14] {
        assert_eq!(finish(&vec![7; n], 0, k), Err(ErrorKind::RunUnfinished));
    }
}
