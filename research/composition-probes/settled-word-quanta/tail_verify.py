"""Reconcile the final combined decision with the earlier static reports."""

import json

from tail_counts import ALL
from tail_trial import MODES, ROOT


def by_id(rows):
    index = {(r["arm"], r["split"], r["layout"]): r for r in rows}
    assert len(rows) == len(index) == 12
    return index


def check():
    facts = json.loads((ROOT / "decision.json").read_bytes())
    verify = json.loads((ROOT / "exact.json").read_bytes())
    cases = (ROOT.parent / "f4/cases.tsv").read_bytes()
    from hashlib import sha256

    assert all(q["cases"] == sha256(cases).hexdigest() for q in verify.values())
    assert set(verify) == set(facts["decision"]) == set(MODES)
    assert all(set(q["streams"]) == set(ALL) for q in verify.values())
    old = by_id(json.loads((ROOT / "static.json").read_bytes()))
    new = by_id(facts["cells"])
    assert old.keys() == new.keys()
    for key, previous in old.items():
        arm, split, layout = key
        now = new[key]
        assert now["verified"] and not previous["verified"]
        expected = {**previous, "verified": True}
        if all(MODES[arm]):
            singles = [old[k, split, layout]["gain"] for k in MODES if k != arm]
            expected["above_singles"] = previous["gain"] - max(singles)
        assert expected == now, key
        assert now["gain"] < 0 and not now["eligible"]
    for arm, v in facts["decision"].items():
        assert not v["survive"]
        held = [new[arm, "held", l]["gain"] for l in ("D", "J")]
        print(arm, "ten streams, same mutations, held D/J", *(round(t, 8) for t in held))
    print("All twelve cells match after adding verification and the combined comparison")


if __name__ == "__main__":
    check()
