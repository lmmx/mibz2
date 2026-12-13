// Observation only. One Scanner thread writes the whole stream in block order.
#![forbid(unsafe_code)]
use std::{
    cell::Cell,
    fs::OpenOptions,
    io::{BufWriter, Write},
};
thread_local! {
    static BASE: Cell<u64> = const { Cell::new(0) };
    static COUNTS: Cell<[u32; 4]> = const { Cell::new([0; 4]) };
    static RETRY: Cell<u32> = const { Cell::new(0) };
}

pub fn begin(base_bytes: u64) {
    BASE.set(8 * base_bytes);
    let old = COUNTS.replace([0; 4]);
    RETRY.set(RETRY.get() + old.into_iter().sum::<u32>());
}

#[inline(always)]
pub fn root(count: u32) {
    let mut counts = COUNTS.get();
    counts[count as usize] += 1;
    COUNTS.set(counts);
}

pub fn emit<const N: usize>(
    start: u64,
    end: u64,
    alpha: usize,
    lengths: &[[u8; N]],
    runs: &[(u8, u16)],
    syms: &[u16],
) {
    let path = std::env::var_os("METER_FILE").unwrap();
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    let mut f = BufWriter::new(file);
    let counts = COUNTS.replace([0; 4]);
    assert_eq!(
        counts[0] + counts[1] + 2 * counts[2] + 3 * counts[3],
        syms.len() as u32
    );
    for x in [
        (BASE.get() + start).try_into().unwrap(),
        (BASE.get() + end).try_into().unwrap(),
        alpha as u32,
        lengths.len() as u32,
        runs.len() as u32,
        syms.len() as u32,
        RETRY.replace(0),
        counts[0],
        counts[1],
        counts[2],
        counts[3],
    ] {
        f.write_all(&x.to_le_bytes()).unwrap();
    }
    for lens in lengths {
        f.write_all(&lens[..alpha]).unwrap();
    }
    for &(g, n) in runs {
        f.write_all(&[g]).unwrap();
        f.write_all(&n.to_le_bytes()).unwrap();
    }
    for s in syms {
        f.write_all(&s.to_le_bytes()).unwrap();
    }
    f.flush().unwrap();
}
