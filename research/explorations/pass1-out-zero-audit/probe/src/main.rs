use std::hint::black_box;
use std::sync::Arc;

use mibz2::parallel::StreamDecoder;
use mibz2::{BzReader, Kernels};

fn run_stream(data: &[u8], threads: usize) -> usize {
    let dec = StreamDecoder::new(threads, 4 * threads.max(1), Kernels::detect());
    let mut total = 0usize;
    std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
            }
            dec.close();
        });
        let mut spent = Vec::new();
        while let Some(block) = dec.read_block(spent).expect("stream decode failed") {
            total += block.len();
            if !block.is_empty() {
                black_box(block[0]);
            }
            spent = block;
        }
    });
    total
}

fn run_inmem(data: &[u8], threads: usize) -> usize {
    use std::io::BufRead;
    let mut reader = BzReader::parallel_in_memory(Arc::<[u8]>::from(data), threads);
    let mut total = 0usize;
    loop {
        let buf = reader.fill_buf().expect("parallel_in_memory failed");
        if buf.is_empty() {
            break;
        }
        total += buf.len();
        black_box(buf[0]);
        let n = buf.len();
        reader.consume(n);
    }
    total
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).expect("usage: probe MODE FILE [THREADS]");
    let file = args.get(2).map(String::as_str).expect("missing FILE");
    let threads: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(4);
    let data = std::fs::read(file).expect("read failed");
    let out_bytes = match mode {
        "decode-1t" => {
            let out = mibz2::decode(&data).expect("decode failed");
            if !out.is_empty() {
                black_box(out[0]);
            }
            out.len()
        }
        "decode-parallel" => {
            let out = mibz2::decode_parallel(&data, threads).expect("decode_parallel failed");
            if !out.is_empty() {
                black_box(out[0]);
            }
            out.len()
        }
        "stream" => run_stream(&data, threads),
        "reader-1t" => run_stream(&data, 1),
        "inmem" => run_inmem(&data, threads),
        #[cfg(feature = "retained-stack")]
        "par-fused" => {
            let mut total = 0usize;
            mibz2::pooled::par_fused::decode_into(&data, threads, |blk| {
                total += blk.len();
                if !blk.is_empty() {
                    black_box(blk[0]);
                }
            })
            .expect("par_fused::decode_into failed");
            total
        }
        other => panic!("unknown or disabled mode: {other}"),
    };
    println!("{{\"mode\":\"{mode}\",\"threads\":{threads},\"out_bytes\":{out_bytes}}}");
}
