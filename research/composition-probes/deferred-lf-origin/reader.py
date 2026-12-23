"""Full locked readers in a balanced eight-arm crossover."""

import argparse
import hashlib
import itertools
import json
import os
import random
import subprocess as sp
from pathlib import Path

from build import ARMS, LF, LP, git

CASES = tuple(itertools.product(("random", "records", "text", "wiki"), (1, 4)))
ROUNDS = 24
COLUMNS = ("wall", "cpu", "rss_kb", "last_byte_s", "out", "hash", "runq_s", "sampler_s")


def sha(p):
    with p.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def plan():
    g = random.Random(0xD38E2026)
    cases = list(CASES)
    orders = {}
    for c in cases:
        orders[c] = [g.sample(ARMS, len(ARMS))]
        for _ in range(ROUNDS // 8):
            arms = g.sample(ARMS, 8)
            group = [
                [arms[(i + j) % 8] for j in (0, 1, 7, 2, 6, 3, 5, 4)] for i in range(8)
            ]
            assert all(set(col) == set(ARMS) for col in zip(*group))
            assert set(
                itertools.chain.from_iterable(itertools.pairwise(x) for x in group)
            ) == set(itertools.permutations(ARMS, 2))
            g.shuffle(group)
            orders[c].extend(group)
    for rnd in range(ROUNDS + 1):
        g.shuffle(cases)
        for case in cases:
            for label in orders[case][rnd]:
                yield rnd, *case, label


def reference():
    exp = {}
    for raw in git("show", f"{LF}:{LP}/data/reader/identity.jsonl").splitlines():
        rr = json.loads(raw)
        vals = tuple(rr[x] for x in ("compressed", "out", "hash", "sha256"))
        assert exp.setdefault(rr["input"], vals) == vals
    assert set(exp) == {x for x, _ in CASES}
    return exp


def check(p, values):
    assert sha(p) == values[0]
    out = sp.check_output(
        ["bash", "-eo", "pipefail", "-c", 'lbzip2 -n 2 -dc "$1" | sha256sum', "--", p],
        timeout=150,
    )
    assert out.decode().split()[0] == values[-1]


def run(exe, file, t, values, strong):
    env = {k: v for k, v in os.environ.items() if not k.startswith("AB_")}
    if strong:
        env["AB_SHA256"] = "1"
    result = sp.check_output(
        [
            "bash",
            "--noprofile",
            "--norc",
            "-c",
            '"$@"; exit $?',
            "--",
            "taskset",
            "-c",
            "2" if t == 1 else "0-3",
            exe,
            "child",
            "mibz2",
            str(t),
            file,
        ],
        env=env,
        timeout=120,
    )
    r = json.loads(result)
    assert (
        not r["err"]
        and not r["err_kind"]
        and r["wall"] > 0
        and r["cpu"] > 0
        and r["rss_kb"] > 0
    ), r
    assert (r["out"], r["hash"]) == values[1:3], r
    assert r.get("sha256") == (values[-1] if strong else None), r
    return r


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("base", "inputs", "report"):
        parser.add_argument(key, type=Path)
    opt = parser.parse_args()
    assert __debug__, "run with Python assertions"
    exes = {label: opt.base / label / "target/release/examples/ab" for label in ARMS}
    pre = {a: sha(p) for a, p in exes.items()}
    frozen = dict(
        line.split()
        for line in Path(__file__).with_name("locked.sha256").read_text().splitlines()
    )
    assert pre == frozen, (pre, frozen)
    assert len(set(pre.values())) == len(ARMS)
    exp = reference()
    opt.report.mkdir(parents=True)
    for name, values in exp.items():
        check(opt.inputs / name, values)
    with (opt.report / "checks.jsonl").open("x") as out:
        for name, t in CASES:
            for label, exe in exes.items():
                run(exe, opt.inputs / name, t, exp[name], True)
                print(
                    json.dumps([name, t, label, pre[label], *exp[name]]),
                    file=out,
                    flush=True,
                )
            print(name, t, "eight verified", flush=True)
    with (opt.report / "rows.tsv").open("x") as out:
        print("round", "input", "threads", "arm", *COLUMNS, sep="\t", file=out)
        last = -1
        for rnd, name, t, label in plan():
            if rnd != last:
                last = rnd
                print("round", rnd, flush=True)
            row = run(exes[label], opt.inputs / name, t, exp[name], False)
            print(
                rnd,
                name,
                t,
                label,
                *(row[x] for x in COLUMNS),
                sep="\t",
                file=out,
                flush=True,
            )
    assert {a: sha(p) for a, p in exes.items()} == pre
    for name, values in exp.items():
        assert sha(opt.inputs / name) == values[0]
    (opt.report / "end.json").write_text(
        json.dumps(pre, sort_keys=True, indent=2) + "\n"
    )


if __name__ == "__main__":
    main()
