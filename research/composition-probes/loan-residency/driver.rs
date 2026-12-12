// Compiled with the pinned ordered-loan driver in target/. No clock comparisons.
fn supplies(data: &[u8], reference: &[u8], census: bool) -> Vec<Item> {
    let mut items = Vec::new();
    let mut ends = Vec::new();
    let mut consumed = 0;
    let mut combined = 0u32;
    let mut sum = 0;
    let count = std::cell::Cell::new(0);
    let k = Kernels::detect();
    if census {
        println!("block\tencoded\tout\tsymbols\tpool\ttouched\tops\tstops\tpeak");
    }
    lap::scan(
        data,
        |b| {
            let l = lap::Lap::new(b);
            let mut t = Tape::from(&l, 2, b.crc);
            let c = Cursor::attach(&mut t, &Cursor::classify(&l.bytes));
            let mut raw = Vec::new();
            c.direct(&t, &mut raw);
            assert_eq!(mibz2::crc::crc32(&raw, k), b.crc);
            assert_eq!(raw, reference[consumed..consumed + raw.len()]);
            sum = fold(sum, &raw);
            consumed += raw.len();
            if census {
                let mut used = vec![0u8; t.pool.len()];
                let mut growth = 0isize;
                let mut peak = t.n + 32;
                for &op in &t.ops {
                    let pos = (op >> 6) as usize;
                    used[pos..pos + 32].fill(1);
                }
                for &(_, pos) in &c.stops {
                    used[pos as usize] = 1;
                    growth += isize::from(t.pool[pos as usize]) - 1;
                    peak = peak.max(t.n.checked_add_signed(growth).unwrap() + 32);
                }
                assert_eq!(t.n.checked_add_signed(growth).unwrap(), raw.len());
                let touches: usize = used.iter().map(|&v| usize::from(v)).sum();
                println!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    items.len(),
                    t.n,
                    raw.len(),
                    b.syms.len(),
                    t.pool.len(),
                    touches,
                    t.ops.len(),
                    c.stops.len(),
                    peak
                );
            }
            items.push(Item { t, c });
            count.set(items.len());
        },
        |crc| ends.push((count.get(), crc)),
    );
    for (n, crc) in ends {
        items[n - 1].t.end = Some(crc);
    }
    for e in &items {
        combined = combined.rotate_left(1) ^ e.t.crc;
        if let Some(crc) = e.t.end {
            assert_eq!(crc, combined);
            combined = 0;
        }
    }
    assert!(items.last().unwrap().t.end.is_some());
    assert_eq!(items.len(), 431);
    assert_eq!(consumed, 209700196);
    assert_eq!(sum.wrapping_mul(4), 2207528678264994632);
    assert_eq!(std::mem::size_of::<Item>(), 96);
    items
}

// This is a correctness replay only. Both cut controls use the same checks.
#[derive(Default)]
struct Returns {
    count: std::sync::Mutex<usize>,
    notify: std::sync::Condvar,
}
impl Returns {
    fn before(&self, ordinal: usize, flag: u8) {
        let need = ordinal - usize::from(flag == b'1');
        let n = self.count.lock().unwrap();
        drop(self.notify.wait_while(n, |num| *num < need).unwrap());
    }
    fn returned(&self) {
        *self.count.lock().unwrap() += 1;
        self.notify.notify_one();
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let reference = std::fs::read(&args[2]).unwrap();
    let mut items = supplies(&data, &reference, args.len() == 3);
    if args.len() == 3 {
        return;
    }
    for _ in 0..3 {
        items.extend_from_within(..431);
    }
    // Replay the complete loan protocol with the proposed group ends.
    for line in std::fs::read_to_string(&args[3]).unwrap().lines() {
        let mut fields = line.split_whitespace().peekable();
        let name = fields.next().unwrap();
        let workers: usize = fields.next().unwrap().parse().unwrap();
        let flags = if fields.peek().unwrap().starts_with('@') {
            fields.next().unwrap()[1..].as_bytes()
        } else {
            &[]
        };
        let cuts: Vec<usize> = fields.map(|s| s.parse().unwrap()).collect();
        if !flags.is_empty() {
            assert_eq!(flags.len() + workers, cuts.len());
            assert!(flags.iter().all(|&x| x == b'0' || x == b'1'));
        }
        let mut arena = Arena::new(workers);
        let (n, checksum, _, groups) =
            arena.run(&items, true, &cuts, flags, workers, Some(&reference));
        assert_eq!(
            (n, checksum, groups),
            (838800784, 2207528678264994632, cuts.len())
        );
        println!("{name} workers={workers} groups={groups} bytes={n} fold={checksum}");
    }
}
