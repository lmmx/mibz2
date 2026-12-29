//! Research (decoder-composition--program-retained-ranks): one line for each damaged copy of
//! FILE decoded through the direct cell, its error or its output's length and hash, so that two
//! builds can be compared with `cmp`. `fresh_mutants FILE COUNT SEED`
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let mut seed: u64 = a[3].parse::<u64>().unwrap() * 2 + 1;
    let mut next = |k: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as usize % k
    };
    let cell = mibz2::parallel::Machine::of(4, 2, 20 << 20);
    for _ in 0..a[2].parse().unwrap() {
        let mut d = data.clone();
        match next(5) {
            0 => d.truncate(next(data.len())),
            1 => {
                let (at, len) = (next(d.len()), 1 + next(64));
                let end = (at + len).min(d.len());
                d[at..end].fill(next(256) as u8);
            }
            2 => {
                let at = next(d.len());
                d.remove(at);
            }
            // a block's header: its CRC, primary row, byte map and tables
            3 => {
                let at = 4 + next(300.min(d.len() - 4));
                d[at] ^= 1 << next(8);
            }
            _ => {
                let at = next(d.len());
                d[at] ^= 1 << next(8);
            }
        }
        let r = mibz2::parallel::with_machine(cell.clone(), || {
            mibz2::parallel::with_general_from(2, || mibz2::decode_parallel(&d, 4))
        });
        match r {
            Ok(v) => {
                let h = v.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
                    (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
                });
                println!("{} {h:016x}", v.len());
            }
            Err(e) => println!("{e:?}"),
        }
    }
}
