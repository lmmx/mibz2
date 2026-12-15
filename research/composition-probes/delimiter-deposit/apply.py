"""Wire only the owned route. The original compressed symbols stay intact on decline."""

from pathlib import Path
import subprocess as sp
from stage import stage, HERE, BASE, PREV, ROOT, archive, OPT, FLAGS, once
import sys


def materialize(d, v):
    if v == "stock":
        archive(d, BASE, "src")
        return d / "src"
    src = stage(d, "owned", "given" if v == "gap" else v)
    if v == "gap":
        return src
    o = src / "open.rs"
    lib = src / "lib.rs"
    call = "routed_front" if v == "fused" else "deposit_front"
    if v == "fused":
        from patch import fuse

        r = src / "runs.rs"
        s = r.read_text()
        j = s.index("unsafe fn front_avx2_u8(")
        j = s.index("            if s < 33 {", j)
        step = s[j : s.index("            if w != 0 {", j)].replace(
            "2 <= s <= 32", "1 <= s <= 32"
        )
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
        with o.open("a") as out:
            out.write(
                "impl Kernel { fn split_only(" + first + "(f,ns,heads,meta.over()) } }"
            )
        fuse(r, o, '"word", "fused"', step)
        o.write_text(
            once(
                o.read_text(),
                "        self.open.split_decode(&r.split,n,p,out);",
                """
        let (f,ns,heads,over)=self.open.moved_only(&r.split,n,p,out);
        assert!(!over);
        let (stats,mark,bits)=self.open.finish::<true,true>(&f,ns,&[],n as u32,p,LIMIT,out,&heads);
        self.open.walk(n,stats.retained,mark,bits,out);""",
            )
        )
    lib.write_text(
        once(
            lib.read_text(),
            "runs::split_front(b,&mut s.runs,k)",
            "runs::" + call + "(b,&mut s.runs,k)",
        )
    )
    return src


def check(d, v):
    src = materialize(d, v)
    control = sp.check_output(
        ["git", "show", BASE + ":src/lib.rs"], cwd=ROOT, text=True
    )
    i = control.index("pub(crate) fn decode_owned<")
    control = control[i : control.index("\n}", i) + 2].replace(
        "fn decode_owned<", "fn control_owned<"
    )
    call = "routed_front" if v == "fused" else "deposit_front"
    diff = sp.check_output(
        [
            "git",
            "show",
            PREV + ":research/composition-probes/retained-rank-events/differential.rs",
        ],
        cwd=ROOT,
        text=True,
    )
    diff = diff.replace("::ordinal_front", "::" + call).replace(
        ".apply_ordinal", ".apply_split"
    )
    f = src / "lib.rs"
    r = src / "runs.rs"
    sf = f.read_text()
    sr = r.read_text()
    try:
        r.write_text(sr + "\n" + (HERE / "verify.rs").read_text())
        f.write_text(
            sf
            + "\n"
            + control
            + "\nmod differential {\n"
            + diff
            + "\n}\nfn main(){runs::deposit_audit(); differential::check()}\n"
        )
        sp.run(
            OPT
            + FLAGS
            + [
                "-Cdebug-assertions=yes",
                "-Coverflow-checks=yes",
                "--crate-name",
                "mibz2",
                "src/lib.rs",
                "-o",
                "checks",
            ],
            cwd=d,
            check=True,
        )
        sp.run([d / "checks"], cwd=d, check=True)
    finally:
        r.write_text(sr)
        f.write_text(sf)


if __name__ == "__main__":
    d = Path(sys.argv[1]).resolve()
    if sys.argv[2] == "check":
        check(d, sys.argv[3])
    else:
        materialize(d, sys.argv[3])
