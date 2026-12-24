"""Audit the retained observations without a compiler, network or benchmark data."""
from collections import Counter
import csv
import json
from pathlib import Path
import re
import subprocess
import sys

from weights import rows

D = Path("data")
SPLITS = ("train", "held", "distinct")
MODES = (1, 2, 3, 4, 5, 10, 11, 12, 13)


def table(name):
    with (D / (name + ".tsv")).open() as f:
        yield from csv.DictReader(f, delimiter="\t")


def keyed(name, *fields):
    out = {}
    for r in rows(name):
        key = tuple(r[f] for f in ("id", *fields))
        assert key not in out, (name, key)
        out[key] = r
    return out


def census():
    with Path("../../cost-map/results/block-costs.tsv").open() as f:
        control = list(csv.DictReader(f, delimiter="\t"))
    assert len(control) == 431 and sum(int(r["out_bytes"]) for r in control) == 209700196
    ids = [int(r["block"]) for r in control if int(r["is_open"])]
    assert len(ids) == 233
    for a, b in zip(rows("distinct"), rows("a-tail-check"), strict=True):
        assert all(a[k] == b[k] for k in a if not k.endswith("_ns"))
    for name, panel in zip(SPLITS, (ids[:117], ids[117:], range(3276, 3532)), strict=True):
        a = keyed(name, "t")
        b = keyed("b-" + name, "t")
        c = keyed("c-" + name)
        k = keyed("k-" + name)
        assert len(a) == 9 * len(panel) and len(b) == 4 * len(panel)
        assert len(c) == len(k) == len(panel)
        lengths = Counter()
        for i in panel:
            one = a[i, 1]
            size = one["n"], one["m"], one["bytes"]
            n = one["n"]
            assert 1 <= n <= 900000
            if name != "distinct":
                assert size == tuple(int(control[i][f]) for f in ("n", "m", "out_bytes"))
            lengths.update(one)
            p = 0
            for t in (1, 2, 4, 8, 16, 32, 64, 128, 256):
                x = a[i, t]
                assert size == (x["n"], x["m"], x["bytes"])
                assert p <= x["labelled"] <= n
                assert 1 <= x["plain"] <= x["labelled"]
                assert 0 <= x["single"] <= x["labelled"]
                assert x["queries"] == (n - 1) // t
                p = x["labelled"]
            z = c[i,]
            assert z["period"] == z["n"] == n and z["m"] == size[1]
            assert z["u1"] == one["labelled"] and z["probes"] >= z["variable_lb"]
            for t in (4, 8, 16, 32):
                y = b[i, t]
                assert all(y[f] == a[i, t][f] for f in ("n", "m", "bytes", "labelled"))
                assert y["queries"] == a[i, t]["queries"] + 1
                # C rounds up to a full 32-step binary root, B to the chosen t.
                # At 32 these are identical. Smaller layers can have extra keys.
                extra = ((n + 31) // 32) * (32 // t) - y["queries"]
                assert 0 <= z["u" + str(t)] - y["used"] <= extra
                assert y["r"] == one["labelled"]
            u = k[i,]
            assert 0 <= u["flags"] <= u["queries"]
            assert 0 <= u["edits"] <= u["quartets"]
            assert -u["edits"] <= u["bytes"] - n <= 254 * u["edits"]
        print(name, len(panel), "blocks", lengths["n"], "rows", lengths["bytes"], "bytes")


def calls(name, m, pairs, size, hits):
    records = list(table(f"{name}-{m}"))
    assert len(records) == 2 * pairs
    for j, r in enumerate(records):
        i, pos = divmod(j, 2)
        trial = pos == i % 2
        assert (int(r["round"]), int(r["order"])) == (i, pos)
        assert int(r["wall_ns"]) > 0 and r["direct"] == "true"
        assert int(r["bytes"]) == size
        assert int(r["mode"]) == (m if trial else 0)
        assert int(r["hits"]) == (hits if trial else 0)
    return len(records)


def direct():
    n = 0
    for m in MODES:
        n += calls("direct", m, 1 if m == 12 else 11, 838800784, 932)
        lines = (D / f"direct-{m}.txt").read_text().splitlines()
        assert lines[:-1] == (["supplied 233"] if m in (3, 4, 5, 10, 11, 13) else [])
        assert re.fullmatch(r"VmHWM:\s+[1-9]\d* kB", lines[-1])
    for m in (1, 2, 12):
        n += calls("tail", m, 1, 223200000, 248)
        n += calls("seams", m, 1, 10207608, 17)
        damage = (D / f"damage-{m}.txt").read_text().splitlines()
        assert len(damage) == 14
        for i, line in enumerate(damage):
            assert re.fullmatch(rf"damaged {i} error=true hits=\d+", line)
    spec = {x["case"]: int(x["bytes"]) for x in table("marked-inputs")}
    seen = set()
    for x in table("marked-results"):
        key = x["case"], int(x["mode"])
        assert key not in seen
        seen.add(key)
        size = spec[key[0]]
        assert int(x["hits"]) == int(key[0] != "bad-ptr")
        assert x["trial_direct"] == x["control_direct"] == str(bool(size)).lower()
        assert x["result"] == f"Ok({size})" if size else x["result"].startswith("Err(")
    assert len(spec) == 9 and seen == {(s, m) for s in spec for m in (1, 2, 12)}
    print(n, "direct calls including validation and warm-ups, 42 mutations, 27 marked comparisons")


def ci():
    arms = ("mibz2-whole", "mibz2-whole+general", "mibz2-whole+older")
    for job in (159367726446, 159367726965):
        rows_ci = [json.loads(x) for x in (D / f"ci-{job}.jsonl").read_text().splitlines()]
        assert len(rows_ci) == 18
        assert {(r["round"], r["arm"]) for r in rows_ci} == {(i, arm) for i in range(6) for arm in arms}
        for r in rows_ci:
            assert r["termination"] == "success" and r["out"] == 209700196
            assert r["corpus"] == "wikidata" and r["threads"] == 4 and r["hash"] == "a8830caee5c511a6"
    print("36 CI route controls")


def run(script, *args):
    return subprocess.check_output([sys.executable, script + ".py", *args])


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Enable assertions")
    census()
    assert run("panels") == b"decoded blocks 687 distinct digests 687\n"
    direct()
    ci()
    for script, name in (("choose", "choices"), ("weights", "l-choices")):
        assert run(script, "--freeze") == (D / (name + ".tsv")).read_bytes()
    for script in ("price", "summary", "lower", "choose", "bound", "overlap", "pruned",
                   "collapse", "schedule", "final", "weights", "fast16", "forced"):
        run(script, *SPLITS)
    for script in ("budget", "envelope"):
        assert run(script) == (D / (script + ".txt")).read_bytes()
    print(run("paired").decode(), end="")
