"""Isolate the previous producers and their same-binary stage comparison."""

from pathlib import Path
import subprocess as sp
import sys
import importlib.util

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "49ab56d03bc584233663eae57c5d2811f9652cc7"
GAP = "e9f255e4af2f7f17ead002e5950a1e179af57c16"
OPT = [
    "rustc",
    "--edition=2021",
    "-Ctarget-cpu=native",
    "-Copt-level=3",
    "-Ccodegen-units=1",
]
FLAGS = ["--cfg", 'feature="out-scratch-flat"', "--cfg", 'feature="pooled-division"']


def archive(d, *items):
    d.mkdir(parents=True, exist_ok=True)
    payload = sp.check_output(["git", "archive", *items], cwd=ROOT)
    sp.run(["tar", "-x", "-C", d], input=payload, check=True)


def getmod(f):
    module = importlib.util.spec_from_file_location(f.stem, f)
    loaded = importlib.util.module_from_spec(module)
    module.loader.exec_module(loaded)
    return loaded


def replace(s, k, v, times=1):
    if s.count(k) != times:
        raise ValueError((k, s.count(k), times))
    return s.replace(k, v)


def altered(f, k, v):
    f.write_text(replace(f.read_text(), k, v))


def append(f, text):
    with f.open("a") as out:
        out.write("\n" + text + "\n")


def front(src):
    start = src.index(
        '#[cfg(target_arch = "x86_64")]',
        src.index("/// - Pass 1 loads `p0", src.index("fn front_compact(")),
    )
    return src[start : src.index("\n}", start) + 2]


def owned(src):
    # Keep Slot8 for the ordinary production route, including every decline.
    altered(
        src / "open.rs",
        "self.construct_first_flat(records, p, cap, &mut out[..])",
        "self.construct_first_slot8(records, p, cap, &mut out[..])",
    )

    def insert(f, key, tail):
        altered(src / f, key, key + "\n" + tail)

    insert(
        "bwt.rs",
        "pub trait InverseBwt: Default + Send {",
        """
    fn uses_ordinal(&self) -> bool { false }
    fn apply_ordinal(&mut self, _: &crate::runs::Runs, _: usize, _: u32, _: &mut Vec<u8>) {
        unreachable!()
    }""",
    )
    insert(
        "open.rs",
        "impl<const FORCED: bool> InverseBwt for OpenCellsOf<FORCED> {",
        """
    fn uses_ordinal(&self) -> bool { !FORCED }
    fn apply_ordinal(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>) {
        self.open.ordinal_decode(&r.ord, n, p, out);
    }""",
    )
    lib = src / "lib.rs"
    key = "    let runs_n: Option<usize> = {"
    altered(lib, key, "    let mut ordinal = false;\n" + key)
    altered(
        lib,
        "            Some(runs::front_compact(b, &mut s.runs, k)?)",
        """
            if let Some(n) = s.inverse.uses_ordinal()
                .then(|| runs::ordinal_front(b, &mut s.runs, k)).flatten() {
                ordinal = true;
                Some(n)
            } else {
                Some(runs::front_compact(b, &mut s.runs, k)?)
            }""",
    )
    altered(
        lib,
        "        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);",
        """
        let done = if ordinal {
            s.inverse.apply_ordinal(&s.runs, n, orig_ptr, &mut out);
            true
        } else {
            s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k)
        };""",
    )


def stage(d, mode="micro", variant="order"):
    assert mode in ("micro", "stock", "gap", "guard", "order")
    assert not d.exists()
    archive(
        d,
        BASE,
        "src",
        "research/composition-probes/open-first-pass-construction/patches.py",
    )
    archive(d / "gap", GAP + ":research/composition-probes/strip-stream-split")
    src = d / "src"
    r = src / "runs.rs"
    o = src / "open.rs"
    lib = src / "lib.rs"
    base_runs = r.read_text()
    old = front(base_runs)
    if mode in ("micro", "guard", "order"):
        patches = getmod(
            d / "research/composition-probes/open-first-pass-construction/patches.py"
        )
        if mode == "order":
            patches.patch_a3_flat(src)
        else:
            patches.patch_a5_flat_fused(src)
    if mode in ("micro", "gap"):
        saved = sys.argv
        sys.argv = ["gap", "events", "slots", "gap"]
        getmod(d / "gap/stage.py").overlay(src)
        sys.argv = saved
        if mode == "micro":
            body = (
                o.read_text()
                .split("impl Kernel {\n    fn split_decode(")[1]
                .split("        let (stats,mark,bits)")[0]
            )
            body = replace(
                body,
                "out:&mut Vec<u8>){",
                "out:&mut Vec<u8>)->(First,usize,outq::Heads,bool){",
            )
            append(
                o,
                "impl Kernel { fn split_only(" + body + "(f,ns,heads,meta.over()) } }",
            )
    if mode in ("micro", "order"):
        altered(
            r, "pub struct Runs {", "pub struct Runs {\n    pub(crate) ord: Ordinals,"
        )
        altered(
            r,
            "            runs: Vec::new(),",
            "            ord: Ordinals::default(),\n            runs: Vec::new(),",
        )
        body = (
            old[: old.index("    let mut slack")]
            + (HERE / "emit.rs").read_text()
            + old[
                old.index("    let last = end / 64;") : old.index(
                    "    let n: u64 = cnt.iter()"
                )
            ]
        )
        body = replace(body, "fn front_avx2_u8", "fn ordinal_avx2")
        body = replace(
            body,
            "long!(*s2u.as_ptr() as u64, open_len);",
            "emit!(*s2u.as_ptr() as u64, open_len, q);",
        )
        body += """
    if pos > b.max_len as u64 { return None; }
    // SAFETY: clear established length 0. For every increment a checked
    // write of the new slot in spare_capacity_mut completed first.
    t.events.set_len(used);
    t.sums.clear();
    t.sums.extend_from_slice(&cnt);
    Some(pos as usize)
}
"""
        order = (HERE / "order.rs").read_text()
        consume = (HERE / "consume.rs").read_text()
        if variant != "order":
            body, order, consume = getmod(HERE / "variants.py").change(
                variant, body, order, consume
            )
        append(r, order + "\n" + body)
        append(o, consume)
    if mode == "micro":
        append(
            r,
            replace(old, "fn front_avx2_u8", "fn plain_avx2")
            + """
pub(crate) fn plain_front(b:&crate::block::CompactSymbols, f:&mut Runs,k:Kernels)->Option<usize>{
    assert!(front_fast(k) && b.syms.pos256.is_empty());
    // SAFETY: same feature and symbol guards as production.
    unsafe {plain_avx2(b,&b.syms.bytes,f)}
}
""",
        )
        append(o, (HERE / "micro.rs").read_text())
        append(lib, "fn main(){open::probe()}")
        sp.run(
            OPT + FLAGS + ["--crate-name", "mibz2", "src/lib.rs", "-o", "probe"],
            cwd=d,
            check=True,
        )
    if mode == "order":
        owned(src)
    return src


if __name__ == "__main__":
    stage(Path(sys.argv[1]).resolve(), *sys.argv[2:])
