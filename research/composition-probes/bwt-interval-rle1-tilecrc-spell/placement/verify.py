"""Hash the complete public result on both dispatch paths. No timing.

Individual checks can overlap unrelated builds. Each optional intermediate
result is keyed by the *whole binary*, compressed input and dispatch mode.
Collect verifies that the checks cover exactly the binaries currently staged.
"""
import argparse
import json

from measure import ARMS, COUNTS, DATA, LEDGER, RESULTS, STAGE, check, digest, executable, inputs, parse, writer

AUDITS = tuple(a + "-audit-dev" for a in ARMS)
ALL = ARMS + AUDITS


def pairs(name):
    for arm in ALL:
        yield "service", arm
        if name in ("wiki", "wiki4") and arm in ARMS:
            yield "native", arm


def observe(name, mode, arm, path):
    status, actual, ledger = check(arm, mode, path)
    row = parse(status)
    assert row["api_ns"] == row["wall_ns"] == 0
    if arm in AUDITS:
        assert bool(ledger) == bool(row["workers"])
        if ledger:
            assert ledger["buffers"] <= 5 * row["workers"]
            assert ledger["bytes_at_join"] == row["budget"] + sum(ledger[k] for k in LEDGER[1:-1])
    if name in ("wiki", "wiki4") and mode == "service":
        assert row["workers"] == 10
        if arm in AUDITS:
            m = 4 if name == "wiki4" else 1
            assert row["programs"] == 233 * m and row["declines"] == 0
            assert row["raw"] == 209_697_662 * m
            if arm[0] in "EQT":
                assert row["final"] == 209_691_304 * m >= row["bytes"] * .95
                assert row["tape"] == (0 if arm[0] == "E" else 59_075_584 * m)
    print(name, mode, arm, row["workers"], row["programs"], flush=True)
    return dict(name=name, mode=mode, arm=arm, sha256=actual, **row,
                **(ledger or dict.fromkeys(LEDGER, "-")))


def cases(arms, cache):
    binaries = {a: digest(executable(a)) for a in arms}
    for name, (size, compressed, n, wanted) in inputs().items():
        path = DATA / (name + ".bz2")
        assert path.stat().st_size == size and digest(path) == compressed
        for mode, arm in pairs(name):
            if arm not in arms:
                continue
            pin = f"{binaries[arm]}-{compressed}-{mode}"
            slot = STAGE / "validation" / (pin + ".json")
            if cache == "collect":
                result = json.loads(slot.read_text())
            else:
                result = observe(name, mode, arm, path)
            assert result["sha256"] == wanted and result["bytes"] == n
            assert (result["name"], result["mode"], result["arm"]) == (name, mode, arm)
            if cache == "prepare":
                slot.parent.mkdir(exist_ok=True)
                with slot.open("x") as f:
                    json.dump(result, f)
            yield result
    assert binaries == {a: digest(executable(a)) for a in arms}


def verify(cache=None, arms=ALL):
    all_rows = list(cases(arms, cache))
    if cache == "prepare":
        return
    verified = {}
    assert len(all_rows) == 80
    with (RESULTS / "verification.tsv").open("x") as f:
        out = writer(f, ["name", "mode", "arm", "sha256", *COUNTS, *LEDGER])
        for row in all_rows:
            out.writerow(row)
            value = tuple(row[k] for k in ("fold", "workers", "budget", "capacity"))
            assert value == verified.setdefault((row["name"], row["mode"]), value)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--prepare", choices=ALL, nargs="+")
    mode.add_argument("--collect", action="store_true")
    args = parser.parse_args()
    verify("collect" if args.collect else "prepare" if args.prepare else None, args.prepare or ALL)
