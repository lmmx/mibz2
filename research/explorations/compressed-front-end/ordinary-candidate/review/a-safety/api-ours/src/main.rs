//! usage: api HURT SEED FILE..: every public way to decode a whole file, for each file, or (HURT not 0) for HURT copies of each with one bit turned
//! over: the length and a hash of the bytes, or the error, where it came and how many bytes had been given by then. What two trees say is compared.
#[allow(dead_code)] #[path = "/home/user/mibz2/target/cfe-text/a-safety/drv/src/guard.rs"] mod guard;
#[global_allocator] static A: guard::G = guard::G;
use mibz2::{BzReader, Kernels};
use std::hash::Hasher;
use std::io::Read;

fn show(tag: &str, bytes: &[u8], end: Result<(), String>) {
    let mut h = std::hash::DefaultHasher::new();
    h.write(bytes);
    println!("{tag} len {} hash {:016x} {}", bytes.len(), h.finish(), end.map_or_else(|e| e, |()| "sound".into()));
}

fn whole(tag: &str, r: Result<Vec<u8>, mibz2::Error>) {
    match r {
        Ok(v) => show(tag, &v, Ok(())),
        Err(e) => show(tag, &[], Err(format!("{e:?}"))),
    }
}

fn read<R: Read>(tag: &str, mut r: BzReader<R>) {
    let mut v = Vec::new();
    let end = r.read_to_end(&mut v).map(|_| ()).map_err(|e| format!("{e:?}"));
    show(tag, &v, end);
}

fn all(tag: &str, d: &[u8]) {
    let k = Kernels::detect();
    whole(&format!("{tag} decode"), mibz2::decode(d));
    whole(&format!("{tag} decode, Segmented"), mibz2::decode_with::<mibz2::bwt::Segmented>(d, k));
    for t in [1, 2, 3, 5] {
        whole(&format!("{tag} parallel {t}"), mibz2::decode_parallel(d, t));
    }
    whole(&format!("{tag} whole"), mibz2::placed::contiguous::decode_whole(d, 2, 2).map(|x| x.0));
    whole(&format!("{tag} whole, little room"), mibz2::placed::contiguous::decode_limited(d, 2, 2, 1 << 20).map(|x| x.0));
    read(&format!("{tag} reader"), BzReader::new(d));
    let own = || std::io::Cursor::new(d.to_vec());
    for t in [2, 4] {
        read(&format!("{tag} reader, {t} threads"), BzReader::parallel(own(), t));
        read(&format!("{tag} reader, {t} workers"), BzReader::parallel_workers(own(), t, 2 * t, k, true));
        read(&format!("{tag} reader, one team of {t}"), BzReader::parallel_pipelined(own(), 1, t, 2 * t, k));
    }
    read(&format!("{tag} reader, two teams of 2"), BzReader::parallel_pipelined(own(), 2, 2, 8, k));
    // the first stream's blocks as a caller's range
    if let Some(level) = d.get(3).filter(|x| (b'1'..=b'9').contains(x)) {
        let mut out = Vec::new();
        let r = mibz2::decode_blocks(d, 32, d.len() as u64 * 8, u32::from(level - b'0'), k, &mut out);
        show(&format!("{tag} range"), &out, r.map(|r| println!("{tag} range ends at {} with {} blocks", r.end, r.blocks.len())).map_err(|e| format!("{e:?}")));
    }
}

fn main() {
    guard::FILL.store(std::env::var("FILL").map_or(1, |x| x.parse().unwrap()), std::sync::atomic::Ordering::SeqCst);
    guard::MODE.store(std::env::var("ENDS").map_or(2, |x| x.parse().unwrap()), std::sync::atomic::Ordering::SeqCst);
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (hurt, seed): (u64, u64) = (a[0].parse().unwrap(), a[1].parse().unwrap());
    let mut x = 0x1234_5678_9ABC_DEF1 ^ seed;
    for f in &a[2..] {
        let name = f.rsplit('/').next().unwrap();
        let mut d = std::fs::read(f).unwrap();
        if hurt == 0 {
            all(name, &d);
        }
        for h in 0..hurt {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let b = 32 + (x >> 9) % (d.len() as u64 * 8 - 32);
            d[(b / 8) as usize] ^= 128 >> (b % 8);
            all(&format!("{name}, copy {h}, bit {b}"), &d);
            d[(b / 8) as usize] ^= 128 >> (b % 8);
        }
    }
}
