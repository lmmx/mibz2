//! Temporary integration test built against the pinned decoder and common block writer.
#![forbid(unsafe_code)]
mod common;
use common::{craft, oracle, Spec};
use mibz2::{pooled::par_fused::decode_into_with_kernels, Kernels, OBSERVED};
use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering::Relaxed;

fn run(data: &[u8], threads: usize, k: Kernels) -> (u32, String, Vec<u8>) {
    let mut delivery = Vec::new();
    OBSERVED.store(0, Relaxed);
    let result =
        decode_into_with_kernels(data, threads, k, |bytes| delivery.extend_from_slice(bytes))
            .map(|stats| (stats.blocks_delivered, stats.fallback));
    let mask = OBSERVED.swap(0, Relaxed);
    let fallback = mask & 128 != 0;
    let line = format!("{} {fallback} {result:?}\n", delivery.len());
    (mask, line, delivery)
}

fn check(path: &Path, data: &[u8]) {
    fs::write(path.with_extension("bz2"), data).unwrap();
    let reference = oracle(data);
    let serial = mibz2::decode(data);
    assert_eq!(reference.is_ok(), serial.is_ok(), "validity {path:?}");
    if let Ok(bytes) = reference {
        assert!(
            bytes == serial.as_ref().unwrap().as_slice(),
            "bytes {path:?}"
        );
    }
    for threads in [1, 4, 10] {
        let (mask, line, bytes) = run(data, threads, Kernels::detect());
        let (other, scalar, plain) = run(data, threads, Kernels::scalar());
        assert_eq!(line, scalar, "scalar parity {path:?}");
        assert!(bytes == plain, "scalar delivery {path:?}");
        assert_eq!(line.contains(" Ok("), serial.is_ok(), "status {path:?}");
        if let Ok(want) = &serial {
            assert!(bytes == *want, "delivery {path:?}");
        }
        let stem = path.with_extension(format!("{threads}"));
        fs::write(stem, format!("{mask} {other} {line}")).unwrap();
        fs::write(path.with_extension(format!("{threads}.raw")), bytes).unwrap();
    }
}

fn exercise(path: &Path, name: &str, last: Vec<u8>, p: usize) {
    let spec = Spec::of(last, p as u32);
    let encoded = craft(9, &[spec], None);
    check(&path.join(name), &encoded);
}

#[test]
fn exercise_wire_formats() {
    let root = std::path::PathBuf::from(std::env::var("CASES").unwrap());
    let prefix = common::compress(b"already delivered before the next stream", 1);
    for n in [4095, 4096, 4099, 8191, 65534, 65535, 65536, 65539] {
        for (width, top) in [(2, 1), (4, 128), (6, 3), (64, 7), (127, 2)] {
            let l: Vec<_> = (0..n)
                .map(|i| if (i / width) % 2 == 0 { 0 } else { top })
                .collect();
            exercise(&root, &format!("stripes-{n}-{width}"), l.clone(), 0);
            exercise(&root, &format!("shifted-{n}-{width}"), l, n / 3);
        }
        exercise(&root, &format!("constant-{n}"), vec![255; n], n - 1);
        for side in [0, n - 1] {
            let mut l = vec![1; n];
            l[side] = if side == 0 { 2 } else { 0 };
            exercise(&root, &format!("step-{n}-{side}"), l, n / 3);
        }
    }
    for n in [4096, 4099, 65534, 65536] {
        for width in [3, 127, 8192] {
            let l: Vec<_> = (0..n).map(|i| 255 - ((i / width) % 2) as u8).collect();
            for (name, p, wrong_crc) in [
                ("crc", n - 1, true),
                ("pointer", n, false),
                ("end", 0, false),
            ] {
                let mut spec = Spec::of(l.clone(), p as u32);
                if wrong_crc {
                    spec.crc = Some(0xdead_beef);
                }
                let stream = craft(9, &[spec], None);
                let mut concatenated = prefix.clone();
                concatenated.extend_from_slice(&stream);
                check(
                    &root.join(format!("prefix-{name}-{n}-{width}")),
                    &concatenated,
                );
            }
        }
    }
    let mut rng = common::Rng(3853);
    for nr in [3, 17, 64, 65, 100] {
        for j in 0..5 {
            let mut last = vec![];
            for i in 0..nr {
                let width = if nr == 3 { 2048 } else { 180 } + rng.below(832) as usize;
                last.resize(last.len() + width, (i % 13) as u8);
            }
            let p = rng.below(last.len() as u64) as usize;
            exercise(&root, &format!("irregular-{nr}-{j}"), last, p);
        }
    }
    let seq: Vec<_> = (0..65539)
        .map(|i| if (i / 2) % 2 == 0 { 0 } else { 1 })
        .collect();
    let mut valid = Vec::new();
    let mut bad = Vec::new();
    for k in 0..12 {
        valid.push(Spec::of(vec![k; 4096], 0));
        bad.push(Spec::of(vec![k; 4096], 0));
    }
    valid.push(Spec::of(vec![0; 900000], 0));
    bad.push(Spec::of(seq, 0));
    check(&root.join("whole-long"), &craft(9, &valid, None));
    check(&root.join("whole-unfinished"), &craft(9, &bad, None));
    check(
        &root.join("whole-stream-crc"),
        &craft(9, &valid, Some(0xdead_beef)),
    );
}
