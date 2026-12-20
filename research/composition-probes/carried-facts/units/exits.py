"""Time variable trip counts against identical total work in one flat loop."""

from pathlib import Path
import argparse
import csv
import statistics
import subprocess
from run import HERE, OUT, FLAGS, prices


def extra(b, kind):
    """Return local incremental ns per group, floored at zero."""
    with (OUT / f"exits-{b}.tsv").open() as f:
        rows = [r for r in csv.DictReader(f, delimiter="\t") if r["unit"] == kind]
    assert len(rows) == 11
    per = [(int(r["nested_ns"]) - int(r["flat_ns"])) / int(r["count"]) for r in rows]
    return max(0, statistics.median(per))


def execute(work, cpu):
    """Compile the loop controls before pinning their timing processes."""
    assert subprocess.check_output(["rustc", "-V"], text=True).startswith("rustc 1.99.1 ")
    for b, flags in FLAGS.items():
        subprocess.run(
            [
                "rustc",
                "--edition=2021",
                "-C",
                "opt-level=3",
                "-C",
                "codegen-units=1",
                "-D",
                "warnings",
                *flags,
                HERE / "exits.rs",
                "-o",
                work / f"exits-{b}",
            ],
            check=True,
        )
    for b in FLAGS:
        data = subprocess.check_output(
            ["taskset", "-c", str(cpu), work / f"exits-{b}", work / "prices.bin"]
        )
        (OUT / f"exits-{b}.tsv").write_bytes(data)
        for k in ("large", "all"):
            x = extra(b, k)
            print(b, k, x, x * 1.024 / prices(b)["hop1"])


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("work", type=Path)
    p.add_argument("--cpu", type=int, required=True)
    args = p.parse_args()
    execute(args.work.resolve(), args.cpu)
