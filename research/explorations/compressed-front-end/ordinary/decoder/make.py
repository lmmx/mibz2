"""usage: make.py [REVISION]: two copies of the marked decoder under target/cfe-ordinary: `base`, whose code between the marks is the
revision's own, and `changed`, where cargo features choose the changes of this directory (see change.py)."""
import pathlib
import shutil
import subprocess
import sys

here = pathlib.Path(__file__).resolve().parent
top = here.parents[4]
target = top / "target/cfe-ordinary"
rev = sys.argv[1] if len(sys.argv) > 1 else "HEAD"
base, changed = target / "base", target / "changed"
for d in (base, changed):
    shutil.rmtree(d, ignore_errors=True)
subprocess.run([sys.executable, here / "../../shipped/make.py", rev, base], check=True, cwd=top)


def edit(root, name, changes):
    p = root / "src" / name
    t = p.read_text()
    for a, b, count in changes:
        assert t.count(a) == count, (name, t.count(a), a)
        t = t.replace(a, b)
    p.write_text(t)


# ---- both copies: marks inside the inversion, and the private functions a candidate is compared with
# 8 the question whether Open may take the block, 9 the fill, 10 the walk; 3 the rest of the inversion
assert (base / "src/open.rs").read_text().count("!within_cap(recs, p, LIMIT, cap)") == 3
edit(base, "open.rs", [
    ("within_cap(recs, p, LIMIT, cap)", "marked_scan(recs, p, LIMIT, cap)", 3),
    ("fn within_cap(records: &[u16], p: u32, limit: u32, cap: Cap) -> bool {",
     '''fn marked_scan(records: &[u16], p: u32, limit: u32, cap: Cap) -> bool {
    crate::cfe::mark(8);
    let x = within_cap(records, p, limit, cap);
    crate::cfe::mark(3);
    x
}

/// (the copy's: the function as it was, but for its visibility)
pub(crate) fn within_cap(records: &[u16], p: u32, limit: u32, cap: Cap) -> bool {''', 1),
])
edit(base, "bwt.rs", [(
    '''        if !crate::runs::fill(r, n, &mut self.tt, k) {
            return false;
        }
        walk_back_room_with_kernels(&mut self.tt, orig_ptr, out, &mut self.seg, k);
        true
''', '''        crate::cfe::mark(9);
        if !crate::runs::fill(r, n, &mut self.tt, k) {
            return false;
        }
        crate::cfe::mark(10);
        walk_back_room_with_kernels(&mut self.tt, orig_ptr, out, &mut self.seg, k);
        crate::cfe::mark(3);
        true
''', 1)])
edit(base, "placed/contiguous.rs", [
    ("            match s\n                .inverse\n                .invert_and_unrle_runs(",
     "            crate::cfe::route(2);\n            match s\n                .inverse\n                .invert_and_unrle_runs(", 1),
    ("                    buf.settled_crc = Some(crc);\n", "                    buf.settled_crc = Some(crc);\n                    crate::cfe::route(4);\n", 1),
    ("crate::bwt::RunsInvertResult::NotHandled => {\n", "crate::bwt::RunsInvertResult::NotHandled => {\n                    crate::cfe::route(8);\n", 1),
    ("            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;\n",
     "            crate::cfe::route(16);\n            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;\n", 1),
    ("            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n",
     "            crate::cfe::route(1);\n            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n", 1),
])
p = base / "src/bwt.rs"
t = p.read_text()
a = "        crate::cfe::mark(9);\n"
p.write_text(t.replace(a, "        crate::cfe::route(32);\n" + a))
p = base / "src/placed/contiguous.rs"
p.write_text(p.read_text() + '''
/// One worker plans and finishes the blocks at `bits`: for each its route and, where there is a plan, its end, stored CRC, the finisher's CRC
/// (another one: refused) and bytes
#[allow(clippy::type_complexity)]
pub fn cfe_each(data: &[u8], bits: &[u64], level: u32, mut f: impl FnMut(usize, u32, Option<(u64, u32, Option<u32>, &[u8])>)) {
    let k = Kernels::detect();
    let mut d = Decoder::default();
    let mut buf = Buffer::default();
    let mut dst = vec![0u8; 0];
    for (i, &bit) in bits.iter().enumerate() {
        crate::cfe::routed();
        let plan = d.plan(data, bit, level, &mut buf, k);
        let route = crate::cfe::routed();
        let done = plan.map(|p| {
            dst.clear();
            dst.resize(p.len, 0);
            (p.end, p.crc, buf.finish(&mut dst, k))
        });
        f(i, route, done.map(|(e, c, sum)| (e, c, sum, &dst[..])));
    }
}
''')
p = base / "src/lib.rs"
t = p.read_text()
a = "    pub fn blocks(data: &[u8], bits: &[u64], level: u32, traced: usize, finish: bool) -> usize {\n"
assert t.count(a) == 1
p.write_text(t.replace(a, '''    static ROUTE: AtomicU32 = AtomicU32::new(0);
    /// The block's way: 1 records, 2 past the first constructor, 4 settled, 8 declined, 16 the column, 32 the ordinary table
    #[inline]
    pub fn route(bit: u32) {
        ROUTE.fetch_or(bit, Relaxed);
    }
    pub fn routed() -> u32 {
        ROUTE.swap(0, Relaxed)
    }
    pub use crate::placed::contiguous::cfe_each as each;
    /// A block's run records with the shipped functions that read them
    #[derive(Default)]
    pub struct Records {
        runs: crate::runs::Runs,
        pub n: usize,
        tt: crate::bwt::TVector,
    }
    impl Records {
        /// The shipped front; `None` where it refuses the block
        pub fn front(&mut self, s: &Syms) -> Option<usize> {
            self.n = crate::runs::front_compact(&s.0, &mut self.runs, crate::Kernels::detect()).ok()?;
            Some(self.n)
        }
        /// Records made elsewhere: each of 1 to 127 rows, below 2^24 rows in all
        pub fn made(&mut self, records: &[u16]) {
            self.n = self.runs.cfe_made(records);
        }
        pub fn takes(s: &Syms) -> bool {
            crate::runs::takes_runs_compact(&s.0)
        }
        pub fn records(&self) -> &[u16] {
            self.runs.records()
        }
        pub fn injective(&self) -> bool {
            self.runs.is_injective()
        }
        /// Each byte's first link: what `fill` gives `fill_avx2_trusted`
        pub fn next(&self) -> [u32; 256] {
            let mut cum = 0;
            self.runs.cfe_counts().map(|c| {
                cum += c;
                cum - c
            })
        }
        /// The shipped table
        pub fn fill(&mut self) -> &[u32] {
            assert!(crate::runs::fill(&self.runs, self.n, &mut self.tt, crate::Kernels::detect()));
            &self.tt.0
        }
        /// The shipped trusted loop by itself, into `out`
        ///
        /// # Safety
        /// As `runs::fill_avx2_trusted`
        pub unsafe fn fill_trusted(&self, next: [u32; 256], out: &mut Vec<u32>) {
            crate::runs::fill_avx2_trusted(self.runs.records(), self.n as u32, next, out)
        }
    }
    /// `open`'s scan over the records, with a cap of `m` rows and `strips` strips
    pub fn within_cap(records: &[u16], p: u32, m: u32, strips: usize) -> bool {
        crate::open::within_cap(records, p, crate::open::LIMIT, crate::open::Cap { m, strips })
    }
    /// The cap a block of `records` records in `n` rows is held to; `None`: not Open's by its counts
    pub fn cap(records: usize, n: usize, p: u32) -> Option<(u32, usize)> {
        crate::open::OpenCells::cap(records, n, p).map(|c| (c.m, c.strips))
    }
    /// `rle::find_runs`: RLE1's runs in an inverted block, and whether it ends well
    pub fn find_runs(rle: &[u8], runs: &mut Vec<(u32, u8, u8)>) -> bool {
        crate::rle::find_runs(rle, runs, crate::Kernels::detect()).is_ok()
    }
    /// The same by its scalar loop, from the place `from` on, after what `runs` holds
    pub fn find_runs_from(rle: &[u8], runs: &mut Vec<(u32, u8, u8)>, from: usize) -> bool {
        crate::rle::find_runs_scalar(rle, runs, from).is_ok()
    }
    /// Whether the shipped routes scan the records of such a block
    pub fn scans(records: usize, n: usize, p: u32) -> bool {
        cap(records, n, p).is_some_and(|c| c.0 != u32::MAX) && !crate::cells::lazy_counts_admit(records, n)
    }
''' + a))
# CFE_SKIP=ID,ID,..: marks whose code the tracer leaves out, to stay within its 60 million instructions
edit(base, "lib.rs", [
    ("            PAD[if id == 0 { 0 } else { (id + plus) as usize & 255 }].store(1, Relaxed);\n",
     """            let at = if id == 0 { 0 } else { (id + plus) as usize & 255 };
            PAD[if SKIP[at].load(Relaxed) != 0 { 0 } else { at }].store(1, Relaxed);
""", 1),
    ("    static PLUS: AtomicU32", "    static SKIP: [AtomicU8; 256] = [const { AtomicU8::new(0) }; 256];\n    static PLUS: AtomicU32", 1),
    ("        if PLUS.swap(plus, Relaxed) == u32::MAX {\n",
     """        if PLUS.swap(plus, Relaxed) == u32::MAX {
            for x in std::env::var("CFE_SKIP").unwrap_or_default().split(',').filter_map(|x| x.parse::<usize>().ok()) {
                SKIP[x].store(1, Relaxed);
            }
""", 1),
])
edit(base, "rle.rs", [("\nfn find_runs_scalar(", "\npub(crate) fn find_runs_scalar(", 1)])
p = base / "src/runs.rs"
t = p.read_text()
a = "unsafe fn fill_avx2_trusted(runs: &[u16]"
assert t.count(a) == 1
p.write_text(t.replace(a, "pub(crate) " + a) + '''
impl Runs {
    /// (the copy's) records as a front leaves them
    pub(crate) fn cfe_made(&mut self, records: &[u16]) -> usize {
        self.runs.clear();
        self.runs.extend_from_slice(records);
        self.counts = [0; 256];
        let mut n = 0;
        for &x in records {
            assert!((1..=127).contains(&(x & 255)));
            self.counts[usize::from(x >> 8)] += u32::from(x & 255);
            n += usize::from(x & 255);
        }
        assert!(n < 1 << 24);
        (self.trusted, self.len, self.injective) = (true, n, false);
        n
    }
    pub(crate) fn cfe_counts(&self) -> [u32; 256] {
        self.counts
    }
}
''')
(base / "examples/each.rs").write_text('''//! usage: each FILE BLOCKS [HURT SEED]: a line for each listed block: its way through the decoder, end, stored CRC and its bytes' hash;
//! with HURT, that many damaged copies of each block instead. A block whose bytes do not have its CRC is refused, but its bytes are compared too.
use std::hash::Hasher;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut d = std::fs::read(&a[0]).unwrap();
    let list = std::fs::read_to_string(&a[1]).unwrap();
    let hurt: usize = a.get(2).map_or(0, |x| x.parse().unwrap());
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15 ^ a.get(3).map_or(0, |x| x.parse().unwrap());
    let mut rnd = move |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 9) % n
    };
    let line = |tag: &str, route: u32, r: Option<(u64, u32, Option<u32>, &[u8])>| match r {
        Some((end, crc, sum, bytes)) => {
            let mut h = std::hash::DefaultHasher::new();
            h.write(bytes);
            let answer = if sum == Some(crc) { "taken".to_string() } else { format!("refused at the end {sum:08x?}") };
            println!("{tag} way {route} end {end} crc {crc:08x} len {} hash {:016x} {answer}", bytes.len(), h.finish());
        }
        None => println!("{tag} way {route} refused"),
    };
    let rows: Vec<Vec<u64>> = list.lines().map(|l| l.split_whitespace().map(|x| x.parse().unwrap()).collect()).collect();
    let bits: Vec<u64> = rows.iter().map(|r| r[2]).collect();
    if hurt == 0 {
        let level = rows[0][1] as u32;
        mibz2::cfe::each(&d, &bits, level, |i, route, r| line(&format!("{i}"), route, r));
        return;
    }
    for i in 0..bits.len() {
        let end = bits.get(i + 1).copied().unwrap_or(d.len() as u64 * 8);
        for h in 0..hurt {
            // one to three bits, half of them in the header, the tables and the first symbols
            let mut at: Vec<u64> = Vec::new();
            for _ in 0..1 + rnd(3) {
                let span = if rnd(2) == 0 { (end - bits[i]).min(4000) } else { end - bits[i] };
                at.push(bits[i] + rnd(span));
            }
            for &b in &at {
                d[(b / 8) as usize] ^= 128 >> (b % 8);
            }
            mibz2::cfe::each(&d, &bits[i..i + 1], rows[i][1] as u32, |_, route, r| line(&format!("{i}.{h}"), route, r));
            for &b in &at {
                d[(b / 8) as usize] ^= 128 >> (b % 8);
            }
        }
    }
}
''')
(base / "examples/api.rs").write_text('''//! usage: api FILE [HURT SEED]: every public way to decode a whole file: length and hash of its bytes, or the error and where it came;
//! with HURT, for that many copies of the file with one bit turned over
use std::hash::Hasher;
use std::io::Read;

fn show(tag: &str, r: Result<Vec<u8>, String>) {
    match r {
        Ok(v) => {
            let mut h = std::hash::DefaultHasher::new();
            h.write(&v);
            println!("{tag} len {} hash {:016x}", v.len(), h.finish());
        }
        Err(e) => println!("{tag} error {e}"),
    }
}

fn all(tag: &str, d: &[u8]) {
    show(&format!("{tag} decode"), mibz2::decode(d).map_err(|e| format!("{e:?}")));
    for t in [1, 2, 3, 5] {
        show(&format!("{tag} parallel {t}"), mibz2::decode_parallel(d, t).map_err(|e| format!("{e:?}")));
    }
    show(&format!("{tag} whole"), mibz2::placed::contiguous::decode_whole(d, 2, 2).map(|x| x.0).map_err(|e| format!("{e:?}")));
    let mut v = Vec::new();
    let r = mibz2::BzReader::new(d).read_to_end(&mut v).map(|_| ()).map_err(|e| format!("{e:?} after {}", v.len()));
    show(&format!("{tag} reader"), r.map(|()| v));
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut d = std::fs::read(&a[0]).unwrap();
    let hurt: u64 = a.get(1).map_or(0, |x| x.parse().unwrap());
    let mut x: u64 = 0x1234_5678_9ABC_DEF1 ^ a.get(2).map_or(0, |x| x.parse().unwrap());
    if hurt == 0 {
        all("0", &d);
    }
    for h in 0..hurt {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let b = 32 + (x >> 9) % (d.len() as u64 * 8 - 32);
        d[(b / 8) as usize] ^= 128 >> (b % 8);
        all(&format!("{h} bit {b}"), &d);
        d[(b / 8) as usize] ^= 128 >> (b % 8);
    }
}
''')
shutil.copytree(base, changed)
exec((here / "change.py").read_text())
