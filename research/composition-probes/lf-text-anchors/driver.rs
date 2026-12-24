#![forbid(unsafe_code)]
use mibz2::jump;
use std::time::Instant;

fn check_bytes(actual: &[u8], one: &[u8], scale: usize) {
    assert_eq!(actual.len(), one.len() * scale);
    for part in actual.chunks(one.len()) {
        assert!(part == one);
    }
}
fn damaged(data: &[u8], mode: usize) {
    for i in 0..14 {
        let mut v = data.to_vec();
        if i < 3 {
            v.truncate([4, v.len() / 2, v.len() - 5][i]);
        } else {
            let j = if i < 6 {
                [10, 14, 15][i - 3]
            } else {
                v.len() * (i - 5) / 9
            };
            v[j] ^= 1 << (i % 8);
        }
        let run = |m| {
            jump::select(m, v.len());
            let (res, _) = jump::run(&v, 4);
            res.map_err(|e| format!("{e:?}"))
        };
        let x = run(0);
        let y = run(mode);
        assert!(x == y, "mismatch on damage {i}");
        eprintln!("damaged {i} error={} hits={}", x.is_err(), jump::hits());
    }
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let raw = std::fs::read(&a[1]).unwrap();
    let expected = std::fs::read(&a[2]).unwrap();
    let mode: usize = a[3].parse().unwrap();
    if a[4] == "damage" {
        assert!(matches!(mode, 1 | 2));
        damaged(&raw, mode);
        return;
    }
    let scale: usize = a[4].parse().unwrap();
    let reps: usize = a[5].parse().unwrap();
    let workers: usize = a[6].parse().unwrap();
    if matches!(mode, 3 | 4 | 5) {
        jump::select(if mode == 5 { 7 } else { 8 }, raw.len());
        let (res, ok) = jump::run(&raw, workers);
        assert!(ok);
        check_bytes(&res.unwrap(), &expected, 1);
        eprintln!("supplied {}", jump::hits());
    }
    let data = raw.repeat(scale);
    println!("round\torder\tmode\twall_ns\tdirect\thits\tbytes");
    for r in 0..=reps {
        let order = if r % 2 == 1 { [0, mode] } else { [mode, 0] };
        for (i, m) in order.into_iter().enumerate() {
            jump::select(m, raw.len());
            let start = Instant::now();
            let (res, direct) = jump::run(&data, workers);
            let elapsed = start.elapsed().as_nanos();
            let out = res.unwrap();
            check_bytes(&out, &expected, scale);
            println!(
                "{r}\t{i}\t{m}\t{elapsed}\t{direct}\t{}\t{}",
                jump::hits(),
                out.len()
            );
            assert!(direct);
            if m != 0 {
                assert!(jump::hits() > 0);
            }
        }
    }
    for line in std::fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
    {
        if line.starts_with("VmHWM:") {
            eprintln!("{line}");
        }
    }
}
