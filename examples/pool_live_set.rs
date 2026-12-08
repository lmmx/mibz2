//! Research probe (pool-worker-live-set, lead 0; research/composition-probes/pool-worker-live-set/):
//! one worker's per-block loop in the pool's order or the stream decoder's, for a cache model.
//! `pool_live_set FILE {pool|stream} BATCH HOLD [WORKERS [BLOCKS]]`: prints one TSV row a block (compressed
//! bits, symbols, rows, decoded bytes), the fold of every delivered byte and the worker's buffers.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let interleaved = match a[2].as_str() {
        "pool" => true,
        "stream" => false,
        m => panic!("mode {m}"),
    };
    let batch: usize = a[3].parse().unwrap();
    let hold: usize = a[4].parse().unwrap();
    let workers: usize = a.get(5).map_or(1, |s| s.parse().unwrap());
    let limit: usize = a.get(6).map_or(usize::MAX, |s| s.parse().unwrap());
    let spans: Vec<(u64, u32)> = mibz2::scan(&data)
        .map(|s| s.unwrap())
        .map(|s| (s.start_bit, s.level))
        .take(limit)
        .collect();
    let (rows, fold, bufs) =
        mibz2::pooled::live_set_probe(&data, &spans, interleaved, batch, hold, workers);
    println!("bits\tsyms\trows\tdecoded");
    for r in &rows {
        println!("{}\t{}\t{}\t{}", r.0, r.1, r.2, r.3);
    }
    eprintln!("blocks {} fold {:016x}", rows.len(), fold);
    for (n, c) in bufs {
        eprintln!("buffer {n} {c}");
    }
}
