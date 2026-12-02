#![forbid(unsafe_code)]
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, Symbols, BLOCK_MAGIC};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{ErrorKind, Kernels};
use std::hint::black_box;
use std::time::Instant;

type Answer = Result<(Vec<u8>, [u32; 256]), ErrorKind>;
fn control(b: &Symbols, k: Kernels) -> Answer {
    let mut out = Vec::new();
    let mut counts = [0; 256];
    mibz2::mtf::mtf(b, &mut out, &mut counts, k)?;
    Ok((out, counts))
}
fn parallel<T: Send, F: Fn(usize) -> T + Sync>(n: usize, workers: usize, f: F) -> Vec<T> {
    if workers == 1 {
        return (0..n).map(f).collect();
    }
    let mut rows = std::thread::scope(|s| {
        let mut joins = Vec::new();
        let f = &f;
        for lane in 0..workers.min(n) {
            joins.push(s.spawn(move || {
                (lane..n)
                    .step_by(workers)
                    .map(|i| (i, f(i)))
                    .collect::<Vec<_>>()
            }));
        }
        joins
            .into_iter()
            .flat_map(|j| j.join().unwrap())
            .collect::<Vec<_>>()
    });
    rows.sort_unstable_by_key(|x| x.0);
    rows.into_iter().map(|x| x.1).collect()
}
#[derive(Clone)]
struct Meta {
    order: [u8; 256],
    length: usize,
    error: Option<ErrorKind>,
}
fn summary(b: &Symbols, moves: bool) -> Meta {
    let mut order = std::array::from_fn(|i| i as u8);
    let (mut run, mut weight, mut length) = (0usize, 1usize, 0usize);
    let mut error = None;
    for &symbol in &b.syms {
        if symbol <= 1 {
            if weight >= 2 * 1024 * 1024 {
                error = Some(ErrorKind::RunTooLong);
                break;
            }
            run += (usize::from(symbol) + 1) * weight;
            weight <<= 1;
            continue;
        }
        length += run;
        run = 0;
        weight = 1;
        if symbol == b.eob {
            break;
        }
        if moves {
            let j = usize::from(symbol - 1);
            let value = order[j];
            order.copy_within(0..j, 1);
            order[0] = value;
        }
        length += 1;
    }
    Meta {
        order,
        length,
        error,
    }
}
fn candidate(b: &Symbols, k: Kernels, target: usize, workers: usize, state: bool) -> Answer {
    let q = usize::from(b.eob - 1);
    let stop = b
        .syms
        .iter()
        .position(|&s| s == b.eob)
        .map_or(b.syms.len(), |i| i + 1);
    let mut parts = Vec::new();
    let mut start = 0;
    while start < stop {
        let mut end = (start + target).min(stop);
        while end < stop && b.syms[end - 1] <= 1 {
            end += 1;
        }
        parts.push(Symbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: std::array::from_fn(|i| i as u8),
            syms: b.syms[start..end].to_vec(),
            eob: b.eob,
            max_len: 0,
        });
        start = end;
    }
    let mut metas = parallel(parts.len(), workers, |i| summary(&parts[i], state));
    let mut total = 0;
    for (part, meta) in parts.iter_mut().zip(&metas) {
        total += meta.length;
        if total > b.max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        if let Some(e) = &meta.error {
            return Err(e.clone());
        }
        part.max_len = meta.length;
    }
    let mut maps = Vec::new();
    let mut incoming = b.seq_to_unseq;
    if state {
        for meta in &metas {
            maps.push(incoming);
            incoming = std::array::from_fn(|i| incoming[usize::from(meta.order[i])]);
        }
        for (part, map) in parts.iter_mut().zip(maps.iter()) {
            part.seq_to_unseq = *map;
        }
    }
    let mut pieces = parallel(parts.len(), workers, |i| control(&parts[i], k));
    if !state {
        for (piece, meta) in pieces.iter().zip(metas.iter_mut()) {
            let (out, _) = piece.as_ref().unwrap();
            let mut seen = [false; 256];
            let mut used = 0;
            for &value in out.iter().rev() {
                if !seen[usize::from(value)] {
                    meta.order[used] = value;
                    used += 1;
                    seen[usize::from(value)] = true;
                }
            }
            for (i, present) in seen.iter().enumerate().take(q) {
                if !present {
                    meta.order[used] = i as u8;
                    used += 1;
                }
            }
            maps.push(incoming);
            incoming = std::array::from_fn(|i| incoming[usize::from(meta.order[i])]);
        }
    }
    let mut out = Vec::with_capacity(total);
    let mut counts = [0u32; 256];
    for (i, piece) in pieces.iter_mut().enumerate() {
        let (bytes, hist) = piece.as_mut().unwrap();
        if !state {
            for byte in bytes.iter_mut() {
                *byte = maps[i][usize::from(*byte)];
            }
            for (j, &count) in hist.iter().enumerate().take(q) {
                counts[usize::from(maps[i][j])] += count;
            }
        } else {
            for (a, &v) in counts.iter_mut().zip(hist.iter()) {
                *a += v;
            }
        }
        out.extend_from_slice(bytes);
    }
    Ok((out, counts))
}
fn synthetic(syms: Vec<u16>, q: usize, max_len: usize) -> Symbols {
    Symbols {
        crc: 0,
        orig_ptr: 0,
        seq_to_unseq: std::array::from_fn(|i| ((i * 73 + 11) % 256) as u8),
        syms,
        eob: (q + 1) as u16,
        max_len,
    }
}
fn exact() {
    let k = Kernels::detect();
    let mut comparisons = 0;
    for q in 1usize..=3 {
        for len in 0..=4u32 {
            for number in 0..(q + 2).pow(len) {
                let mut v = number;
                let mut symbols = Vec::new();
                for _ in 0..len {
                    symbols.push((v % (q + 2)) as u16);
                    v /= q + 2;
                }
                for cap in [0, 1, 3, 32] {
                    let b = synthetic(symbols.clone(), q, cap);
                    let expected = control(&b, Kernels::scalar());
                    assert_eq!(control(&b, k), expected);
                    for target in [1, 3] {
                        for state in [false, true] {
                            assert_eq!(
                                candidate(&b, k, target, 1, state),
                                expected,
                                "q={q} symbols={symbols:?} cap={cap}"
                            );
                            comparisons += 1;
                        }
                    }
                }
            }
        }
    }
    let fixtures = [
        (vec![0; 22], 1, 0),
        (
            vec![2, 2]
                .into_iter()
                .chain(vec![0; 22])
                .chain([3])
                .collect(),
            2,
            1,
        ),
        (vec![0, 2, 3], 2, 20),
        (vec![256, 1, 0, 257], 256, 4),
        (vec![0, 0], 2, 0),
    ];
    for (symbols, q, cap) in fixtures {
        let b = synthetic(symbols, q, cap);
        let expected = control(&b, Kernels::scalar());
        assert_eq!(control(&b, k), expected);
        for target in [1, 3, 32] {
            for workers in [1, 4] {
                for state in [false, true] {
                    assert_eq!(candidate(&b, k, target, workers, state), expected);
                    comparisons += 1;
                }
            }
        }
    }
    println!("native_exact_comparisons={comparisons},avx2={}", k.avx2());
}
fn blocks(path: &str) -> Vec<Symbols> {
    let data = std::fs::read(path).unwrap();
    let mut output = Vec::new();
    if path.ends_with(".bin") {
        let mut bit = (0..data.len() as u64 * 8 - 48)
            .find(|&b| {
                let mut r = Bits::at(&data, b);
                (r.bits(24) as u64) << 24 | r.bits(24) as u64 == BLOCK_MAGIC
            })
            .unwrap();
        while output.len() < 16 {
            let mut reader = Bits::at(&data, bit);
            let item = read_item(&mut reader, 9, Vec::new());
            if reader.overran() {
                break;
            }
            bit = reader.bit_pos();
            match item.unwrap() {
                Item::Block(b) => output.push(b),
                Item::End(_) => break,
            }
        }
    } else {
        let mut scanner = Scanner::new(SliceSource(&data));
        while let Event::Block { symbols, .. } = scanner.next(Vec::new()).unwrap() {
            output.push(symbols);
            if output.len() == 16 {
                break;
            }
        }
    }
    output
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--exact") {
        exact();
        return;
    }
    let k = Kernels::detect();
    let bs = blocks(&args[1]);
    let expected: Vec<_> = bs.iter().map(|b| control(b, k).unwrap()).collect();
    for state in [false, true] {
        for target in [4096, 16384] {
            for workers in [1, 4] {
                for (b, want) in bs.iter().zip(&expected) {
                    assert_eq!(&candidate(b, k, target, workers, state).unwrap(), want);
                }
            }
        }
    }
    println!("round,arm,target,workers,blocks,bytes,elapsed_ns");
    let total: usize = expected.iter().map(|x| x.0.len()).sum();
    let mut arms = vec![("control", 0, 1, false), ("block_control", 0, 4, false)];
    for state in [false, true] {
        for target in [4096, 16384] {
            for workers in [1, 4] {
                arms.push((
                    if state { "state" } else { "identity" },
                    target,
                    workers,
                    state,
                ));
            }
        }
    }
    for round in 0..8 {
        let order: Vec<_> = if round % 2 == 0 {
            (0..arms.len()).collect()
        } else {
            (0..arms.len()).rev().collect()
        };
        for a in order {
            let (name, target, workers, state) = arms[a];
            let now = Instant::now();
            if name == "block_control" {
                black_box(parallel(bs.len(), workers, |i| control(&bs[i], k).unwrap()));
            } else {
                for b in &bs {
                    let result = if target == 0 {
                        control(b, k)
                    } else {
                        candidate(b, k, target, workers, state)
                    };
                    black_box(result.unwrap());
                }
            }
            println!(
                "{round},{name},{target},{workers},{},{total},{}",
                bs.len(),
                now.elapsed().as_nanos()
            );
        }
    }
}
