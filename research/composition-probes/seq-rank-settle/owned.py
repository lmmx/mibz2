"""Independent fresh-process bracket comparison for Seq::fill, see OWNED.md."""

import csv
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
from score import interval

SIZES = {
    "wikidata": 24,
    "text": 12,
    "records": 12,
    "random": 12,
    "runs": 12,
    "onebyte": 12,
    "pattern": 12,
    "distinct": 6,
}
VARIANT = Path(sys.argv[-1]).stem
if VARIANT not in ("lazy", "owned", "matched"):
    raise SystemExit("use owned.tsv, lazy.tsv or matched.tsv for the respective registered designs")
if VARIANT == "matched":
    SIZES = {"wikidata": 32, "distinct": 12}
if VARIANT == "lazy":
    SIZES = {k: {"wikidata": 32, "distinct": 8}.get(k, 128) for k in SIZES}
FIELDS = (
    "layout corpus group position arm ns bytes peak_kib user_s sys_s faults steal_ticks".split()
)


def steal(cpu):
    """Linux cumulative steal for the selected logical CPU, for diagnostics only."""
    return int(Path("/proc/stat").read_text().splitlines()[cpu + 1].split()[8])


def run(out, corpus, path):
    """Rotate ABBA order and keep every observation, including the first group."""
    binaries = {"0": "matched" if VARIANT == "matched" else "base", "3": VARIANT}
    cpu = 4
    os.sched_setaffinity(0, {cpu})
    with path.open("x") as fp:
        writer = csv.writer(fp, delimiter="\t", lineterminator="\n")
        writer.writerow(FIELDS)
        for name, groups in SIZES.items():
            for i in range(groups):
                for layout in ("default", "jcc") if i % 2 == 0 else ("jcc", "default"):
                    print(name, i, layout, flush=True)
                    for j, a in enumerate(
                        "0330" if (i + int(layout == "jcc")) % 2 == 0 else "3003"
                    ):
                        v = binaries[a]
                        exe = out / f"{v}-{layout}" / "release/examples/seqprobe"
                        before = steal(cpu)
                        with subprocess.Popen(
                            [exe, corpus / (name + ".bz2"), "read", "0", a], stdout=subprocess.PIPE
                        ) as proc:
                            line = proc.stdout.read().decode().strip().split("\t")
                            _, status, u = os.wait4(proc.pid, 0)
                            proc.returncode = os.waitstatus_to_exitcode(status)
                            if proc.returncode or len(line) != 6 or line[1:4] != ["read", "0", a]:
                                raise RuntimeError((proc.returncode, line))
                        writer.writerow(
                            [
                                layout,
                                name,
                                i,
                                j,
                                a,
                                *line[4:],
                                u.ru_maxrss,
                                u.ru_utime,
                                u.ru_stime,
                                u.ru_minflt,
                                steal(cpu) - before,
                            ]
                        )
                        fp.flush()


def summarize(path):
    """Fail closed on partial groups or an incomplete comparison."""
    rows = {}
    sizes = {}
    with path.open() as fp:
        for row in csv.DictReader(fp, delimiter="\t"):
            name = row["corpus"]
            assert sizes.setdefault(name, row["bytes"]) == row["bytes"]
            key = (row["layout"], name, int(row["group"]))
            group = rows.setdefault(key, [])
            assert int(row["position"]) == len(group)
            group.append(row)
    assert len(rows) == 2 * sum(SIZES.values())
    arms = "plain_ms direct_ms" if VARIANT == "matched" else f"base_ms {VARIANT}_ms"
    decision = "saving_ms verdict" if VARIANT == "matched" else "pass"
    print(
        f"layout corpus groups {arms} median lo hi peak_ratio user_ratio sys_ratio minflt_ratio margin_ms {decision}".replace(
            " ", "\t"
        )
    )
    for name, n in SIZES.items():
        for layout in ("default", "jcc"):
            groups = []
            for i in range(n):
                group = rows[(layout, name, i)]
                expect = "0330" if (i + int(layout == "jcc")) % 2 == 0 else "3003"
                assert "".join(r["arm"] for r in group) == expect
                groups.append(group)

            def pairs(field):
                """Sum both samples of each arm in every complete group."""
                return [
                    tuple(sum(float(r[field]) for r in g if r["arm"] == a) for a in "03")
                    for g in groups
                ]

            times = pairs("ns")
            b, x = [median(t[i] for t in times) / 2e6 for i in (0, 1)]
            m, lo, hi = interval([y / z for z, y in times])
            peak, user, system, faults = [
                median(y / z for z, y in pairs(f) if z > 0)
                for f in ["peak_kib", "user_s", "sys_s", "faults"]
            ]
            limit = {"wikidata": 0.97, "distinct": 0.97, "text": 1.005}.get(name, 1.015)
            margin = median((limit * z - y) / 2e6 for z, y in times)
            ok = m <= limit and (name != "wikidata" or (hi < 1 and peak <= 1.05))
            decision = [ok]
            if VARIANT == "matched":
                saving = median((z - y) / 2e6 for z, y in times)
                decision = [
                    f"{saving:.5f}",
                    "gain" if hi < 1 else "loss" if lo > 1 else "unresolved",
                ]
            print(
                layout,
                name,
                n,
                *(f"{v:.5f}" for v in [b, x, m, lo, hi, peak, user, system, faults, margin]),
                *decision,
                sep="\t",
            )


if __name__ == "__main__":
    if len(sys.argv) == 2:
        summarize(Path(sys.argv[1]))
    else:
        run(*map(Path, sys.argv[1:]))
