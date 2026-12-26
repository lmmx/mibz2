"""A copy of the decoder at a revision with marks at its stage boundaries, for `sim`'s tracer.

usage: make.py REVISION DIRECTORY [feature ...]
Marks (a one-byte store at a pad, only when CFE_TRACE is set): 1 Huffman, 2 front, 3 constructor,
4 finish, 5 the constructor after a separate first pass. The code between marks is the revision's own.
"""
import pathlib
import subprocess
import sys

rev, out = sys.argv[1], pathlib.Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
top = subprocess.run(["git", "rev-parse", "--show-toplevel"], check=True, capture_output=True, text=True).stdout.strip()
tar = None
for extra in (["Cargo.lock", "research/composition-probes/cycle-tape-emitter-i9/src"], ["Cargo.lock"], []):
    tar = subprocess.run(["git", "-C", top, "archive", rev, "src", "Cargo.toml", "README.md", *extra], capture_output=True)
    if tar.returncode == 0:
        break
assert tar.returncode == 0, tar.stderr.decode()
subprocess.run(["tar", "-x", "-C", str(out)], input=tar.stdout, check=True)

p = out / "src/placed/contiguous.rs"
s = p.read_text()


def put(old, new, count=1):
    global s
    assert s.count(old) >= 1, old
    s = s.replace(old, new, count)


put("        let mut br = Bits::at(item_window(data, bit), bit);\n",
    "        crate::cfe::mark(1);\n        let mut br = Bits::at(item_window(data, bit), bit);\n")
put("        let s = &mut self.scratch;\n", "        crate::cfe::mark(2);\n        let s = &mut self.scratch;\n")
if "try_program_ranks(" in s:
    put("                        let program = buf.program.get_or_insert_with(Box::default);\n                        if let Some(len) = s.inverse.try_program_ranks(",
        "                        let program = buf.program.get_or_insert_with(Box::default);\n                        crate::cfe::mark(3);\n                        if let Some(len) = s.inverse.try_program_ranks(")
i = s.index("            let n = runs::front_compact(")
j = s.index("            if ptr as usize >= n {", i)
s = s[:j] + "            crate::cfe::mark(3);\n" + s[j:]
# the ordinary route: 7 is the inverse BWT after the plain MTF front (2)
k = s.find("            let n = mtf::mtf_compact(")
if k >= 0:
    e = s.index("            if ptr as usize >= n {", k)
    s = s[:e] + "            crate::cfe::mark(7);\n" + s[e:]
s += '''
/// Plan (and finish) the blocks at `bits` in turn on one worker, tracing the last `traced`
pub fn cfe_blocks(data: &[u8], bits: &[u64], level: u32, traced: usize, finish: bool) -> usize {
    let k = Kernels::detect();
    let mut d = Decoder::default();
    let mut buf = Buffer::default();
    let mut dst = vec![1u8; 48 << 20];
    let mut total = 0;
    for (i, &bit) in bits.iter().enumerate() {
        // all but the last traced block warm the model's caches and predictor (marks 101 on)
        crate::cfe::on(i + traced >= bits.len(), if i + 1 < bits.len() { 100 } else { 0 });
        let plan = d.plan(data, bit, level, &mut buf, k).expect("block");
        crate::cfe::mark(4);
        if finish {
            assert_eq!(buf.finish(&mut dst[..plan.len], k), Some(plan.crc));
        }
        crate::cfe::mark(0);
        total += plan.len;
    }
    total
}
'''
p.write_text(s)
q = out / "src/open.rs"
if q.exists():
    u = q.read_text()
    old = "        if over || f.m > cap.m || ns > cap.strips {\n            return None;\n        }\n"
    if old in u:
        q.write_text(u.replace(old, "        crate::cfe::mark(5);\n" + old, 1))
# the Huffman stage by its parts: 6 is the lookup loop (inside 1), 1 again after it
w = out / "src/block.rs"
u = w.read_text()
old = """    let (res, r) = decode_runs(
        &scratch.tables,
        &scratch.runs[..n_runs],
        r,
        data,
        &mut scratch.chunk,
        &mut scratch.patches,
        &mut syms,
    );
"""
if old in u:
    w.write_text(u.replace(old, "    crate::cfe::mark(6);\n" + old + "    crate::cfe::mark(1);\n"))
