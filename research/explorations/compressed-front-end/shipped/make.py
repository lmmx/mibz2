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
