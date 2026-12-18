#![forbid(unsafe_code)]
use mibz2::{decode_parallel, parallel, BzReader};
use std::{
    env,
    hint::black_box,
    io::{BufRead, Write},
    sync::Arc,
    time::Instant,
};

fn fold(mut v: u64, s: &[u8]) -> u64 {
    let mut chunks = black_box(s).chunks_exact(8);
    for word in &mut chunks {
        v = v.wrapping_add(u64::from_le_bytes(word.try_into().unwrap()));
    }
    for &b in chunks.remainder() {
        v = v.wrapping_add(u64::from(b));
    }
    black_box(v)
}

fn api(data: &[u8], route: &str) -> Result<Vec<u8>, mibz2::Error> {
    match route {
        "local" => decode_parallel(data, 4),
        "native" => decode_parallel(data, 10),
        "direct" => parallel::with_machine(parallel::Machine::service_target(), || {
            decode_parallel(data, 10)
        }),
        "seq" => mibz2::decode(data),
        _ => panic!("unknown route"),
    }
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let route = args[1].as_str();
    if route == "cases" {
        // Length-prefixed input mutation set, outside the benchmark.
        let data = std::fs::read(&args[2]).unwrap();
        let mut bytes = data.as_slice();
        while !bytes.is_empty() {
            let n = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
            let source = &bytes[4..4 + n];
            bytes = &bytes[4 + n..];
            for r in ["seq", "local", "direct"] {
                match api(source, r) {
                    Ok(out) => {
                        let hash = out.iter().fold(0xcbf2_9ce4_8422_2325u64, |v, &b| {
                            (v ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
                        });
                        println!("{r} {} {hash:016x}", out.len());
                    }
                    Err(e) => println!("{r} {e:?}"),
                }
            }
            let data: Arc<[u8]> = Arc::from(source);
            let mut reader = BzReader::parallel_in_memory_as(data, 3, Some(2));
            let mut n = 0;
            let mut sum = 0;
            loop {
                match reader.fill_buf() {
                    Ok(s) if !s.is_empty() => {
                        let l = s.len();
                        n += l;
                        sum = fold(sum, s);
                        reader.consume(l);
                    }
                    Ok(_) => {
                        println!("pool {n} {sum}");
                        break;
                    }
                    Err(e) => {
                        println!("pool {n} {sum} {e:?}");
                        break;
                    }
                }
            }
        }
        return;
    }
    let data: Arc<[u8]> = Arc::from(std::fs::read(&args[2]).unwrap());
    let dump = args.get(3).is_some_and(|s| s == "dump");
    if route == "pool" {
        let start = Instant::now();
        let mut reader = BzReader::parallel_in_memory_as(data, 3, Some(2));
        let (mut n, mut sum) = (0usize, 0);
        let mut stdout = std::io::stdout().lock();
        loop {
            let buf = reader.fill_buf().unwrap();
            if buf.is_empty() {
                break;
            }
            if dump {
                stdout.write_all(buf).unwrap();
            }
            let len = buf.len();
            sum = fold(sum, buf);
            n += len;
            reader.consume(len);
        }
        let ns = start.elapsed().as_nanos();
        if !dump {
            println!("{ns} {ns} {n} {sum}");
        }
        return;
    }
    let start = Instant::now();
    let out = api(&data, route).unwrap();
    let ns = start.elapsed().as_nanos();
    let sum = fold(0, &out);
    let full = start.elapsed().as_nanos();
    if dump {
        std::io::stdout().lock().write_all(&out).unwrap();
    } else {
        println!("{ns} {full} {} {sum}", out.len());
    }
}
