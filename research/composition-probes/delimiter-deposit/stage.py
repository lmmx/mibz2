"""Materialize a pinned, isolated Rust stage test."""

import importlib.util
from pathlib import Path
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "9204ba583dbe0e718d56339adb7ec3e76a08c50d"
GAP = "e9f255e4af2f7f17ead002e5950a1e179af57c16"
PREV = "7876bc7d4d6a8ab87cf90a2b098c6eb292cea078"
OPT = [
    "rustc",
    "--edition=2021",
    "-Ctarget-cpu=native",
    "-Copt-level=3",
    "-Ccodegen-units=1",
]
FLAGS = ["--cfg", 'feature="pooled-division"', "--cfg", 'feature="out-scratch-flat"']


def archive(d, *items):
    d.mkdir(parents=True, exist_ok=True)
    buf = sp.check_output(["git", "archive", *items], cwd=ROOT)
    sp.run(["tar", "-x", "-C", d], input=buf, check=True)


def getmod(f):
    spec = importlib.util.spec_from_file_location(f.stem, f)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def append(f, x):
    with f.open("a") as out:
        out.write("\n" + x + "\n")


def once(s, k, v):
    assert s.count(k) == 1, k
    return s.replace(k, v)


def stage(d, mode="micro", variant="given"):
    assert not d.exists()
    archive(d, BASE, "src")
    archive(d / "gap", GAP + ":research/composition-probes/strip-stream-split")
    archive(
        d / "prev",
        PREV + ":research/composition-probes/retained-rank-events",
        "micro.rs",
        "stats.py",
    )
    src = d / "src"
    o = src / "open.rs"
    r = src / "runs.rs"
    lib = src / "lib.rs"
    s = r.read_text()
    j = s.index("unsafe fn front_avx2_u8(")
    setup = s[
        s.index("    let s2u = &b.seq_to_unseq;", j) : s.index("    let mut slack", j)
    ]
    start = s.index("            if s < 33 {", j)
    step = s[start : s.index("            if w != 0 {", start)]
    step = step.replace("2 <= s <= 32", "1 <= s <= 32")
    saved = sys.argv
    sys.argv = ["gap", "events", "slots", "gap"]
    getmod(d / "gap/stage.py").overlay(src)
    sys.argv = saved
    if variant != "given":
        getmod(HERE / "patch.py").add(r, setup, step, variant)
    if mode == "micro":
        first = (
            o.read_text()
            .split("impl Kernel {\n    fn split_decode(")[1]
            .split("        let (stats,mark,bits)")[0]
        )
        first = once(
            first,
            "out:&mut Vec<u8>){",
            "out:&mut Vec<u8>)->(First,usize,outq::Heads,bool){",
        )
        append(
            o, "impl Kernel { fn split_only(" + first + "(f,ns,heads,meta.over()) } }"
        )
        append(r, (HERE / "oracle.rs").read_text())
        append(
            r,
            (HERE / "supply.rs")
            .read_text()
            .replace("SETUP", setup)
            .replace("ADVANCE", step),
        )
        m = (d / "prev/micro.rs").read_text()
        a = m.index("    fn front(")
        b = m.index("    fn audit(")
        m = m[:a] + (HERE / "calls.rs").read_text() + m[b:]
        m = m.replace(
            "let Some(n) = b[2].front(2, &z, k)",
            "let Some(n) = crate::runs::split_front(&z,&mut b[1].r,k)",
        )
        m = m.replace(
            "            for j in [0, 1, 3] {",
            """            let d=crate::runs::Given::new(&z);
            assert_eq!(d.n,n);
            for j in [0, 2, 3] {""",
        )
        m = m.replace("b[j].front(j, &z, k)", "b[j].front(j, &z, &d, k)")
        m = m.replace("b[3].r.ord.events.len()", "d.ranks.len()")
        m = m.replace("blocks.push(z);", "blocks.push((z,d));")
        m = m.replace("for z in &blocks {", "for (z,d) in &blocks {")
        m = m.replace("work.front(j, bb(z), k)", "work.front(j, bb(z),bb(d), k)")
        m = m.replace(
            '["stock", "guard", "gap", "order"]', '["stock", "gap", "word", "plane"]'
        )
        if variant != "given":
            m = once(
                m,
                "_=>crate::runs::supplied(z,d,&mut self.r,k,arm==3),",
                """2=>crate::runs::supplied(z,d,&mut self.r,k,false),
            _=>crate::runs::deposit_front(z,&mut self.r,k),""",
            )
            m = once(m, '"plane"', '"' + variant + '"')
            m = once(
                m,
                "            let p = z.orig_ptr;",
                """            assert_eq!(&b[1].r.split.events,&b[3].r.split.events,"event mismatch");
            let p = z.orig_ptr;""",
            )
        if variant == "fused":
            m = getmod(HERE / "patch.py").fuse(r, o, m, step)
        append(o, m)
        append(lib, "fn main(){open::probe()}")
        sp.run(
            OPT + FLAGS + ["--crate-name", "mibz2", "src/lib.rs", "-o", "probe"],
            cwd=d,
            check=True,
        )
    return src


if __name__ == "__main__":
    stage(Path(sys.argv[1]).resolve(), *sys.argv[2:])
