"""Price the retained-row hybrid starting at the restored Rust graph."""

import argparse
import csv
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path
import re
import subprocess

here = Path(__file__).resolve().parent
base = here.parents[1]
stock = base.parent / "open_walk_skip"
fields = (
    "block full m n sites strips arcs contacts constraints pairs intact interrupted "
    "cut singleton visits parts longs dependent internal singles paths all mixed none h1 h2 h3 h4"
).split()
phases = "strips ports contract phases gates materialize group walk".split()


def read(path):
    return list(csv.DictReader(path.read_text().splitlines()))


def dump(path, rows):
    with path.open("w") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0]), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("dumps", type=Path)
    cli.add_argument("work", type=Path)
    cli.add_argument("--san", action="store_true")
    cli.add_argument("--workers", type=int, default=3)
    args = cli.parse_args()
    work = args.work.resolve()
    work.mkdir(parents=True)
    binary = work / "hybrid"
    flags = (
        ["-O1", "-fsanitize=address,undefined", "-fno-sanitize-recover=all"]
        if args.san
        else ["-O3", "-DPROFILE"]
    )
    subprocess.run(
        [
            "g++",
            "-g",
            "-std=c++17",
            *flags,
            here / "screen.cpp",
            stock / "gap_contract.cpp",
            "-o",
            binary,
        ],
        check=True,
    )
    old = read(stock / "gap_catalogue.csv")

    def run(job):
        b, full = job
        idx = int(b["block"])
        graph = args.dumps.resolve() / f"{idx}.bin"
        prefix = work / f"{idx}-{full}"
        raw = prefix.with_suffix(".raw")
        cmd = [binary, graph, str(idx), str(full), raw]
        if not args.san:
            cmd = [
                "valgrind",
                "--tool=callgrind",
                "--cache-sim=yes",
                "--D1=32768,8,64",
                "--LL=262144,4,64",
                "--callgrind-out-file=" + str(prefix) + ".cg",
                *cmd,
            ]
        with prefix.with_suffix(".log").open("w") as log:
            line = subprocess.check_output(cmd, text=True, stderr=log)
        assert sha256(raw.read_bytes()).hexdigest() == b["before_RLE1_sha256"]
        row = dict(zip(fields, map(int, line.strip().split(",")), strict=True))
        assert row["visits"] == row["interrupted"] + row["cut"] + row["singleton"]
        assert row["parts"] == 2 * row["visits"] - row["singleton"]
        assert sum(j * row["h" + str(j)] for j in range(1, 5)) == row["parts"]
        assert row["pairs"] == row["intact"] + row["interrupted"]
        assert row["dependent"] == row["visits"] - 1 + 2 * row["parts"] + row["longs"]
        if full:
            assert row["paths"] == row["all"] + row["mixed"] + row["none"]
            assert int(old[idx]["block"]) == idx + 1
            for k in "m n strips arcs internal singles paths".split():
                assert row[k] == int(old[idx][k]), (idx, k, row[k], old[idx][k])
        row["dump_sha256"] = sha256(graph.read_bytes()).hexdigest()
        cost = []
        if not args.san:
            for i, phase in enumerate(phases, 1):
                cg = Path(str(prefix) + ".cg." + str(i)).read_text()
                assert "desc: Trigger: Client Request: " + phase + "\n" in cg
                assert "desc: LL cache: 262144 B, 64 B, 4-way associative" in cg
                ev = re.search(r"^events: (.+)$", cg, re.M)[1].split()
                count = list(map(int, re.search(r"^totals: (.+)$", cg, re.M)[1].split()))
                v = dict(zip(ev, count, strict=True))
                cost.append(
                    dict(
                        block=idx,
                        full=full,
                        phase=phase,
                        **{k: v[k] for k in ("Ir", "Dr", "Dw", "DLmr", "DLmw")},
                    )
                )
        return row, cost

    cases = [(b, f) for b in read(base / "input.csv") for f in (1, 0)]
    with ThreadPoolExecutor(args.workers) as pool:
        res = list(pool.map(run, cases))
    for (a, _), (b, _) in zip(res[::2], res[1::2], strict=True):
        for k in fields[: fields.index("internal")] + fields[-4:]:
            if k != "full":
                assert a[k] == b[k]
    dump(work / "census.csv", [r for r, _ in res if r["full"]])
    if not args.san:
        dump(work / "cost.csv", [x for _, rows in res for x in rows])


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Use Python without -O")
    main()
