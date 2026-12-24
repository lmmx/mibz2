"""Add the probe to an overlay copy of #3940's head. The shipped functions are not edited; the
fronts without Pass 1 are cut from their text, so they stay the shipped walk."""
import sys
from pathlib import Path

out, here = Path(sys.argv[1]), Path(sys.argv[2])


def sub(t, old, new):
    assert t.count(old) == 1, (old, t.count(old))
    return t.replace(old, new)


def cut(t, start, end, new=""):
    assert t.count(start) == 1 and t.count(end) >= 1, (start, end)
    a = t.index(start)
    return t[:a] + new + t[t.index(end, a):]


def function(t, head):
    a = t.index(head)
    return t[a:t.index("\n}\n", a) + 3]


block = out / "src/block.rs"
block.write_text(block.read_text() + "\n" + (here / "probe_block.rs").read_text())

FEAT = '#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]\n#[inline(never)]\n'
runs = out / "src/runs.rs"
r = runs.read_text()
f = function(r, "unsafe fn front_avx2_u8(")
f = sub(f, "unsafe fn front_avx2_u8(", "pub(super) unsafe fn front_u8_supplied(")
f = cut(f, "    let words = m / 64 + 3;", "    let end = m;")
probe = out / "src/runs/flushbits"
probe.mkdir()
(probe / "supplied.rs").write_text("use super::super::*;\n" + FEAT + f)

ranks = out / "src/runs/ranks.rs"
k = ranks.read_text()
g = function(k, "unsafe fn front(")
bits = sub(g, "unsafe fn front(", "unsafe fn front_supplied(")
bits = cut(bits, "    let words = m_syms / 64 + 3;", "    // ---- Pass 2:")
bits = sub(bits, "    let sp = syms.as_ptr();", "    let sp = syms.as_ptr();")
pairs = sub(g, "unsafe fn front(", "unsafe fn front_pairs(")
pairs = sub(pairs, "    syms: &[u8],", "    syms: &[u8],\n    sh: &super::flushbits::Shape,")
pairs = sub(pairs, "    let sp = syms.as_ptr();\n", "")
pairs = cut(pairs, "    let words = m_syms / 64 + 3;", "    // ---- Pass 2:")
pairs = sub(pairs, "f.lit.iter().map(|w| w.count_ones() as usize).sum()", "sh.pairs.len()")
pairs = sub(pairs, "    let litp = f.lit.as_ptr();\n    let onep = f.one.as_ptr();\n", "")
step = g[g.index("            if s < 33 {"):g.index("            if w != 0 {\n                let t2")]
walk = """    let open_len = u64::from(sh.open);
    if open_len > 0 {
        emit!(*s2u.as_ptr() as u64, open_len, 1);
    }
    let mut wide = sh.wide.as_ptr();
    for &e in &sh.pairs {
        let s = (e >> 8) as usize;
""" + step + """        let mut w = u64::from(e & 255);
        if w == 0 {
            w = u64::from(*wide);
            wide = wide.add(1);
        }
        emit!(c, w, 1);
    }

"""
pairs = cut(pairs, "    let last = m_syms / 64;", "    let m = (epoch as u32) << 16", walk)
t = function(k, "pub(crate) fn try_front(")
tb = sub(t, "fn try_front(", "fn try_supplied(")
tb = sub(tb, "unsafe { front(b, ", "unsafe { front_supplied(b, ")
tp = sub(t, "fn try_front(", "fn try_pairs(")
tp = sub(tp, "    k: Kernels,", "    k: Kernels,\n    sh: &super::flushbits::Shape,")
tp = sub(tp, "unsafe { front(b, &b.syms.bytes, r, out) }", "unsafe { front_pairs(b, &b.syms.bytes, sh, r, out) }")
ranks.write_text(k + "\n" + FEAT + bits + FEAT + pairs + tb + tp + """
pub(crate) fn same(a: &Runs, b: &Runs, x: &[u8], y: &[u8]) -> bool {
    let (p, q) = (&a.ranks, &b.ranks);
    p.strips == q.strips && p.rows.0 == q.rows.0 && p.thin.0 == q.thin.0 && p.thick.0 == q.thick.0
        && (p.m, p.n, p.mark, p.runs) == (q.m, q.n, q.mark, q.runs)
        && (0..256).all(|a| {
            let n = p.thin.0[a] as usize;
            p.queues.ranks(x, a, n) == q.queues.ranks(y, a, n)
        })
}
""")
q = out / "src/open/outq.rs"
q.write_text(sub(q.read_text(), """    #[cfg(test)]
    pub(crate) fn ranks(""", "    pub(crate) fn ranks("))
(out / "src/runs/flushbits.rs").write_text((here / "probe_runs.rs").read_text())
runs.write_text(r + "\n#[doc(hidden)]\npub mod flushbits;\n")
(out / "examples/flushbits.rs").write_text("fn main() { mibz2::runs::flushbits::main() }\n")
