"""Isolate the new producer and its accounting inside the frozen rank harness."""

import argparse
import importlib.util
import subprocess as sp
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "3c0ce26ab2226bd9abc443104dcd6219719ebe15"
PREV = "7876bc7d4d6a8ab87cf90a2b098c6eb292cea078"
P = "research/composition-probes/retained-rank-events"


def build(d, role, form):
    assert __debug__ and (ROOT / "target").resolve() in d.resolve().parents
    with tempfile.TemporaryDirectory() as tmp:
        h = Path(tmp) / P
        h.mkdir(parents=True)
        payload = sp.check_output(["git", "archive", f"{PREV}:{P}"], cwd=ROOT)
        sp.run(["tar", "-x", "-C", h], input=payload, check=True)
        spec = importlib.util.spec_from_file_location("rank", h / "stage.py")
        old = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(old)
        old.ROOT = ROOT
        sp.run(
            [
                "git",
                "diff",
                "--exit-code",
                old.BASE,
                BASE,
                "--",
                "src",
                "research/composition-probes/open-first-pass-construction/patches.py",
            ],
            cwd=ROOT,
            check=True,
        )
        old.BASE = BASE
        (h / "emit.rs").write_bytes((HERE / "emit.rs").read_bytes())

        def edit(name, key, text):
            old.altered(h / name, key, text)

        edit("order.rs", "pub events: Vec<u32>", "pub events: Vec<u64>")
        edit("order.rs", "v >> 12", "v >> 8")
        edit("order.rs", "r >= 0xf0000000", "r >> 32 > 16")
        edit("order.rs", "((r >> 8) & 0xfffff)", "(r >> 32)")
        # The bucket reservation over-counts strips. Eligibility
        # still needs the *actual* retained number in the uncertain band.
        edit("order.rs", "let mut strips = 0;", "let mut strips = 0; let mut actual=retained;")
        edit("order.rs", "strips += 1;", "strips += 1; actual -= w & 31;")
        edit("order.rs", "retained + 1 <= cap.m", "actual + 1 <= cap.m")
        s = (h / "consume.rs").read_text()
        i = s.index("                    let thin = r <")
        j = s.index("                    if x + w > p", i)
        s = (
            s[:i]
            + """                    let w = (r >> 32) as u32;
                    let thin = w <= 16;
"""
            + s[j:]
        )
        s = s[: s.index("#[inline(never)]\n#[allow(clippy::too_many_arguments)]\nfn scatter")]
        (h / "consume.rs").write_text(s + (HERE / "scatter.rs").read_text())
        edit("consume.rs", "t.sums[a] >> 12", "t.sums[a] >> 8")
        edit("consume.rs", "let mut ends = starts;", "let mut ends = [0u64; 256];")
        edit(
            "consume.rs",
            "std::array::from_fn(|a| (ends[a] - starts[a]) / 2)",
            "snapshot(&ends, &base, &starts)",
        )
        if form == "packed":
            from compact import narrow

            narrow(h, old)
        old.stage(d.resolve(), role)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("d", type=Path)
    p.add_argument("--role", choices=["micro", "order"], default="micro")
    p.add_argument("--form", choices=["wide", "packed"], default="wide")
    a = p.parse_args()
    build(a.d, a.role, a.form)
