"""Check the archived VM tables without running a decoder or changing the score."""
import argparse
import csv
import functools
import random

from campaign import CELLS
from screen import file_pin
from stage import OUT, P

DATA = P / "data"


def read(name):
    with open(DATA / (name + ".tsv")) as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    assert rows, f"no results in {name}"
    return rows


def check(pins):
    reference, binaries = [], set()
    for suffix in ("base", "nib", "pairs", "b3", "api", "ordinary-controls"):
        results = read("guards-" + suffix)
        assert len(results) == len({r["case"] for r in results}) == 26
        binary_list = results[0]["matched"]
        assert all(r.pop("matched") == binary_list for r in results)
        binaries.update(binary_list.split(","))
        if reference:
            assert results == reference
        else:
            reference = results
    assert len(binaries) == 9
    print(len(reference), "guard cases matched across", len(binaries), "binaries")
    for spec, seed in CELLS.items():
        order = ["stock", "nib"] + (["pq", "b3"] if spec == "x4-10-direct" else [])
        rng = random.Random(seed)
        rows = read(spec)
        for r in range(8):
            if r % 2:
                order.reverse()
            else:
                rng.shuffle(order)
            chunk = rows[len(order) * r:len(order) * (r + 1)]
            assert [row["arm"] for row in chunk] == order
            if not r:
                assert [row["arm"] for row in read("exact-" + spec)] == order
            for index, row in enumerate(chunk):
                assert int(row["pos"]) == index + 1 and int(row["rep"]) == r + 1
        assert len(rows) == len(order) * 8
        print(spec, "order agrees with seed", seed)
    checks = read("compiled")
    assert len(checks) == 4 and {r["arm"] for r in checks} == {"stock", "nib", "pq", "b3"}
    for row in checks:
        name = row["arm"]
        assert row["response"] == "ab validate/1 parallel"
        if pins:
            folder = OUT / (name + "-api-plain")
            assert file_pin(folder / "run") == row["api_sha256"]
            assert file_pin(folder / "libmibz2.rlib") == row["rlib_sha256"]
            assert file_pin(OUT / "validate" / (name + "-ab")) == row["check_driver_sha256"]
    for row in read("exact-x4-10-api"):
        matching, = [r for r in checks if r["arm"] == row["arm"]]
        assert matching["api_sha256"] == row["sha256"]
    train, = read("train-nib-moves")
    hold = {r["arm"]: r for r in read("routes-hold")}
    full = {r["arm"]: r for r in read("movement")}
    assert set(full) == set(hold) == {"stock", "nib"}
    for row in hold.values():
        assert row["exact"] == "1" and row["placed"] == "10" and row["fallbacks"] == "0"
        assert int(row["length"]) == 176400166
    for key in ("tours", "steps", "literals", "short", "long", "long_bytes", "copied", "reopened"):
        assert int(full["nib"][key]) == 4 * (int(hold["nib"][key]) + int(train[key]))
    print("x4 counts equal four times the two disjoint inputs combined")
    samples, cpu_ns = [], 0
    digest = functools.cache(file_pin)
    for path in sorted(DATA.glob("*.tsv")):
        rows = read(path.stem)
        if "build" not in rows[0]:
            continue
        for row in rows:
            samples.append(row)
            assert int(row["wall"]) >= int(row["consumed"]) >= int(row["api"]) > 0
            assert int(row["cap"]) >= int(row["length"])
            cpu_ns += int(row["cpu"])
            if pins:
                mode = row["spec"].split("-")[-1]
                directory = f"{row['arm']}-{mode}-{row['build']}"
                assert digest(OUT / directory / "run") == row["sha256"], directory
    assert len(samples) == 118
    # Also charge eight shadow calls and their wrapper, and count the one oracle.
    children = len(samples) + len(reference) * len(binaries) + 8 + 1
    timed = cpu_ns * 1e-9 + 7.096
    print(f"{len(samples)} screen children, {children} decode calls, {timed:.3f} timed CPU seconds")
    assert children <= 900 and timed <= 1200


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--binaries", action="store_true", help="also require the original binaries locally")
    check(ap.parse_args().binaries)
