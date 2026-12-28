mod gen;
use std::hash::Hasher;

#[derive(PartialEq, Eq, Clone)]
pub struct Answer { tag: String, len: usize, hash: u64, end: String }

fn hash(d: &[u8]) -> u64 { let mut h = std::hash::DefaultHasher::new(); h.write(d); h.finish() }
fn answer(tag: String, d: &[u8], end: String) -> Answer { Answer { tag, len: d.len(), hash: hash(d), end } }

macro_rules! routes { ($name:ident, $c:ident) => { pub mod $name {
    use super::{answer, Answer};
    use std::io::{Read, BufRead};
    use $c::{BzReader, Kernels, bwt, Error};
    use $c::bwt::{Segmented, Plain, OpenCells, Cooperative};
    use $c::parallel::{self, Machine, Plan, StreamDecoder};
    fn whole(v: &mut Vec<Answer>, tag: String, r: Result<Vec<u8>, Error>) {
        v.push(match r { Ok(d) => answer(tag, &d, String::new()), Err(e) => answer(tag, &[], format!("{e:?} | {e}")) });
    }
    fn read(v: &mut Vec<Answer>, tag: String, mut r: impl Read, step: usize) {
        let mut out = Vec::new();
        let end = if step == 0 { r.read_to_end(&mut out).map(|_| ()) } else {
            let mut b = vec![0; step];
            loop { match r.read(&mut b) { Ok(0) => break Ok(()), Ok(n) => out.extend(&b[..n]), Err(e) => break Err(e) } }
        };
        v.push(answer(tag, &out, end.map_or_else(|e| format!("{e:?}"), |()| String::new())));
    }
    fn lent(v: &mut Vec<Answer>, tag: String, mut r: impl BufRead) {
        let mut out = Vec::new();
        let end = loop { match r.fill_buf() { Ok(b) if b.is_empty() => break String::new(), Ok(b) => { let n = b.len(); out.extend_from_slice(b); r.consume(n); }, Err(e) => break format!("{e:?}") } };
        v.push(answer(tag, &out, end));
    }
    fn stream(v: &mut Vec<Answer>, tag: String, d: &[u8], dec: StreamDecoder) {
        let mut out = Vec::new();
        let end = std::thread::scope(|s| {
            s.spawn(|| { for c in d.chunks(100_000) { if dec.write(c.to_vec()).is_err() { return; } } dec.close(); });
            let end = loop { match dec.next_block() { Ok(None) => break String::new(), Ok(Some(b)) => out.extend_from_slice(&b), Err(e) => break format!("{e:?}") } };
            dec.cancel();
            end
        });
        v.push(answer(tag, &out, end));
    }
    fn block_level<I: bwt::InverseBwt>(v: &mut Vec<Answer>, tag: String, d: &[u8], k: Kernels) {
        // block by block through the public pieces
        let (mut out, mut end) = (Vec::new(), String::new());
        let mut s = $c::Scratch::<I>::default();
        if d.len() < 14 { return; }
        let level = d[3].wrapping_sub(b'0') as u32;
        if !(1..=9).contains(&level) { return; }
        let mut br = $c::bits::Bits::at(d, 32);
        let mut syms = Vec::new();
        loop {
            match $c::block::read_item(&mut br, level, std::mem::take(&mut syms)) {
                Ok($c::block::Item::Block(b)) => {
                    if br.overran() { end = "overran".into(); break; }
                    match $c::decode_block(&b, k, &mut s, &mut out) { Ok(c) => end += &format!("{c:08x},"), Err(e) => { end += &format!("{e:?}"); break; } }
                    syms = b.syms;
                }
                Ok($c::block::Item::End(c)) => { end += &format!("end {c:x}"); break; }
                Err((e, _)) => { end += &format!("item {e:?}"); break; }
            }
        }
        v.push(answer(tag, &out, end));
    }
    /// every public way to decode; `wide` = also those that differ only in who does the work
    pub fn all(d: &[u8], wide: u64) -> Vec<Answer> {
        let mut v = Vec::new();
        let k = Kernels::detect();
        let own = || std::io::Cursor::new(d.to_vec());
        whole(&mut v, "decode".into(), $c::decode(d));
        whole(&mut v, "decode_with Segmented".into(), $c::decode_with::<Segmented>(d, k));
        whole(&mut v, "decode_with OpenCells".into(), $c::decode_with::<OpenCells>(d, k));
        if let Some(l @ b'1'..=b'9') = d.get(3) {
            let mut out = Vec::new();
            let r = $c::decode_blocks(d, 32, d.len() as u64 * 8, u32::from(l - b'0'), k, &mut out);
            v.push(answer("decode_blocks".into(), &out, format!("{r:?}")));
        }
        for t in [1, 2, 4, 10] {
            whole(&mut v, format!("contiguous {t}"), $c::placed::contiguous::decode_whole(d, t, t).map(|(mut o, f)| { o.push(f as u8); o }));
            whole(&mut v, format!("parallel {t}"), $c::decode_parallel(d, t));
        }
        match wide % 6 {
            0 => {
                for t in [2, 4, 10] {
                    read(&mut v, format!("reader workers lazy {t}"), BzReader::parallel_workers(own(), t, 2 * t, k, true), 0);
                    read(&mut v, format!("reader workers {t}"), BzReader::parallel_workers(own(), t, 2 * t, k, false), 0);
                }
                read(&mut v, "reader".into(), BzReader::new(d), 0);
                read(&mut v, "reader by 1000".into(), BzReader::new(d), 1000);
                lent(&mut v, "reader lent".into(), BzReader::new(d));
            }
            1 => {
                for t in [1, 2, 4, 10] {
                    lent(&mut v, format!("pool {t}"), BzReader::parallel_in_memory_as(d.to_vec(), t, Some(t)));
                    read(&mut v, format!("pool {t} by 5000"), BzReader::parallel_in_memory_as(d.to_vec(), t, Some(t - 1)), 5000);
                }
            }
            2 => {
                for m in [2, 4, 10] {
                    let own = || own();
                    whole(&mut v, format!("machine {m}"), parallel::with_machine(Machine::of(m, 2, 20 << 20), || parallel::with_general_from(1, || $c::decode_parallel(d, m))));
                    lent(&mut v, format!("machine {m} in memory"), parallel::with_machine(Machine::of(m, 2, 20 << 20), || parallel::with_general_from(1, || BzReader::parallel_in_memory(d.to_vec(), m))));
                    lent(&mut v, format!("machine {m} reader"), parallel::with_machine(Machine::of(m, 2, 20 << 20), || BzReader::parallel(own(), m)));
                    lent(&mut v, format!("pinned {m} reader"), parallel::with_machine(Machine::of(10, 2, 20 << 20).pinned(m), || BzReader::parallel(own(), m)));
                }
            }
            3 => {
                read(&mut v, "one team of 4".into(), BzReader::parallel_pipelined(own(), 1, 4, 8, k), 0);
                read(&mut v, "teams 2x2".into(), BzReader::parallel_pipelined(own(), 2, 2, 8, k), 0);
                read(&mut v, "planned teams 2x3".into(), BzReader::parallel_planned(own(), Plan::Teams { teams: 2, k: 3 }, 8, k), 0);
                read(&mut v, "planned teams 3x3".into(), BzReader::parallel_planned(own(), Plan::Teams { teams: 3, k: 3 }, 8, k), 0);
                read(&mut v, "service".into(), BzReader::parallel_service(own(), 2, 3, 2, 8, k), 0);
                whole(&mut v, "decode_with Cooperative".into(), $c::decode_with::<Cooperative<2>>(d, k));
            }
            4 => {
                for t in [1, 2, 4, 10] {
                    whole(&mut v, format!("placed {t}"), $c::placed::decode_placed(d, t, 4 << 20));
                    whole(&mut v, format!("contiguous {t} in little room"), $c::placed::contiguous::decode_limited(d, t, t, 1 << 20).map(|x| x.0));
                    whole(&mut v, format!("within {t}"), $c::placed::contiguous::decode_direct_within(d, t, 40 << 20, 1 << 30).map(|(mut o, f)| { o.push(f as u8); o }));
                    let mut dst = vec![0xEE; 40 << 20];
                    let n = $c::placed::contiguous::try_decode_into(d, &mut dst, t);
                    v.push(answer(format!("into {t}"), &dst[..n.unwrap_or(0)], format!("{n:?}")));
                }
            }
            _ => {
                whole(&mut v, "decode_with OpenCells, scalar".into(), $c::decode_with::<OpenCells>(d, Kernels::scalar()));
                whole(&mut v, "decode_with Plain".into(), $c::decode_with::<Plain>(d, k));
                block_level::<Segmented>(&mut v, "blocks Segmented".into(), d, k);
                block_level::<OpenCells>(&mut v, "blocks OpenCells".into(), d, k);
                block_level::<Plain>(&mut v, "blocks Plain".into(), d, k);
                stream(&mut v, "stream 3".into(), d, StreamDecoder::new(3, 6, k));
                stream(&mut v, "stream lazy as Segmented".into(), d, StreamDecoder::new_lazy_as::<Segmented>(4, 8, k));
                stream(&mut v, "stream workers with OpenCells".into(), d, StreamDecoder::workers_with::<OpenCells>(4, 8, k));
                stream(&mut v, "stream workers with Segmented".into(), d, StreamDecoder::workers_with::<Segmented>(2, 4, k));
            }
        }
        v
    }
} } }
routes!(a, ours);
routes!(b, stock);

