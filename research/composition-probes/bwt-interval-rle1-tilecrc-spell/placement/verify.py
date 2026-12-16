"""Hash the complete public result on all supported route and arm combinations."""
from measure import ARMS, COUNTS, DATA, LEDGER, RESULTS, check, digest, inputs, parse, writer


def verify():
    verified = {}
    with (RESULTS / "verification.tsv").open("x") as f:
        out = writer(f, ["name", "mode", "arm", "sha256", *COUNTS, *LEDGER])
        for name, (size, compressed, n, wanted) in inputs().items():
            path = DATA / (name + ".bz2")
            assert path.stat().st_size == size and digest(path) == compressed
            pairs = [("service", a) for a in ARMS]
            if name in ("wiki", "wiki4"):
                pairs.extend(("native", a) for a in ARMS)
            pairs.extend(("service", a + "-audit-dev") for a in ARMS)
            for mode, arm in pairs:
                status, actual, ledger = check(arm, mode, path)
                row = parse(status)
                out.writerow(dict(name=name, mode=mode, arm=arm, sha256=actual, **row,
                                  **(ledger or dict.fromkeys(LEDGER, "-"))))
                f.flush()
                assert actual == wanted and row["bytes"] == n
                assert row["api_ns"] == row["wall_ns"] == 0
                value = row["fold"], row["workers"], row["budget"], row["capacity"]
                assert value == verified.setdefault((name, mode), value), (name, arm, value)
                if arm.endswith("-audit-dev"):
                    assert bool(ledger) == bool(row["workers"])
                    if ledger:
                        assert ledger["buffers"] <= 5 * row["workers"]
                        assert ledger["bytes_at_join"] == row["budget"] + sum(
                            ledger[k] for k in LEDGER[1:-1])
                if name in ("wiki", "wiki4") and mode == "service":
                    assert row["workers"] == 10
                    if arm.endswith("-audit-dev") and arm[0] in "EQT":
                        m = 4 if name == "wiki4" else 1
                        assert row["programs"] == 233 * m and row["declines"] == 0
                        assert row["raw"] == 209_697_662 * m
                        assert row["final"] == 209_691_304 * m >= n * .95
                        assert row["tape"] == (0 if arm[0] == "E" else 59_075_584 * m)
                print(name, mode, arm, row["workers"], row["programs"], flush=True)


if __name__ == "__main__":
    verify()
