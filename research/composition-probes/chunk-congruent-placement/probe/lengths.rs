use mibz2::bits::Bits;
use mibz2::block::*;
fn main() {
    for f in std::env::args().skip(1) {
        let d = std::fs::read(&f).unwrap();
        let k = mibz2::Kernels::detect();
        let mut s: mibz2::Scratch = Default::default();
        let mut o = vec![];
        let mut bit = 32u64;
        let mut v = vec![];
        loop {
            let mut b = Bits::at(&d, bit);
            match read_item(&mut b, 9, vec![]) {
                Ok(Item::Block(x)) => {
                    o.clear();
                    let p = bit;
                    mibz2::decode_block(&x, k, &mut s, &mut o).unwrap();
                    bit = b.bit_pos();
                    v.push((o.len(), (bit - p) / 8));
                }
                Ok(Item::End(_)) => {
                    bit = (b.bit_pos() + 7) / 8 * 8;
                    if bit / 8 + 4 >= d.len() as u64 {
                        break;
                    }
                    bit += 32;
                    v.push((9999999, 0))
                }
                Err(e) => {
                    println!("{e:?}");
                    break;
                }
            }
        }
        let full: Vec<_> = v.iter().filter(|x| x.0 > 65536 && x.0 < 9999999).collect();
        let mut h = std::collections::BTreeMap::new();
        for x in &v {
            *h.entry(x.0).or_insert(0) += 1;
        }
        let mut c: Vec<_> = h.into_iter().collect();
        c.sort_by_key(|x| -x.1);
        std::fs::write(
            format!("{f}.lens"),
            v.iter()
                .filter(|x| x.0 < 9999999)
                .map(|x| x.0.to_string())
                .collect::<Vec<_>>()
                .join(" "),
        )
        .unwrap();
        println!(
            "{f}: {} full={} top={:?}",
            v.len(),
            full.len(),
            &c[..c.len().min(12)]
        );
        println!(" {:?}", &v[..24.min(v.len())]);
    }
}
