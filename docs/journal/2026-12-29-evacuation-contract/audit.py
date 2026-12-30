"""Check the committed comparison and minimum panels with the standard library.
Does not trust the prose totals. For recomputation from input data use contract.py.
"""
import csv
from itertools import combinations
from pathlib import Path

HERE = Path(__file__).resolve().parent


def rows(file):
    with file.open() as f:
        data = list(csv.DictReader(f, delimiter="\t"))
    out = {int(row["block"]): row for row in data}
    assert len(out) == len(data) == 233
    return out


def audit():
    pred = rows(HERE/"predictions.tsv")
    ref = rows(HERE.parent/"2026-12-29-evacuation-census/blocks.tsv")
    assert pred.keys() == ref.keys()
    policies = ["page", "plain", "settled", "shadow"]
    failures = ["last_peak", "first_peak", "final_delta", "unsigned", "nonstrict"]
    for i, row in pred.items():
        assert [row[p] for p in policies[:3]] == [ref[i][p] for p in ("page_only", "plain", "settled")]
        assert all(row[k] in ("0", "1") for k in failures)
    print("Matched all 699 historical ledger cells.")
    print("Policy totals:", {p: sum(int(r[p]) for r in pred.values()) for p in policies})
    print("Changed counts:", {k: sum(int(r[k]) for r in pred.values()) for k in failures})
    for n in (3, 4):
        def distinct(blocks):
            return len({tuple(pred[b][p] for b in blocks) for p in policies[:n]}) == n

        assert not any(distinct([b]) for b in pred)
        pairs = [bs for bs in combinations(pred, 2) if distinct(bs)]
        complete = [bs for bs in pairs if all(any(pred[b][k] == "1" for b in bs) for k in failures)]
        print(n, "policies, separating pairs", len(pairs), "also detecting all mutations", complete)
        assert complete == [(166, 381)]
    # A three-policy first-hit predictor that merged any two policies would
    # return different counts in at least one of these two contexts.
    for b in (166, 381):
        print(b, *(pred[b][p] for p in policies))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Use Python with assertions enabled")
    audit()
