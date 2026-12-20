//! Observations at the stage boundaries of a fresh export of the split worker.
//! The reference bytes come from Python's bz2 module. Never time this build.
use super::*;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::Write;

mod count;
use count::{counts, SCHEMA};

#[derive(Default)]
struct Trace {
    values: Vec<Vec<usize>>,
    signatures: [Vec<usize>; 6],
    transitions: Vec<(u8, u16)>,
    fast: Vec<usize>,
    elimination: Vec<usize>,
    codes: VecDeque<usize>,
    prev_clean: bool,
    sizes: Vec<usize>,
    pb6: Vec<usize>,
    price: Vec<u32>,
    train: bool,
    inserted: bool,
    cases: Option<std::io::BufWriter<std::fs::File>>,
}
thread_local! {static STATE: RefCell<Trace> = RefCell::new(Trace::default());}

fn record(t: &mut Trace, tag: usize, v: &[usize]) {
    if let Some(ref mut f) = t.cases {
        write!(f, "{tag}").unwrap();
        for &x in v {
            write!(f, " {x}").unwrap();
        }
        writeln!(f).unwrap();
    }
    if t.train && matches!(tag, 3 | 4 | 7 | 9 | 11 | 12) {
        t.price.extend([tag as u32, v.len() as u32]);
        t.price.extend(v.iter().map(|&x| u32::try_from(x).unwrap()));
    }
    let costs = counts(tag, v);
    for (x, y) in t.values[tag].iter_mut().zip(&costs) {
        *x += y;
    }
    if tag == 11 {
        t.prev_clean = costs[3] != 0;
    }
}

pub(crate) fn table(g: usize, lens: &[u8], pairs: bool, triples: bool) {
    STATE.with_borrow_mut(|t| {
        let v = &mut t.signatures[g];
        v.clear();
        v.extend([lens.len(), usize::from(pairs), usize::from(triples)]);
        v.extend(lens.iter().map(|&x| x as usize));
    });
}
pub(crate) fn selectors(runs: &[(u8, u16)]) {
    STATE.with_borrow_mut(|t| t.transitions.extend_from_slice(runs));
}
pub(crate) fn entry(k: u32, x: u8, y: u8) {
    STATE.with_borrow_mut(|t| {
        t.fast
            .push((k as usize) << 16 | (x as usize) << 8 | y as usize)
    });
}

fn front(b: &block::CompactSymbols, history: &mut VecDeque<Vec<usize>>) {
    STATE.with_borrow_mut(|t| {
        let mut left = b.syms.bytes.len() + 1;
        let mut ids = vec![];
        for &(g, len) in &t.transitions {
            if left == 0 {
                break;
            }
            ids.push(g as usize);
            left = left.saturating_sub(len as usize * 50);
        }
        assert_eq!(left, 0);
        record(t, 0, &ids);
        let first = &t.signatures[ids[0]];
        let prev = history.back().map_or(&[][..], Vec::as_slice);
        let mut pair = vec![first.len()];
        pair.extend_from_slice(first);
        pair.push(prev.len());
        pair.extend_from_slice(prev);
        if history.len() == 10 {
            pair.extend(history.pop_front().unwrap());
        }
        history.push_back(t.signatures[*ids.last().unwrap()].clone());
        record(t, 1, &pair);
        let mut entries = std::mem::take(&mut t.fast);
        entries.insert(0, b.eob as usize);
        record(t, 2, &entries);
        let mut symbols = vec![b.eob as usize];
        symbols.extend(b.syms.bytes.iter().map(|&x| x as usize));
        for &i in &b.syms.pos256 {
            symbols[i as usize + 1] = 256;
        }
        record(t, 3, &symbols);
    });
}
pub(crate) fn inserted() {
    STATE.with_borrow_mut(|t| t.inserted = true);
}
pub(crate) fn flags(v: Vec<usize>) {
    STATE.with_borrow_mut(|t| {
        t.elimination.clear();
        t.elimination.push(v.len());
        t.elimination.extend(v);
    });
}
pub(crate) fn splice(x: u32, y: u32, a: u32, b: u32, l: u32, r: u32, stop: usize) {
    STATE.with_borrow_mut(|t| {
        t.elimination.extend([
            x as usize, y as usize, a as usize, b as usize, l as usize, r as usize, stop,
        ])
    });
}

