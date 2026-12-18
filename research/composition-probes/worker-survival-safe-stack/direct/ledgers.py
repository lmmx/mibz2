"""Reconcile untimed checks and byte counts from the checked-in ledgers."""
import csv
import hashlib
from pathlib import Path
import sys

from fixtures import EXTRA, GUARDS

X4 = "wikidata_x4"
COMPLETE = (838800784, "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf")


def reconcile(folder):
    def rows(name):
        with (folder / (name + ".tsv")).open() as f:
            yield from csv.reader(f, delimiter="\t")

    transcript = (folder / "transcript.txt").read_bytes()
    assert len(transcript.splitlines()) == 98 * 4
    h = hashlib.sha256(transcript).hexdigest()
    assert list(rows("cases")) == [[a + "-base", "cases", "98", h] for a in "SWABC"]

    by_name = {X4: COMPLETE}
    observed = set()
    for check in ("dev-check", "transfer-check"):
        for arm, route, name, n, sha in rows(check):
            key = (arm, route, name)
            assert key not in observed
            observed.add(key)
            assert by_name.setdefault(name, (int(n), sha)) == (int(n), sha)
    expected = {(a + "-base", "direct", name)
                for a in "SWABC" for name in ["train", *GUARDS, *EXTRA]}
    expected |= {(a + "-jcc32", "direct", "train") for a in "SWABC"}
    for a in "SWA":
        expected |= {(a + "-base", r, X4) for r in ("direct", "native", "pool")}
        expected.add((a + "-jcc32", "direct", X4))
        expected.add((a + "-base", "direct", "held"))
    assert observed == expected
    assert (by_name["train"][0] + by_name["held"][0]) * 4 == COMPLETE[0]
    print("Byte checks", len(observed), "case transcript", h)

    counters = {}
    for file in ["dispatch", "control-dispatch", "cycles-a", *("audit-" + a for a in "swabc")]:
        for arm, route, name, kind, *values in rows(file):
            key = (arm.removesuffix("-base-audit"), route, name)
            rec = counters.setdefault(key, {})
            if kind.isnumeric():
                assert "size" not in rec
                rec["size"] = int(kind)
                assert by_name.setdefault(name, (int(kind), *values)) == (int(kind), *values)
            else:
                assert kind not in rec
                rec[kind] = list(map(int, values))
    for k in [400000, 435000, 446000]:
        c = counters["A", "direct", f"cycle-{k}"]
        assert c["size"] == 2 * k and c["scalar"] == c["address"][:2]
        assert c["scalar"][0] == 2 and c["direct"] == [0]
    native = counters["A", "native", X4]
    assert native["direct"] == [0]
    direct = counters["A", "direct", X4]
    for field in ("open", "address", "evac"):
        assert native[field] == direct[field]

    geo = list(rows("geometry"))
    blocks = [dict(zip(geo[0], map(int, values))) for values in geo[1:]]
    accepted = [b for b in blocks if b["m"] >= 65536]
    predicted = [len(accepted), *(sum(b[k] for b in accepted) for k in ("n", "m", "a8"))]
    assert predicted == counters["A", "direct", "train"]["address"][:4]
    for name, arms in (("train", "SWABC"), (X4, "SWA")):
        cell = {a: counters[a, "direct", name] for a in arms}
        basis = cell["S"]["tape"]
        assert basis == cell["W"]["tape"]
        writes = {}
        for a, c in cell.items():
            assert c["open"] == cell["S"]["open"]
            assert c["direct"] == [1, 10, by_name[name][0]]
            if a in "SW":
                assert c["copy"][:3] == basis[:3]
                writes[a] = c["copy"][3]
            else:
                assert c["address"][:3] == basis[:3]
                assert c["evac"][:2] == basis[:2]
                assert c["scalar"] == [0]
                if a == "C":
                    assert c["evac"][3] * 4 == basis[3] * 3
                    pages, writes[a] = c["move"]
                    assert pages * 384 == writes[a] <= c["evac"][3]
                else:
                    assert c["evac"][3] == basis[3]
                    writes[a] = c["evac"][3]
        print(name, "matched blocks", basis[0], "transfer bytes", writes)
        if name == "train":
            for control in "SW":
                print("C vs", control, "fewer bytes", f"{1 - writes['C'] / writes[control]:.2%}")


if __name__ == "__main__":
    reconcile(Path(sys.argv[1]))
