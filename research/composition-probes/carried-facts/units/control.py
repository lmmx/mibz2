"""Isolate the *existing* FlatQ wire price on the training population."""

from pathlib import Path
import argparse
import os
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from stage import ROOT, FEATURES, export  # noqa: E402
from run import FLAGS, OUT  # noqa: E402


def run(work, cpu):
    """Time the unchanged training worker in both compiler configurations."""
    src = export(work / "flat-control")
    (src / "counts.tsv").write_bytes((OUT / "counts.tsv").read_bytes())
    (src / "wire_price.rs").write_text((HERE / "ctrl.rs").read_text())
    with (src / "lib.rs").open("a") as f:
        f.write("\npub mod wire_price;\n")
    (src / "bin/wire.rs").write_text("""
fn main(){
    let mut args=std::env::args().skip(1);
    let input=std::fs::read(args.next().unwrap()).unwrap();
    let reference=std::fs::read(args.next().unwrap()).unwrap();
    mibz2::wire_price::run(&input,&reference)
}
""")
    p = src / "open.rs"
    s = p.read_text()
    i = s.index(
        "                // SAFETY:", s.index("self.predecessor = Some(flatq::wire_xor_flatq_u16(")
    )
    j = s.index("\n            }\n            match self.tour.try_walk_settle(", i)
    assert s[i:j].count("flatq::wire_fwd_flatq_u16_avx2(") == 1
    p.write_text(
        s[:i]
        + "                let t = std::time::Instant::now();\n"
        + s[i:j]
        + "\n                crate::wire_price::wire(t.elapsed().as_nanos() as u64);"
        + s[j:]
    )
    cwd = src.parent
    assert subprocess.check_output(["rustc", "-V"], cwd=cwd, text=True).startswith("rustc 1.99.1 ")
    for b, f in FLAGS.items():
        env = dict(os.environ, RUSTFLAGS=" ".join(f), CARGO_TARGET_DIR=str(cwd / b))
        subprocess.run(
            [
                "cargo",
                "build",
                "--locked",
                "--offline",
                "--release",
                "--features",
                FEATURES,
                "--bin",
                "wire",
            ],
            env=env,
            cwd=cwd,
            check=True,
        )
    for b in FLAGS:
        tsv = subprocess.check_output(
            [
                "taskset",
                "-c",
                str(cpu),
                cwd / b / "release/wire",
                ROOT / "corpora/wikidata.bz2",
                work / "reference.raw",
            ]
        )
        assert len(tsv.splitlines()) == 117 * 11 + 1
        (OUT / f"wire-control-{b}.tsv").write_bytes(tsv)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("work", type=Path)
    p.add_argument("--cpu", type=int, required=True)
    args = p.parse_args()
    run(args.work.resolve(), args.cpu)