struct Tally { cases: u64, answers: u64, errors: u64, bad: u64, kinds: std::collections::BTreeMap<String, u64> }
impl Tally {
    fn new() -> Self { Tally { cases: 0, answers: 0, errors: 0, bad: 0, kinds: Default::default() } }
    fn both(&mut self, name: &str, d: &[u8], wide: u64) -> Vec<Answer> {
        let x = std::panic::catch_unwind(|| a::all(d, wide));
        let y = std::panic::catch_unwind(|| b::all(d, wide));
        self.cases += 1;
        let (x, y) = match (x, y) {
            (Ok(x), Ok(y)) => (x, y),
            (x, y) => { println!("PANIC {name}: ours {} stock {}", x.is_err(), y.is_err()); self.bad += 1; return Vec::new(); }
        };
        assert_eq!(x.len(), y.len());
        for (p, q) in x.iter().zip(&y) {
            self.answers += 1;
            self.errors += u64::from(p.end.contains("kind") || p.end.contains("Err"));
            if p != q { self.bad += 1; println!("DIFFERENT {name}: {}\n   ours  {} {:016x} {}\n   stock {} {:016x} {}", p.tag, p.len, p.hash, p.end, q.len, q.hash, q.end); }
        }
        let e = &x[0].end;
        let kind = e.split("kind: ").nth(1).map_or("bytes", |k| k.split(|c: char| !c.is_alphanumeric()).next().unwrap());
        *self.kinds.entry(kind.to_string()).or_default() += 1;
        x
    }
    fn say(&self) { println!("{} files, {} answers, {} of them errors, {} BAD; {:?}", self.cases, self.answers, self.errors, self.bad, self.kinds); }
}

