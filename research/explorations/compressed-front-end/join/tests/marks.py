#!/usr/bin/env python3
"""usage: marks.py TREE joined|stock : marks at the stage boundaries of a source tree, for the tracer of `../../sim`.

The marks are those of `../../shipped/make.py`: 1 header, selectors and lengths (and the tables, in the shipped decoder), 6 the lookup
loops, 7 the joined decoder's tables, 2 the front, 3 the constructor, 4 finish; 101 and so on for what warms the model. `examples/joined.rs`:

  joined FILE LEVEL TRACED CLAIM...

A claim is one or more first bits joined by `+`. The joined decoder reads a claim's first and last block in two lanes, plans all of its
blocks, and then finishes them; the shipped one plans and finishes each in turn. The last TRACED claims are marked for the tracer. With CFE_FRONT_ONLY set
the constructor and the finish are run but not traced (the tracer keeps 60 million instructions). The program checks every block's CRC, traced or not.
"""
import pathlib
import re
import sys

tree, joined = pathlib.Path(sys.argv[1]), {"joined": True, "stock": False}[sys.argv[2]]


def edit(path, *changes):
    s = (tree / path).read_text()
    for a, b in changes:
        assert s.count(a) == 1, (path, s.count(a), a)
        s = s.replace(a, b)
    (tree / path).write_text(s)


shipped = (pathlib.Path(__file__).resolve().parents[2] / "shipped/make.py").read_text()
# the marks themselves, from there
marks = shipped[shipped.index("pub mod cfe {"):shipped.index("    /// A block's symbols as the front reads them")]
assert marks.count("    pub fn mark(id: u32) {\n") == 1
marks = marks.replace("    pub fn mark(id: u32) {\n", """    pub fn mark(id: u32) {
        static FRONT: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("CFE_FRONT_ONLY").is_some());
        let id = if id > 2 && id < 5 && *FRONT { 0 } else { id };
""")

if joined:
    walk = '''        let claim = Claim { first: 0, last: at.len() - 1 };
        let claims = Claims::new(&at, &vec![level; at.len()], u64::MAX, true, |_| false);
        let mut read = d.read(data, &at, &vec![level; at.len()], &claims, claim, k);
        let mut plans = Vec::new();
        for (i, &bit) in at.iter().enumerate() {
            let read = if i == 0 { read[0].take() } else if i == claim.last { read[LANES - 1].take() } else { let one = Claim { first: i, last: i }; d.read(data, &at, &vec![level; at.len()], &claims, one, k)[0].take() };
            let mut buf = free.pop().unwrap_or_default();
            let plan = d.plan(data, bit, level, read, claims.full(i), &mut buf, k).expect("block");
            crate::cfe::mark(0);
            plans.push((plan, buf));
        }
        for (plan, buf) in plans {
            crate::cfe::mark(4);
            assert_eq!(buf.finish(&mut dst[..plan.len], k), Some(plan.crc));
            crate::cfe::mark(0);
            total += plan.len;
            free.push(buf);
        }
'''
else:
    walk = '''        for &bit in &at {
            let mut buf = free.pop().unwrap_or_default();
            let plan = d.plan(data, bit, level, &mut buf, k).expect("block");
            crate::cfe::mark(4);
            assert_eq!(buf.finish(&mut dst[..plan.len], k), Some(plan.crc));
            crate::cfe::mark(0);
            total += plan.len;
            free.push(buf);
        }
'''
p = tree / "src/placed/contiguous.rs"
s = p.read_text()
s += f'''
/// The blocks of each claim on one worker, the last `traced` claims under marks
pub fn cfe_claims(data: &[u8], claims: &[Vec<u64>], level: u32, traced: usize) -> usize {{
    let k = Kernels::detect();
    let mut d = Decoder::default();
    let mut free: Vec<Buffer> = Vec::new();
    let mut dst = vec![1u8; 48 << 20];
    let mut total = 0;
    for (n, at) in claims.iter().enumerate() {{
        crate::cfe::on(true, if n + traced >= claims.len() {{ 0 }} else {{ 100 }});
        let at = at.clone();
{walk}    }}
    total
}}
'''
p.write_text(s)
br = "let mut br = Bits::at(item_window(data, bit), bit);\n"
lead = " " * 16 if joined else " " * 8
edit("src/placed/contiguous.rs",
     (lead + br, f"{lead}crate::cfe::mark(1);\n{lead}{br}"),
     ("        let s = &mut self.scratch;\n", "        crate::cfe::mark(2);\n        let s = &mut self.scratch;\n"),
     ("                        let program = buf.program.get_or_insert_with(Box::default);\n",
      "                        let program = buf.program.get_or_insert_with(Box::default);\n                        crate::cfe::mark(3);\n"),
     ("            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n", "            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n            crate::cfe::mark(3);\n"),
     )
s = (tree / "src/block.rs").read_text()
old = re.search(r"    let \(res, r\) = decode_runs\(\n.*?\n    \);\n", s, re.S)[0]
assert s.count(old) == 2
(tree / "src/block.rs").write_text(s.replace(old, "    crate::cfe::mark(6);\n" + old + "    crate::cfe::mark(1);\n"))
if joined:
    edit("src/joined/front.rs",
         ("            // SAFETY: the features `read` is compiled for", "            crate::cfe::mark(1);\n            // SAFETY: the features `read` is compiled for"),
         ("            run(&mut live);\n", "            crate::cfe::mark(6);\n            run(&mut live);\n            crate::cfe::mark(1);\n"))
edit("src/lib.rs", ("mod huff;\n", "mod huff;\n#[doc(hidden)]\n" + marks + '''    pub fn claims(data: &[u8], claims: &[Vec<u64>], level: u32, traced: usize) -> usize {
        crate::placed::contiguous::cfe_claims(data, claims, level, traced)
    }
}
'''))
(tree / "examples/joined.rs").write_text('''//! usage: joined FILE LEVEL TRACED CLAIM... : see `marks.py`
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[0]).unwrap();
    let claims: Vec<Vec<u64>> = a[3..].iter().map(|c| c.split('+').map(|x| x.parse().unwrap()).collect()).collect();
    let n = mibz2::cfe::claims(&d, &claims, a[1].parse().unwrap(), a[2].parse().unwrap());
    println!("{n} bytes");
}
''')
