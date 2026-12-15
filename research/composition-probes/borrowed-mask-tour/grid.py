"""Fresh process per observation. Pairs in alternating order. Raw CPU and RSS."""

import argparse
import hashlib
import os
import statistics
import subprocess
from pathlib import Path

here = Path(__file__).resolve().parent
target = here.parents[2] / "target/borrowed-mask-tour"


def run():
    p = argparse.ArgumentParser()
    p.add_argument("label")
    p.add_argument("arms", nargs="+")
    p.add_argument("--routes", default="serial")
    p.add_argument("--part", default="train")
    p.add_argument("--copies", type=int, default=2)
    p.add_argument("--rounds", type=int, default=3)
    args = p.parse_args()
    part = target / args.part
    results = Path(os.environ.get("BORROWED_RESULTS", here / "data"))
    hashes = {
        a: hashlib.sha256((target / a / "run").read_bytes()).hexdigest()
        for a in args.arms
    }
    with (results / f"{args.label}.tsv").open("x") as f:
        print(
            "part copies round arm mode route wall_ms ticks thread_ns hwm_kib minflt vcsw ivcsw bytes blocks fold workers lazy window sha256".replace(
                " ", "\t"
            ),
            file=f,
        )
        for route in args.routes.split(","):
            verify = None
            obs = {}
            for i in range(args.rounds):
                for arm in args.arms if i % 2 == 0 else args.arms[::-1]:
                    cpus = "4" if route in ("serial", "seq") else "0,2,4"
                    cmd = [
                        "taskset",
                        "-c",
                        cpus,
                        target / arm / "run",
                        "U",
                        route,
                        part.with_suffix(".bz2"),
                        str(args.copies),
                    ]
                    if not i:
                        with (results / f"{args.label}-{route}-{arm}.log").open(
                            "x"
                        ) as log:
                            check = subprocess.check_output(
                                [*cmd, part.with_suffix(".raw")], stderr=log, text=True
                            )
                        assert (
                            int(check.split()[9])
                            == part.with_suffix(".raw").stat().st_size * args.copies
                        )
                        log_path = Path(log.name)
                        if not log_path.stat().st_size:
                            log_path.unlink()
                    if arm.endswith("_diag"):
                        continue
                    row = subprocess.check_output(cmd, text=True).split()[:15]
                    if verify is None:
                        verify = row[9:]
                    assert verify == row[9:]
                    print(
                        args.part,
                        args.copies,
                        i,
                        arm,
                        *row,
                        hashes[arm],
                        sep="\t",
                        file=f,
                        flush=True,
                    )
                    obs.setdefault(arm, []).append(
                        float(row[4]) / 1e6 if cpus == "4" else float(row[3]) * 10
                    )
                    print(route, i, arm, obs[arm][-1], row[2], row[5], flush=True)
            for arm, vals in obs.items():
                ratios = [a / b for a, b in zip(vals, obs[args.arms[0]])]
                print(route, arm, statistics.median(ratios), ratios, flush=True)


if __name__ == "__main__":
    run()