# the table builder, open to a candidate's checker
w = out / "src/huff.rs"
u = w.read_text()
if "fn build_into_reference" in u:
    u = u.replace("    #[cfg(test)]\n    pub(crate) fn build_into_reference", "    #[allow(dead_code)]\n    pub(crate) fn build_into_reference")
    u = u.replace("    sub_lut: [u16; SUB_CAP],\n    pub(crate) limit", "    pub(crate) sub_lut: [u16; SUB_CAP],\n    pub(crate) limit")
    w.write_text(u)
v = out / "src/open/outq.rs"
if v.exists():
    u = v.read_text()
    v.write_text(u.replace("""    #[cfg(test)]
    pub(crate) fn ranks(""", "    pub(crate) fn ranks("))
l = out / "src/lib.rs"
t = l.read_text()
t += '''
#[doc(hidden)]
pub mod cfe {
    use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};
    static PAD: [AtomicU8; 256] = [const { AtomicU8::new(0) }; 256];
    static PLUS: AtomicU32 = AtomicU32::new(u32::MAX);
    /// Marks from here on carry `id + plus`; the tracer is told where they are stored
    pub fn on(x: bool, plus: u32) {
        let Some(file) = std::env::var_os("CFE_TRACE").filter(|_| x) else { return };
        if PLUS.swap(plus, Relaxed) == u32::MAX {
            let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
            std::fs::write(file, format!("{}\n{maps}end\n", PAD.as_ptr() as usize)).unwrap();
        }
    }
    #[inline(never)]
    pub fn mark(id: u32) {
        let plus = PLUS.load(Relaxed);
        if plus != u32::MAX {
            PAD[if id == 0 { 0 } else { (id + plus) as usize & 255 }].store(1, Relaxed);
        }
    }
    /// A block's symbols as the front reads them
    pub struct Syms(crate::block::CompactSymbols);
    impl Syms {
        pub fn read(data: &[u8], bit: u64, level: u32) -> Option<Syms> {
            let mut br = crate::bits::Bits::at(data, bit);
            match crate::block::read_item_compact(&mut br, level, Default::default()) {
                Ok((crate::block::CompactItem::Block(b), _)) => Some(Syms(b)),
                _ => None,
            }
        }
        pub fn new(bytes: Vec<u8>, seq: [u8; 256], eob: u16, orig_ptr: u32, max_len: usize) -> Syms {
            Syms(crate::block::CompactSymbols {
                syms: crate::block::SymBuf { bytes, pos256: Vec::new() },
                eob,
                seq_to_unseq: seq,
                orig_ptr,
                crc: 0,
                max_len,
            })
        }
        pub fn bytes(&self) -> &[u8] {
            &self.0.syms.bytes
        }
        pub fn seq(&self) -> &[u8; 256] {
            &self.0.seq_to_unseq
        }
        pub fn eob(&self) -> u16 {
            self.0.eob
        }
        /// Values a symbol may have: the end symbol, which `bytes` does not hold, is the one past them
        pub fn alphabet(&self) -> usize {
            self.0.eob as usize
        }
        pub fn orig_ptr(&self) -> u32 {
            self.0.orig_ptr
        }
        pub fn max_len(&self) -> usize {
            self.0.max_len
        }
        pub fn admits(&self) -> bool {
            crate::runs::ranks::admits(&self.0, crate::Kernels::detect())
        }
    }
    /// The Huffman stage as a worker runs it: header, tables, lookups; buffers kept between blocks
    #[derive(Default)]
    pub struct Stage {
        scratch: crate::block::ScanScratch,
        syms: crate::block::SymBuf,
    }
    impl Stage {
        /// The symbols and the block's fields, or the error; and the bit where the reader stands. `None`: the end mark
        #[inline(never)]
        pub fn read(&mut self, data: &[u8], bit: u64, level: u32) -> (Option<Result<Syms, String>>, u64) {
            let mut br = crate::bits::Bits::at(data, bit);
            let syms = std::mem::take(&mut self.syms);
            let r = crate::block::read_item_compact_with_scratch(&mut br, level, syms, &mut self.scratch);
            let at = br.bit_pos();
            match r {
                Ok((crate::block::CompactItem::Block(b), _)) => (Some(Ok(Syms(b))), at),
                Ok((crate::block::CompactItem::End(_), s)) => {
                    self.syms = s.unwrap_or_default();
                    (None, at)
                }
                Err((e, s)) => {
                    self.syms = s;
                    (Some(Err(format!("{e:?}"))), at)
                }
            }
        }
        /// Give a block's buffer back
        pub fn give(&mut self, s: Syms) {
            self.syms = s.0.syms;
        }
    }
    impl Syms {
        /// Where symbol 256 stood (`bytes` holds a stand-in there)
        pub fn pos256(&self) -> &[u32] {
            &self.0.syms.pos256
        }
        pub fn crc(&self) -> u32 {
            self.0.crc
        }
    }
    /// A table as the shipped builder makes it
    #[derive(Default)]
    pub struct Table(Box<crate::huff::Huff>);
    impl Table {
        #[inline(never)]
        pub fn build(&mut self, lens: &[u8], pairs: bool, triples: bool) {
            self.0.build_into(lens, pairs, triples);
        }
        pub fn root(&self) -> &[u32] {
            &self.0.lut
        }
        pub fn sub(&self) -> &[u16] {
            &self.0.sub_lut
        }
        pub fn limit(&self) -> &[i32] {
            &self.0.limit
        }
        pub fn base(&self) -> &[i32] {
            &self.0.base
        }
        pub fn perm(&self) -> &[u16] {
            &self.0.perm
        }
        pub fn same(&self, o: &Table) -> bool {
            let (a, b) = (&self.0, &o.0);
            a.lut == b.lut && a.sub_lut == b.sub_lut && a.limit == b.limit && a.base == b.base && a.perm == b.perm && a.sym_len == b.sym_len && a.min_len == b.min_len
        }
    }
    /// What the constructor reads, whatever wrote it
    #[derive(PartialEq, Default, Debug)]
    pub struct Canon {
        pub ranks: Vec<Vec<u32>>,
        pub strips: Vec<u32>,
        pub rows: Vec<u32>,
        pub thin: Vec<u32>,
        pub thick: Vec<u32>,
        pub m: u32,
        pub n: usize,
        pub mark: u32,
        pub runs: usize,
    }
    #[derive(Default)]
    pub struct Shipped {
        r: crate::runs::ranks::Ranks,
        out: Vec<u8>,
    }
    impl Shipped {
        #[inline(never)]
        pub fn front(&mut self, s: &Syms) -> bool {
            crate::runs::ranks::try_front(&s.0, &mut self.r, &mut self.out, crate::Kernels::detect(), false).is_some()
        }
        pub fn canon(&self) -> Canon {
            let r = &self.r;
            Canon {
                ranks: (0..256).map(|a| r.queues.ranks(&self.out, a, r.thin.0[a] as usize)).collect(),
                strips: r.strips.clone(),
                rows: r.rows.0.to_vec(),
                thin: r.thin.0.to_vec(),
                thick: r.thick.0.to_vec(),
                m: r.m,
                n: r.n,
                mark: r.mark,
                runs: r.runs,
            }
        }
    }
    pub fn blocks(data: &[u8], bits: &[u64], level: u32, traced: usize, finish: bool) -> usize {
        crate::placed::contiguous::cfe_blocks(data, bits, level, traced, finish)
    }
}
'''
l.write_text(t)
e = out / "examples"
e.mkdir(exist_ok=True)
(e / "cfe.rs").write_text('''//! usage: cfe FILE LEVEL TRACED FINISH BIT...: plan the blocks at these bits; repeats time them
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[0]).unwrap();
    let bits: Vec<u64> = a[4..].iter().map(|x| x.parse().unwrap()).collect();
    let n = mibz2::cfe::blocks(&d, &bits, a[1].parse().unwrap(), a[2].parse().unwrap(), a[3] == "1");
    println!("{n} bytes");
}
''')
c = out / "Cargo.toml"
x = c.read_text()
x = "\n".join(q for q in x.splitlines() if not q.startswith("rust-version"))
import re
# benches and examples that are not in the copy
x = re.sub(r"(?ms)^\[\[(bench|example|test|bin)\]\].*?(?=^\[|\Z)", "", x)
if "[workspace]" not in x:
    x += "\n[workspace]\n"
c.write_text(x)
