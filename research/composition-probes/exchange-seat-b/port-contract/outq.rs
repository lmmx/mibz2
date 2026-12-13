// Exercise the stock 16-bit epoch/chunk reader at a logical-row boundary.
// Build with rustc --edition=2024 -O outq.rs -o /tmp/check-outq.
#![forbid(unsafe_code)]
#[allow(dead_code)]
#[path = "../../../../src/open/outq.rs"]
mod outq;

fn check<const C: usize, const STRIDE: usize>(n: u32, available: usize, buffer: usize) -> usize {
    let mut out = vec![0xA5; available];
    let mut spill = outq::Spill::default();
    let mut expected: [Vec<u32>; 256] = std::array::from_fn(|_| Vec::new());
    let heads = {
        let mut queues = outq::QueuesOf::<C, STRIDE>::new(&mut out, &mut spill, n);
        let mut thin = [0; 256];
        let mut rank = 0;
        let mut run = 0;
        while rank < n {
            let width = (1 + (run * 7) % 16).min(n - rank);
            let symbol = ((run * 11 + run / 257) % 7) as usize;
            queues.push(symbol, rank, width, &thin);
            thin[symbol] += width;
            expected[symbol].extend(rank..rank + width);
            rank += width;
            run += 1;
        }
        assert!(!queues.over());
        queues.heads()
    };
    let mut offers = 0;
    let mut scratch = [0; 257];
    for (symbol, ranks) in expected
        .iter()
        .enumerate()
        .filter(|(_, ranks)| !ranks.is_empty())
    {
        let mut reader = outq::ReaderOf::<C, STRIDE>::new(&out, &spill, &heads, symbol);
        let mut at = 0;
        for span in ranks.chunks(2 * C + 3) {
            // independent band bound; tile can cross chunk/epoch
            for tile in span.chunks(buffer) {
                let dst = &mut scratch[..tile.len()];
                reader.wire(dst, 0);
                for (i, &target) in dst.iter().enumerate() {
                    assert_eq!(target, ranks[at + i]);
                    offers += 1;
                }
                at += tile.len();
            }
        }
    }
    assert_eq!(offers, n as usize);
    offers
}

fn main() {
    let mut cases = 0;
    let mut offers = 0;
    for n in [1, 17, 1009, 65_535, 65_536, 65_537, 200_007] {
        for available in [0, 4096, 2 * n as usize + 16] {
            for size in [1, 4, 8, 13, 32, 257] {
                offers += check::<512, 512>(n, available, size);
                offers += check::<1008, 1024>(n, available, size);
                cases += 2;
            }
        }
    }
    println!("{cases} cases, {offers} logical row offers, all exact");
}
