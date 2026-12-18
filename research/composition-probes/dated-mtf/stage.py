"""Price payload access with exact decoder symbols, output and frequency tables."""

import argparse
import io
import subprocess as sp
import tarfile
from pathlib import Path

BASE = "b866e1585115acd455496a163506bbb72cd8bed1"
R = "3949c3e2b9e6b366e2dc81356873011e03c73bb4"
PROBE = "research/composition-probes/recency-buckets"
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def previous(file):
    return sp.check_output(["git", "show", f"{R}:{PROBE}/{file}"], cwd=ROOT, text=True)


def oracle(src):
    # Leave the live address calculation observable. The byte (including
    # repeats at rank 255) comes from the separately prepared correct LL.
    src = (
        src[: src.index("        // True index is")]
        + """
        let suffix = end.wrapping_sub(rank ^ 128) & 15;
        std::hint::black_box((j as u8, suffix));
        self.head=known;
        self.advance();
        known
    }
}

"""
        + src[src.index("/// # Safety\n/// AVX2 must") :]
    )
    return (
        src.replace("Self::pack(&mut self.slots, ends(self.ends));", "")
        .replace("shift(&mut self, rank: u8)", "shift(&mut self, rank: u8, known: u8)")
        .replace(
            "    alphabet: &[u8; 256],", "    known: &[u8],\n    alphabet: &[u8; 256],"
        )
        .replace("q.shift(s - 1)", "q.shift(s - 1, known[n])")
        .replace("q.shift(255)", "q.shift(255, known[n])")
    )


def build(dest, form):
    dest = dest.resolve()
    dest.mkdir(parents=True, exist_ok=False)
    raw = sp.check_output(["git", "archive", BASE + ":src"], cwd=ROOT)
    with tarfile.open(fileobj=io.BytesIO(raw)) as t:
        t.extractall(dest / "src", filter="data")
    src = dest / "src"
    orig = previous("recency.rs")
    test = oracle(orig) if form == "oracle" else (HERE / (form + ".rs")).read_text()
    (src / "mtf").mkdir(exist_ok=True)
    for name, program in [("buckets", orig), ("proposal", test)]:
        (src / "mtf" / (name + ".rs")).write_text(program)
    with (src / "mtf.rs").open("a") as f:
        f.write("\nmod buckets;\nmod proposal;\n")
        f.write((HERE / "arms.rs").read_text())
    with (src / "lib.rs").open("a") as f:
        f.write("\n" + previous("driver.rs").split("#[inline(never)]")[0])
        f.write((HERE / "main.rs").read_text())
    cfg = ["--cfg", "oracle"] if form == "oracle" else []
    sp.run(
        [
            "rustc",
            "--edition",
            "2021",
            "-Copt-level=3",
            "-Ccodegen-units=1",
            "-Ctarget-cpu=haswell",
            "-Cllvm-args=-x86-branches-within-32B-boundaries",
            *cfg,
            "--cfg",
            'feature="out-scratch-flat"',
            "--cfg",
            'feature="pooled-division"',
            "--crate-name",
            "mibz2",
            "src/lib.rs",
            "-o",
            "probe",
        ],
        cwd=dest,
        check=True,
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("dest", type=Path)
    p.add_argument("form")
    a = p.parse_args()
    build(a.dest, a.form)
