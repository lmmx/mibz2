//! Decode every whole block of the Wikidata windows with OpenCells, `reps` times.
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, Symbols, BLOCK_MAGIC};
use mibz2::{
    bwt::{ForcedOpenCells, OpenCells},
    decode_block, Kernels, Scratch,
};

fn blocks(data: &[u8]) -> Vec<Symbols> {
    let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
        let mut br = Bits::at(data, b);
        (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
    });
    let mut out = Vec::new();
    let Some(mut bit) = first else { return out };
    let mut level = 9;
    loop {
        let mut br = Bits::at(data, bit);
        let item = read_item(&mut br, level, Vec::new());
        if br.overran() {
            break;
        }
        let end = br.bit_pos();
        match item {
            Ok(Item::Block(b)) => {
                out.push(b);
                bit = end;
            }
            Ok(Item::End(_)) => {
                let at = end.div_ceil(8) as usize;
                match data.get(at..at + 4) {
                    Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                        level = (l - b'0') as u32;
                        bit = (at as u64 + 4) * 8;
                    }
                    _ => break,
                }
            }
            Err(_) => break,
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let reps: usize = args[1].parse().unwrap();
    let mut all = Vec::new();
    for p in &args[2..] {
        all.extend(blocks(&std::fs::read(p).unwrap()));
    }
    let k = Kernels::detect();
    if let Ok(path) = std::env::var("DUMP_COLUMNS") {
        dump_columns(&all, k, &path);
    }
    if std::env::var("VERIFY_PLAIN").is_ok() {
        verify(&all, k);
    }
    if std::env::var("FORCED").is_ok() {
        return run::<ForcedOpenCells>(&all, reps, k);
    }
    run::<OpenCells>(&all, reps, k)
}
fn run<I: mibz2::bwt::InverseBwt + Default>(all: &[Symbols], reps: usize, k: Kernels) {
    let mut s: Scratch<I> = Scratch::default();
    let mut out = Vec::new();
    let (mut bytes, mut fold) = (0usize, 0u64);
    let t = std::time::Instant::now();
    for _ in 0..reps {
        for b in all {
            out.clear();
            let crc = decode_block(b, k, &mut s, &mut out).expect("decode");
            bytes += out.len();
            fold = fold.rotate_left(5) ^ crc as u64;
        }
    }
    eprintln!(
        "blocks {} bytes {} fold {:016x} ms {:.1}",
        all.len(),
        bytes,
        fold,
        t.elapsed().as_secs_f64() * 1e3
    );
}

fn verify(all: &[Symbols], k: Kernels) {
    use mibz2::bwt::Plain;
    let (mut plain, mut open, mut forced) = (
        Scratch::<Plain>::default(),
        Scratch::<OpenCells>::default(),
        Scratch::<ForcedOpenCells>::default(),
    );
    let (mut expected, mut actual, mut forced_out) = (Vec::new(), Vec::new(), Vec::new());
    let mut hash = 0xcbf29ce484222325u64;
    let mut bytes = 0usize;
    for (i, b) in all.iter().enumerate() {
        expected.clear();
        actual.clear();
        forced_out.clear();
        let crc = decode_block(b, k, &mut plain, &mut expected).expect("Plain decode");
        assert_eq!(
            decode_block(b, k, &mut open, &mut actual).expect("Open decode"),
            crc,
            "Open CRC block {i}"
        );
        assert_eq!(
            decode_block(b, k, &mut forced, &mut forced_out).expect("Forced decode"),
            crc,
            "Forced CRC block {i}"
        );
        assert_eq!(actual, expected, "Open bytes block {i}");
        assert_eq!(forced_out, expected, "Forced bytes block {i}");
        bytes += expected.len();
        for &v in &expected {
            hash = (hash ^ u64::from(v)).wrapping_mul(0x100000001b3);
        }
    }
    eprintln!(
        "verified {} blocks {} bytes against Plain; FNV1a {:016x}",
        all.len(),
        bytes,
        hash
    );
}

fn dump_columns(all: &[Symbols], k: Kernels, path: &str) {
    use std::io::Write;
    let mut f = std::fs::File::create(path).unwrap();
    f.write_all(&(all.len() as u32).to_le_bytes()).unwrap();
    let (mut column, mut counts) = (Vec::new(), [0u32; 256]);
    for b in all {
        mibz2::mtf::mtf(b, &mut column, &mut counts, k).unwrap();
        f.write_all(&(column.len() as u32).to_le_bytes()).unwrap();
        f.write_all(&b.orig_ptr.to_le_bytes()).unwrap();
        f.write_all(&column).unwrap();
    }
}
