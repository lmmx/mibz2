// P26. A cold two-stream census of the recorded physical address ranges.
// Run externally on positions.bin. Only traces, no decoder or host timers.
#![forbid(unsafe_code)]

const WAYS: usize = 8;
type Row = [u32; 5];

struct Level {
    lines: Vec<[u32; WAYS]>,
    misses: [usize; 3],
}
impl Level {
    fn new(kib: usize) -> Self {
        Self {
            lines: vec![[u32::MAX; WAYS]; kib * 1024 / (64 * WAYS)],
            misses: [0; 3],
        }
    }
    fn miss(&mut self, line: u32, col: usize) -> bool {
        let set = line as usize % self.lines.len();
        let tags = &mut self.lines[set];
        let mut insert = line;
        // Move to the MRU head. Drop the last tag on a miss.
        for tag in tags {
            let old = std::mem::replace(tag, insert);
            if old == line {
                return false;
            }
            insert = old;
        }
        self.misses[col] += 1;
        true
    }
}
struct Cache(Level, Level);
impl Cache {
    fn access(&mut self, start: u32, len: u32, col: usize) {
        for line in start / 64..=(start + len - 1) / 64 {
            if self.0.miss(line, col) {
                self.1.miss(line, col);
            }
        }
    }
}

fn model(blocks: &[Vec<Row>], align: [u32; 3], mode: &str, pad: u32) -> [usize; 6] {
    let [q, d, record] = align;
    let d = d + (1 << 22);
    let record = record + (2 << 22);
    let mut totals = [0; 6];
    for block in blocks {
        let mut before = u32::MAX;
        let mut mem = Cache(Level::new(32), Level::new(256));
        for (i, &[id, p, n, dst, band]) in block.iter().enumerate() {
            match mode {
                "bare" => (),
                "band" if before == band => (),
                "band" => mem.access(record + 8 * band, 8, 2),
                "dense" => mem.access(record + 8 * i as u32, 8, 2),
                "sparse" => mem.access(record + 8 * id, 8, 2),
                _ => unreachable!(),
            }
            before = band;
            let w = n.div_ceil(pad) * pad;
            assert!(p % 1024 + w <= 1024 && p + w < (1 << 20) && dst + w < (1 << 20));
            for k in (0..w).step_by(8) {
                let chunk = (w - k).min(8);
                mem.access(q + 2 * (p + k), 2 * chunk, 0);
                mem.access(d + 4 * (dst + k), 4 * chunk, 1);
            }
        }
        for c in 0..3 {
            totals[c] += mem.0.misses[c];
            totals[c + 3] += mem.1.misses[c];
        }
    }
    totals
}

fn main() {
    let file = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let (v, suffix) = file.as_chunks::<4>();
    assert!(suffix.is_empty());
    let mut input = v.iter().copied().map(u32::from_le_bytes);
    let mut blocks = Vec::new();
    while let Some(count) = input.next() {
        let mut block = Vec::new();
        for _ in 0..count {
            block.push(std::array::from_fn(|_| input.next().unwrap()));
        }
        blocks.push(block);
    }
    assert_eq!(blocks.len(), 117);
    assert_eq!(blocks.iter().map(Vec::len).sum::<usize>(), 415473);
    println!("order\talign\tindex\tpad\tD1q\tD1d\tD1r\tDLq\tDLd\tDLr");
    for order in ["top", "bottom"] {
        if order == "bottom" {
            for b in &mut blocks {
                b.sort_unstable_by_key(|x| x[3]);
            }
        }
        for a in [
            [0, 0, 0],
            [2, 16, 32],
            [64 * 7 + 8, 64 * 23 + 32, 64 * 51 + 56],
        ] {
            for kind in ["bare", "band", "dense", "sparse"] {
                if order == "bottom" && kind == "band" {
                    continue;
                }
                for width in [1, 4, 8, 16] {
                    if width != 1 && !(kind == "sparse" && order == "bottom") {
                        continue;
                    }
                    let [q, d, r, lq, ld, lr] = model(&blocks, a, kind, width);
                    let [i, j, k] = a;
                    println!(
                        "{order}\t{i}-{j}-{k}\t{kind}\t{width}\t{q}\t{d}\t{r}\t{lq}\t{ld}\t{lr}"
                    );
                }
            }
        }
    }
}
