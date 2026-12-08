//! Generic u32le profile. File discovery, I/O and query generation are untimed.
use permutation_compression::{Family, Map, Validated};
use std::{env, fs, hint::black_box, path::PathBuf, time::Instant};

fn query(map: &Map, schedule: &[usize]) -> u64 {
    schedule
        .iter()
        .enumerate()
        .map(|(i, &x)| map.query(x, i % 2 == 0).unwrap() as u64)
        .sum()
}

fn main() {
    println!("dataset,round,arm,chosen,validate_ns,select_ns,build_ns,query_ns,paid_ns,bytes,scratch_bytes,checksum");
    for arg in env::args_os().skip(1) {
        let path = PathBuf::from(arg);
        let bytes = fs::read(&path).unwrap();
        assert_eq!(bytes.len() % 4, 0);
        let rows: Vec<_> = bytes
            .chunks_exact(4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .collect();
        drop(bytes);
        let mut state = 43201u64;
        let schedule: Vec<_> = (0..8 * rows.len())
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                state as usize % rows.len()
            })
            .collect();
        let dataset = path.file_stem().unwrap().to_str().unwrap();
        let mut inverse = vec![0; rows.len()];
        for (x, &y) in rows.iter().enumerate() {
            inverse[y as usize] = x as u32;
        }
        let expected: u64 = schedule
            .iter()
            .enumerate()
            .map(|(q, &x)| (if q % 2 == 0 { inverse[x] } else { rows[x] }) as u64)
            .sum();
        drop(inverse);
        let arms = [
            Some(Family::Array),
            Some(Family::Packed),
            Some(Family::Blocks),
            None,
        ];
        for round in 0..7 {
            for k in 0..4 {
                let arm = arms[if round % 2 == 0 {
                    (k + round) % 4
                } else {
                    (3 - k + round) % 4
                }];
                let start = Instant::now();
                let input = Validated::new(black_box(&rows)).unwrap();
                let validated = Instant::now();
                let family = arm.unwrap_or_else(|| input.select());
                let selected = Instant::now();
                let map = match input.build(family) {
                    Ok(map) => map,
                    Err(_) if arm.is_none() => input.build(Family::Array).unwrap(),
                    Err(_) => continue,
                };
                let built = Instant::now();
                let checksum = black_box(query(black_box(&map), black_box(&schedule)));
                let end = Instant::now();
                assert_eq!(checksum, expected);
                let name = arm.map_or_else(|| "Adaptive".to_string(), |f| format!("{f:?}"));
                println!(
                    "{dataset},{round},{name},{:?},{},{},{},{},{},{},{},{checksum}",
                    map.family(),
                    (validated - start).as_nanos(),
                    (selected - validated).as_nanos(),
                    (built - selected).as_nanos(),
                    (end - built).as_nanos(),
                    (end - start).as_nanos(),
                    map.persistent_bytes(),
                    input.validation_scratch_bytes()
                );
            }
        }
    }
}