fn main() {
    let v: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| v[i].parse::<u64>().unwrap();
    let mut t = Tally::new();
    match v[0].as_str() {
        // made files: FROM TO [say]
        "made" => for seed in n(1)..n(2) {
            let f = gen::file(seed);
            if v.len() > 3 { println!("{seed}: {} bytes, {}", f.bytes.len(), f.note); }
            let x = t.both(&format!("made {seed} {}", f.note), &f.bytes, seed);
            if x.is_empty() { continue; }
            // what my own decoder says
            let e = &x[0].end;
            let right = match &f.want {
                gen::Want::Bytes(d) => e.is_empty() && x[0].len == d.len() && x[0].hash == hash(d),
                gen::Want::Error(k) => e.contains(&format!("kind: {k}")) && f.at.map_or(true, |i| e.contains(&format!("block: Some({i})"))),
            };
            if !right { t.bad += 1; println!("MINE DIFFERS {seed}: {} {} not {:?} at {:?}; {}", x[0].len, e, match &f.want { gen::Want::Bytes(d) => format!("{} bytes", d.len()), gen::Want::Error(k) => k.to_string() }, f.at, f.note); }
        },
        // files as they are, and COPIES damaged ones of each: SEED COPIES FILE..
        "files" => for (i, p) in v[3..].iter().enumerate() {
            let d = std::fs::read(p).unwrap();
            let name = p.rsplit('/').next().unwrap();
            let mut r = gen::Rng::new(n(1) << 20 | i as u64);
            if n(2) == 0 { for w in 0..6 { t.both(name, &d, w); } }
            for h in 0..n(2) {
                let mut e = d.clone();
                let mut what = String::new();
                match r.below(12) {
                    0 => { let k = r.below(e.len() as u64); e.truncate(k as usize); what += &format!("cut {k}"); }
                    1 => { let k = r.below(e.len() as u64) as usize; let w = r.range(1, 400).min(e.len() - k); let x = r.below(256) as u8; e[k..k + w].fill(x); what += &format!("fill {k} {w}"); }
                    2 => { let k = r.below(e.len() as u64) as usize; e.remove(k); what += &format!("out {k}"); }
                    3 => { if e.len() > 4 { e[3] = b'1' + r.below(9) as u8; } what += "level"; }
                    // the first block's head: its CRC, row, bytes in use, selectors
                    4 | 5 => { let k = 32 + r.below(400.min(e.len() as u64 * 8 - 32)); e[(k / 8) as usize] ^= 128 >> (k % 8); what += &format!("head {k}"); }
                    _ => for _ in 0..r.pick(&[1, 1, 1, 2, 5]) { let k = r.below(e.len() as u64 * 8); e[(k / 8) as usize] ^= 128 >> (k % 8); what += &format!("bit {k} "); }
                }
                t.both(&format!("{name}, copy {h} of seed {}: {what}", n(1)), &e, r.next());
            }
        },
        "hostile" => for kind in 0..4 { std::fs::write(format!("{}/hostile-{kind}.bz2", v[1]), gen::hostile(kind, if kind == 3 { 9 } else { 1 })).unwrap(); },
        "ours" => for p in &v[1..] { let d = std::fs::read(p).unwrap(); let x = ours::decode(&d); println!("{p}: {:?}", x.map(|v| v.len())); },
        "write" => { let f = gen::file(n(1)); std::fs::write(&v[2], &f.bytes).unwrap(); println!("{}", f.note); }
        x => panic!("{x}?"),
    }
    t.say();
    std::process::exit((t.bad > 0) as i32);
}
