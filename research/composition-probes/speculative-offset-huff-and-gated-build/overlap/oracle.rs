// Appended to block.rs only for the census. The steps consult ground
// truth from the stock one-symbol decoder. No successor index exists.
#[derive(Clone, Copy)]
struct Event {
    symbol: u16,
    len: u32,
    count: usize,
    advance: u32,
}

#[derive(Default)]
struct Steps {
    lookups: usize,
    probes: usize,
    extended: usize,
    extra: usize,
    depths: [usize; 11],
}

#[derive(Clone, Copy, PartialEq)]
enum Policy {
    Stock,
    Narrow,
    All,
}

impl Steps {
    fn add(&mut self, trace: &[Event], target: usize, eob: u16, eligible: bool, policy: Policy) {
        let mut at = 0;
        let mut left = 0;
        while at < trace.len() {
            let rem = target - at;
            if left == 0 && eligible && policy != Policy::Stock && rem >= 12 {
                left = 3;
            }
            let e = trace[at];
            let n = if rem >= 3 { e.count.max(1) } else { 1 };
            assert!(n <= rem && n <= trace.len() - at);
            at += n;
            self.lookups += 1;
            if left == 0 {
                continue;
            }
            left -= 1;
            self.probes += 1;
            if e.count == 0 {
                continue;
            }
            self.depths[e.advance as usize] += 1;
            if e.advance < 7 {
                continue;
            }
            let mut end = e.advance;
            let before = at;
            // For the upper limit assume unlimited delivery, but leave
            // room in the run for the remaining three-symbol roots.
            while at < trace.len() && at + 3 * left < target {
                let q = trace[at];
                if q.symbol == eob || q.symbol > 255 || end + q.len > 15 {
                    break;
                }
                if policy == Policy::Narrow && q.symbol >= 16 {
                    break;
                }
                end += q.len;
                at += 1;
                if policy == Policy::Narrow {
                    break;
                }
            }
            self.extended += usize::from(at > before);
            self.extra += at - before;
        }
    }
}

pub(crate) fn census() {
    let mut args = std::env::args().skip(1);
    let data = std::fs::read(args.next().unwrap()).unwrap();
    let start: usize = args.next().unwrap().parse().unwrap();
    let end: usize = args.next().unwrap().parse().unwrap();
    let mut scratch = ScanScratch::default();
    let mut by_one = ScanScratch::default();
    let mut offset = 0;
    let mut ordinal = 0;
    let mut trace = Vec::new();
    let mut steps = [Steps::default(), Steps::default(), Steps::default()];
    let mut eligible_tables = 0;
    let mut symbols = 0;
    let mut buf = SymBuf::default();
    'streams: while offset < data.len() {
        assert_eq!(&data[offset..offset + 3], b"BZh");
        let level = (data[offset + 3] - b'0') as u32;
        let mut br = Bits::at(&data, 8 * (offset + 4) as u64);
        loop {
            if ordinal == end {
                break 'streams;
            }
            let mut reader = Bits::at(&data, br.bit_pos());
            let pair = read_item_compact_with_scratch(&mut br, level, buf, &mut scratch).unwrap();
            let block = match pair {
                (CompactItem::End(_), Some(reuse)) => {
                    offset = br.bit_pos().div_ceil(8) as usize;
                    buf = reuse;
                    break;
                }
                (CompactItem::Block(b), None) => b,
                _ => unreachable!(),
            };
            buf = block.syms;
            ordinal += 1;
            if ordinal <= start {
                continue;
            }
            let ParsedHeader::Block {
                n_runs, mut r, eob, ..
            } = read_block_header(&mut reader, level, &mut by_one).unwrap()
            else {
                unreachable!()
            };
            let runs = &by_one.runs[..n_runs];
            let triples = runs.iter().map(|x| x.1 as usize).sum::<usize>() >= TRIPLE_GATE_SEL;
            let mut used = [false; MAX_GROUPS];
            let mut i = 0;
            let mut patches = 0;
            let mut seen_end = false;
            for &(g, m) in runs {
                let t = &by_one.tables[g as usize];
                let eligible = t.multi && triples;
                used[g as usize] |= eligible;
                trace.clear();
                let target = GROUP * m as usize;
                for _ in 0..target {
                    let begin = r.bit_pos();
                    let root = t.lut[r.peek(&data, 10) as usize];
                    let symbol = t.decode(&mut r, &data).unwrap();
                    trace.push(Event {
                        symbol,
                        len: (r.bit_pos() - begin) as u32,
                        count: (root >> 30) as usize,
                        advance: root & 15,
                    });
                    if symbol == eob {
                        seen_end = true;
                        break;
                    }
                    if symbol == 256 {
                        assert_eq!(buf.pos256[patches], i as u32);
                        patches += 1;
                    }
                    assert_eq!(symbol.min(255) as u8, buf.bytes[i]);
                    i += 1;
                }
                for (s, p) in steps
                    .iter_mut()
                    .zip([Policy::Stock, Policy::Narrow, Policy::All])
                {
                    s.add(&trace, target, eob, eligible, p);
                }
                if seen_end {
                    break;
                }
            }
            assert!(seen_end);
            assert_eq!(i, buf.bytes.len());
            assert_eq!(patches, buf.pos256.len());
            assert_eq!(r.bit_pos(), br.bit_pos());
            eligible_tables += used.iter().filter(|&&x| x).count();
            symbols += i + 1;
        }
    }
    assert_eq!(ordinal, end);
    println!("begin,end,policy,symbols_with_eob,eligible_tables,lookups,probes,extensions,extra,d1,d2,d3,d4,d5,d6,d7,d8,d9,d10");
    for (s, name) in steps.iter().zip(["stock", "narrow", "all"]) {
        print!(
            "{start},{end},{name},{symbols},{eligible_tables},{},{},{},{}",
            s.lookups, s.probes, s.extended, s.extra
        );
        for n in &s.depths[1..] {
            print!(",{n}");
        }
        println!();
    }
}
