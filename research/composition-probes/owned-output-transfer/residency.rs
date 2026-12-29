//! Fresh ownership diagnostic, separate from all qualification binaries.
#![forbid(unsafe_code)]
use std::{env, fs, io::Read};

fn faults() -> (usize, usize) {
    let row = fs::read_to_string("/proc/self/stat").unwrap();
    let parts: Vec<_> = row
        .rsplit_once(") ")
        .unwrap()
        .1
        .split_whitespace()
        .collect();
    (parts[7].parse().unwrap(), parts[9].parse().unwrap())
}

#[derive(Default)]
struct Mapping {
    lo: usize,
    hi: usize,
    writable_private: bool,
    page: Option<usize>,
    dirty: Option<usize>,
    huge: Option<usize>,
    swap: Option<usize>,
}

#[derive(Default)]
struct Total {
    span: usize,
    maps: usize,
    other: usize,
    lo: usize,
    hi: usize,
    huge: usize,
    swap: usize,
}

impl Total {
    // A VMA can contain objects besides the returned Vec. Bound its dirty
    // overlap by putting as many dirty bytes outside (or inside) as possible.
    fn add(&mut self, m: &Mapping, lo: usize, hi: usize) {
        let covered = hi.min(m.hi).saturating_sub(lo.max(m.lo));
        if covered == 0 {
            return;
        }
        assert!(m.writable_private && m.page == Some(4096));
        let rest = m.hi - m.lo - covered;
        let dirty = m.dirty.unwrap();
        self.maps += 1;
        self.span += covered;
        self.other += rest;
        self.lo += dirty.saturating_sub(rest);
        self.hi += dirty.min(covered);
        self.huge += m.huge.unwrap();
        self.swap += m.swap.unwrap();
    }
}

fn snapshot(out: &[u8]) -> Total {
    let start = out.as_ptr().addr();
    let lo = (start / 4096) * 4096;
    let hi = (start + out.len()).next_multiple_of(4096);
    let mut info = Total::default();
    let mut m = Mapping::default();
    for line in fs::read_to_string("/proc/self/smaps").unwrap().lines() {
        let mut fields = line.split_whitespace();
        let name = fields.next().unwrap();
        if let Some((x, y)) = name.split_once('-') {
            info.add(&m, lo, hi);
            m = Mapping {
                lo: usize::from_str_radix(x, 16).unwrap(),
                hi: usize::from_str_radix(y, 16).unwrap(),
                writable_private: fields.next() == Some("rw-p"),
                ..Mapping::default()
            };
        } else {
            let f = match name {
                "Private_Dirty:" => &mut m.dirty,
                "AnonHugePages:" => &mut m.huge,
                "KernelPageSize:" => &mut m.page,
                "Swap:" => &mut m.swap,
                _ => continue,
            };
            *f = Some(fields.next().unwrap().parse::<usize>().unwrap() * 1024);
            assert_eq!(fields.next(), Some("kB"));
        }
    }
    info.add(&m, lo, hi);
    assert_eq!(info.span, hi - lo);
    assert!(info.lo <= info.hi && info.hi <= info.span);
    info
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let data = fs::read(&args[1]).unwrap();
    let before = faults();
    let (mut out, workers) = mibz2::forced(&data, 4).unwrap();
    let after = faults();
    let t = snapshot(&out);
    let mut file = fs::File::open(&args[2]).unwrap();
    let mut buf = [0; 65536];
    for piece in out.chunks(buf.len()) {
        file.read_exact(&mut buf[..piece.len()]).unwrap();
        assert!(piece == &buf[..piece.len()]);
    }
    assert_eq!(file.read(&mut buf).unwrap(), 0);
    out[0] ^= 1;
    std::hint::black_box(&out);
    println!(
        "{} {} {} {} {} {} {} {} {} {} {} {}",
        out.len(),
        out.capacity(),
        workers,
        after.0 - before.0,
        after.1 - before.1,
        t.maps,
        t.span,
        t.other,
        t.lo,
        t.hi,
        t.huge,
        t.swap
    );
}