pub(crate) fn observe(tag: usize, v: &[usize]) {
    STATE.with_borrow_mut(|t| {
        if tag == 4 {
            let trace = std::mem::take(&mut t.elimination);
            assert!(!trace.is_empty());
            record(t, 6, &trace);
            let mut thin = vec![usize::from(t.inserted)];
            thin.extend_from_slice(v);
            record(t, 4, &thin);
        } else {
            record(t, tag, v);
        }
    });
}
pub(crate) fn visit(order: &[usize], codes: VecDeque<usize>) {
    STATE.with_borrow_mut(|t| {
        t.codes = codes;
        record(t, 8, order);
    });
}
pub(crate) fn page(v: &[usize]) {
    STATE.with_borrow_mut(|t| {
        for &code in &v[2..] {
            t.sizes.push(code >> 16);
            assert_eq!(t.codes.pop_front(), Some(code & 65535));
        }
        record(t, 9, v);
    });
}
pub(crate) fn copied(n: usize, room: usize) {
    STATE.with_borrow_mut(|t| t.pb6.extend([n, room]));
}
pub(crate) fn tile(data: &[u8], carry: usize) {
    STATE.with_borrow_mut(|t| {
        let mut v = vec![carry, usize::from(t.prev_clean)];
        v.extend(data.iter().map(|&x| x as usize));
        record(t, 11, &v);
    });
}
pub fn run(compressed: &[u8], expected: &[u8], sample: Option<String>) {
    let k = Kernels::detect();
    let mut scan = stream::Scanner::new(stream::SliceSource(compressed));
    let mut scratch = Scratch::<bwt::OpenCells>::default();
    let mut out = vec![];
    let mut history = VecDeque::new();
    let mut offset = 0;
    let mut num = 0;
    let mut open = 0;
    let small = sample.is_some();
    let legacy: Vec<usize> = include_str!("facts/evac.txt")
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect();
    let mut training = std::env::var_os("FACTS_TRAIN")
        .map(|p| std::io::BufWriter::new(std::fs::File::create(p).unwrap()));
    let mut log = sample.map(|path| std::io::BufWriter::new(std::fs::File::create(path).unwrap()));
    println!("block\toutput\t{}", SCHEMA.join(" ").replace(' ', "\t"));
    loop {
        STATE.with_borrow_mut(|t| {
            *t = Trace {
                cases: log.take(),
                train: training.is_some() && open < 117,
                values: SCHEMA
                    .iter()
                    .map(|s| vec![0; s.split_whitespace().count()])
                    .collect(),
                ..Trace::default()
            };
        });
        let stream::CompactEvent::Block {
            index, mut symbols, ..
        } = scan.next_compact(block::SymBuf::default()).unwrap()
        else {
            break;
        };
        assert_eq!(index as usize, num);
        front(&symbols, &mut history);
        let buf = std::mem::take(&mut out);
        out = decode_owned(&mut symbols, k, &mut scratch, |n, _| {
            let mut buf = buf;
            buf.reserve(n.saturating_sub(buf.len()));
            buf
        })
        .unwrap();
        assert!(out == expected[offset..offset + out.len()]);
        offset += out.len();
        num += 1;
        STATE.with_borrow_mut(|t| {
            if t.values[4][0] != 0 {
                assert!(t.codes.is_empty());
                let copies = std::mem::take(&mut t.pb6);
                record(t, 12, &copies);
                let n = if small {
                    t.sizes.len()
                } else {
                    legacy[index as usize]
                };
                let sizes = std::mem::take(&mut t.sizes);
                record(t, 13, &sizes[sizes.len() - n..]);
                if t.train {
                    let f = training.as_mut().unwrap();
                    for x in [index as u32, t.price.len() as u32]
                        .into_iter()
                        .chain(t.price.iter().copied())
                    {
                        f.write_all(&x.to_le_bytes()).unwrap();
                    }
                }
                open += 1;
            }
            println!(
                "{}\t{}\t{}",
                index,
                out.len(),
                t.values
                    .iter()
                    .flatten()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join("\t")
            );
            log = t.cases.take();
        });
    }
    STATE.with_borrow_mut(|t| {
        if let Some(mut f) = t.cases.take() {
            f.flush().unwrap();
        }
    });
    if let Some(mut file) = training {
        file.flush().unwrap();
    }
    assert_eq!(offset, expected.len());
    eprintln!("{num} blocks, {open} split, {offset} bytes match, all worker CRCs accepted");
}
