#![forbid(unsafe_code)]
use std::{fs, time::Instant};

fn stat() -> [u64; 4] {
    let data = fs::read_to_string("/proc/self/stat").unwrap();
    let values: Vec<_> = data
        .rsplit_once(')')
        .unwrap()
        .1
        .split_whitespace()
        .collect();
    [7, 9, 11, 12].map(|i| values[i].parse().unwrap())
}

fn sum(data: &[u8]) -> u64 {
    let mut words = data.chunks_exact(8);
    let mut x = 0_u64;
    for w in &mut words {
        x = x.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &b in words.remainder() {
        x = x.wrapping_add(u64::from(b));
    }
    x
}

fn main() {
    #[cfg(legacy)]
    mibz2::probe_cfg::set_mode(mibz2::probe_cfg::parse_arm("u3_full"));
    let args: Vec<_> = std::env::args().collect();
    let threads = args[1].parse().unwrap();
    if args[2] == "cases" {
        let packed = fs::read(&args[3]).unwrap();
        let mut data = &packed[..];
        while !data.is_empty() {
            let len = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
            match mibz2::decode_parallel(&data[4..4 + len], threads) {
                Ok(bytes) => {
                    use std::io::Write;
                    std::io::stdout()
                        .write_all(&(bytes.len() as u64).to_le_bytes())
                        .unwrap();
                    std::io::stdout().write_all(&bytes).unwrap();
                }
                Err(err) => {
                    use std::io::Write;
                    let msg = format!("{err:?}");
                    std::io::stdout()
                        .write_all(&(!(msg.len() as u64)).to_le_bytes())
                        .unwrap();
                    std::io::stdout().write_all(msg.as_bytes()).unwrap();
                }
            }
            data = &data[4 + len..];
        }
        return;
    }

    let data = fs::read(&args[2]).unwrap();
    let before = stat();
    let start = Instant::now();
    let out = mibz2::decode_parallel(&data, threads).unwrap();
    let api = start.elapsed().as_nanos();
    let after = stat();
    let folded = sum(&out);
    let wall = start.elapsed().as_nanos();
    if let Some(raw) = args.get(3) {
        let want = fs::read(raw).unwrap();
        assert!(!want.is_empty() && out.len() % want.len() == 0);
        for chunk in out.chunks(want.len()) {
            assert!(chunk == want, "full output mismatch");
        }
    }
    let fields = (0..4)
        .map(|i| (after[i] - before[i]).to_string())
        .collect::<Vec<_>>();
    println!(
        "{} {} {} {} {}",
        out.len(),
        folded,
        api,
        wall,
        fields.join(" ")
    );
}
