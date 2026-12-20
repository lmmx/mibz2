"""Compile both operation-price builds and collect the first 117 Open blocks only."""

from pathlib import Path
import argparse
import csv
import statistics
import subprocess

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "results"
FLAGS = {"default": [], "jcc32": ["-C", "llvm-args=-x86-branches-within-32B-boundaries"]}
UNITS = {"measure": [], "copy": ["-C", "target-feature=+avx2"]}


def prices(build):
    """Return marginal and standalone medians in local core-ns."""
    rows = {}
    with (OUT / f"units-{build}.tsv").open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            u = rows.setdefault(r["unit"], {})
            i = int(r["round"])
            assert i not in u
            u[i] = int(r["ns"]) / int(r["count"])
    for r in rows.values():
        assert sorted(r) == list(range(1, 12))
    summary = {k: statistics.median(v.values()) for k, v in rows.items()}
    for a, b in [
        ("narrow", "wide"),
        ("cursor", "indexed"),
        ("lookup", "flag"),
        ("flat", "packet"),
        ("overlap", "rounded"),
    ]:
        summary[f"{b}-{a}"] = statistics.median(rows[b][i] - rows[a][i] for i in rows[a])
    return summary


def run(work, cpu):
    """Compile every unit before collecting timings, with held-out blocks excluded."""
    data = work / "prices.bin"
    assert data.is_file()
    assert subprocess.check_output(["rustc", "-V"], text=True).startswith("rustc 1.99.1 ")
    assert "avx2" in Path("/proc/cpuinfo").read_text().split("\n\n")[0].split()
    for build, flags in FLAGS.items():
        for op, targets in UNITS.items():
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
                    *targets,
                    HERE / f"{op}.rs",
                    "-o",
                    work / f"{op}-{build}",
                ],
                check=True,
            )
    for build in FLAGS:
        lines = []
        for op in UNITS:
            raw = subprocess.check_output(
                ["taskset", "-c", str(cpu), work / f"{op}-{build}", data], text=True
            ).splitlines()
            assert raw[0] == "round\tunit\tcount\tns"
            lines.extend(raw[bool(lines) :])
        (OUT / f"units-{build}.tsv").write_text("\n".join(lines) + "\n")
        print(build, {k: round(v, 4) for k, v in prices(build).items()}, flush=True)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("directory", type=Path)
    cli.add_argument("--cpu", type=int, required=True)
    args = cli.parse_args()
    run(args.directory.resolve(), args.cpu)
