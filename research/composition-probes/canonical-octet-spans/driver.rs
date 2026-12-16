mod scan_trial {
    use crate::bits::Bits;
    use crate::block::{read_item_compact, CompactItem, SymBuf};
    use std::io::Write;
    #[inline(never)]
    pub fn scan(
        data: &[u8],
        bit: u64,
        limit: usize,
        mut sink: Option<&mut dyn Write>,
    ) -> (u64, usize, usize) {
        let mut br = Bits::at(data, bit);
        let mut reuse = SymBuf::default();
        let mut size = 0;
        let mut blocks = 0;
        while blocks < limit {
            match read_item_compact(&mut br, (data[3] - b'0') as u32, reuse) {
                Ok((CompactItem::Block(b), _)) => {
                    if let Some(out) = sink.as_mut() {
                        writeln!(
                            out,
                            "{} {} {} {} {} {} {}",
                            br.bit_pos(),
                            b.crc,
                            b.orig_ptr,
                            b.eob,
                            b.max_len,
                            b.syms.bytes.len(),
                            b.syms.pos256.len()
                        )
                        .unwrap();
                        out.write_all(&b.seq_to_unseq).unwrap();
                        out.write_all(&b.syms.bytes).unwrap();
                        for &p in &b.syms.pos256 {
                            out.write_all(&p.to_le_bytes()).unwrap();
                        }
                    }
                    std::hint::black_box(&b);
                    size += b.syms.bytes.len();
                    reuse = b.syms;
                    reuse.bytes.clear();
                    reuse.pos256.clear();
                    blocks += 1;
                }
                Ok((CompactItem::End(crc), _)) => {
                    if let Some(out) = sink.as_mut() {
                        writeln!(out, "end {crc} {}", br.bit_pos()).unwrap();
                    }
                    break;
                }
                Err((e, buf)) => {
                    if let Some(out) = sink.as_mut() {
                        writeln!(
                            out,
                            "error {:?} {} {} {}",
                            e,
                            br.bit_pos(),
                            buf.bytes.len(),
                            buf.pos256.len()
                        )
                        .unwrap();
                    } else {
                        panic!("scan failed: {e:?}")
                    }
                    break;
                }
            }
        }
        (br.bit_pos(), blocks, size)
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let start = args[2].parse().unwrap();
    let n = args[3].parse().unwrap();
    let reps = args[4].parse::<usize>().unwrap();
    if reps == 0 {
        let mut out = std::io::BufWriter::new(std::io::stdout().lock());
        scan_trial::scan(&data, start, n, Some(&mut out));
    } else {
        let mut r = (0, 0, 0);
        for _ in 0..reps {
            r = std::hint::black_box(scan_trial::scan(&data, start, n, None));
        }
        println!("{} {} {}", r.0, r.1, r.2);
    }
}
