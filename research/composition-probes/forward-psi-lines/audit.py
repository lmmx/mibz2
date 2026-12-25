"""Cross-check all archived arms, totals and decisions. No git or external data needed."""

import csv
from pathlib import Path
import subprocess as sp
import sys

from stream import ARMS, PANEL, PLACEMENTS, ratio

HERE = Path(__file__).resolve().parent
R = HERE / "results"


def rows(name):
    """Read an archived measurement table."""
    with (R / (name + ".tsv")).open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def log(name):
    """Read a complete text receipt as individual lines."""
    return (R / (name + ".txt")).read_text().splitlines()


def replay(name, script, *args):
    """Require exact reproduction of an archived report."""
    got = sp.check_output([sys.executable, HERE / (script + ".py"), *args])
    assert got == (R / (name + ".txt")).read_bytes(), name


def keys(group):
    """Return block identities in encounter order."""
    return [(r["rows"], r["records"], r["primary"]) for r in group]


def check_stages():
    """Check placement, blocks, charged sums and damage signatures."""
    count = rows("counts")
    total = 0
    sizes = {}
    for r in count:
        assert 131072 <= int(r["rows"]) <= 900000
        assert 0 < int(r["records"]) <= int(r["rows"])
        assert 0 <= int(r["primary"]) < int(r["rows"])
    for arm in ("historical", "relay", "strip"):
        cells = rows(arm)
        blocks = rows(arm + "-blocks")
        offset = 0
        assert len(cells) == 30
        for name in PANEL["train"][1]:
            truth = keys([r for r in count if r["input"] == name])
            assert truth
            for turn in range(5):
                order = ("base", arm) if turn % 2 == 0 else (arm, "base")
                for j, a in enumerate(order):
                    call = cells[offset]
                    offset += 1

                    def identity(r):
                        return (r["input"], int(r["round"]), int(r["position"]), r["arm"])

                    expected = (name, turn, j, a)
                    assert identity(call) == expected
                    assert call["threads"] == "0"
                    assert int(call["bytes"]) == sizes.setdefault(name, int(call["bytes"]))
                    data = [r for r in blocks if identity(r) == expected]
                    assert keys(data) == truth
                    assert all(
                        sum(int(r[k]) for r in data) == int(call[k]) for k in ("c", "e", "cw", "ew")
                    )
                    assert all(int(r[k]) > 0 for r in data for k in ("c", "e", "cw", "ew", "out"))
                    total += len(data)
        assert len(blocks) == 10 * len(count)
        if arm != "historical":
            signatures = log(arm + "-checks")[-2:]
            assert all(
                line.split()[2:6] == ["150", "delivered", "transcript", "195127494"]
                for line in signatures
            )
            assert all(line.split()[6] == DAMAGE for line in signatures)
    assert total == 30 * len(count)
    assert [r.split() for r in log("unclocked-checks")] == [
        [a, "150", "195127494", DAMAGE] for a in ("base", "strip")
    ]
    print("training keys", len(count), "paid stage observations", total)
    return sizes


def check_held(sizes):
    """Require each held input at both placements for both designs."""
    held = [x.split() for x in log("held-checks")]
    assert len(held) == 4 * len(PANEL["held"][1])
    for name in PANEL["held"][1]:
        lines = [r for r in held if r[0] == name]
        assert [(r[1], r[2]) for r in lines] == [
            (w, a) for w in ("0", "w10") for a in ("relay", "strip")
        ]
        assert len({tuple(r[3:11]) for r in lines}) == 1
        assert lines[0][-1] == lines[1][-1] and lines[2][-1] == lines[3][-1]
        assert lines[0][9] == "0"
        assert (int(lines[0][4]) == 0) == (name in ("wikidata", "random"))
        sizes[name] = int(lines[0][7])
    print(
        "held checks",
        len(held),
        "eligible calls",
        sum(int(r[4]) for r in held),
        "delivered",
        sum(int(r[7]) for r in held),
    )


def check_panels(sizes):
    """Verify delivery and compare the elapsed ratios against the second stock run."""
    delivered = calls = 0
    for name, (n, labels, t) in PANEL.items():
        data = rows(name)
        assert len(data) == len(PLACEMENTS) * len(labels) * n * len(ARMS)
        for row in data:
            assert int(row["bytes"]) == sizes[row["input"]]
            assert all(int(row[k]) > 0 for k in ("ticks", "rss_kib", "wall_ns", "faults"))
            delivered += int(row["bytes"])
            calls += 1
        replay(name, "stream", "report", name, R / (name + ".tsv"))
        # The official denominator remains 'base'. Report sensitivity to
        # the second identical stock invocation at ten without rescoring.
        for label in labels:
            sample = [r for r in data if r["input"] == label and r["request"] == "w10"]
            print("w10 vs A/A stock", label, end="")
            for field in ("wall_ns", "ticks", "rss_kib"):
                pair = []
                for a in ("strip", "aa"):
                    pair.append([int(r[field]) for r in sample if r["arm"] == a])
                assert len(pair[0]) == len(pair[1]) == n
                m, lo, hi = ratio(*pair, t)
                print(f" {field} {m:.4f} [{lo:.4f},{hi:.4f}]", end="")
            print()
    print("unclocked calls", calls, "delivered", delivered)


DAMAGE = "64836b3e1d61f2414d48eb777351f17ad27ebcfbcc8e558bfb719336df21e123"
if __name__ == "__main__":
    assert __debug__, "use Python with assertions"
    for item, tool in [
        ("price", "price"),
        ("relay", "relay_price"),
        ("repair-price", "repair_price"),
    ]:
        replay(item, tool)
    for arm in ("relay", "strip"):
        replay(arm + "-paid", "score", R, arm)
    sizes = check_stages()
    check_held(sizes)
    check_panels(sizes)
    replay("all-resources", "resources", R)
    assert log("all-resources")[: len(log("resources"))] == log("resources")
    print("all original decisions and totals reproduced")
