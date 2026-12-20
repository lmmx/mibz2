"""Measure only the old table operation in both layouts on synthetic bytes."""

from pathlib import Path
import argparse
import csv
import io
import statistics
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from stage import PIN, ROOT  # noqa: E402
from units.run import FLAGS  # noqa: E402


def costs(data):
    """Unscaled medians and per-length test digests."""
    rows = list(csv.DictReader(io.StringIO(data), delimiter="\t"))
    assert len(rows) == 11 * 64
    ns = {}
    sums = {}
    for n in range(1, 65):
        sample = [r for r in rows if int(r["length"]) == n]
        assert sorted(int(r["round"]) for r in sample) == list(range(1, 12))
        assert all(int(r["calls"]) == 65536 and int(r["ns"]) > 0 for r in sample)
        (check,) = {r["checksum"] for r in sample}
        sums[n] = check
        ns[n] = statistics.median(int(r["ns"]) / int(r["calls"]) for r in sample)
    return ns, sums


def run(work, cpu):
    """Build unchanged constants, tables and both portable update routines."""
    work.mkdir(parents=True, exist_ok=True)
    assert (
        subprocess.check_output(["rustc", "-V"], text=True).strip()
        == "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
    )
    source = subprocess.check_output(
        ["git", "show", f"{PIN}:src/crc.rs"], cwd=ROOT, text=True
    )
    tables = source[source.index("pub const POLY:") : source.index("/// The CRC of")]
    sliced = source[
        source.index("pub fn update(mut s:") : source.index("/// x^n mod P")
    ]
    (work / "sliced.rs").write_text(tables + sliced)
    (work / "primitive.rs").write_text((HERE / "primitive.rs").read_text())
    for build, flags in FLAGS.items():
        subprocess.run(
            [
                "rustc",
                "--edition=2021",
                "-O",
                "-C",
                "codegen-units=1",
                "-D",
                "warnings",
                *flags,
                "primitive.rs",
                "-o",
                build,
            ],
            cwd=work,
            check=True,
        )
    prior = None
    out = HERE / "results"
    out.mkdir(exist_ok=True)
    for build in FLAGS:
        data = subprocess.check_output(
            ["taskset", "-c", str(cpu), work / build], text=True
        )
        prices, sums = costs(data)
        assert prior is None or prior == sums
        prior = sums
        (out / f"primitive-{build}.tsv").write_text(data)
        print(build, {k: round(prices[k], 4) for k in (1, 7, 8, 16, 32, 63, 64)})


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("work", type=Path)
    p.add_argument("--cpu", type=int, required=True)
    args = p.parse_args()
    run(args.work.resolve(), args.cpu)
