"""F29. Account for the changed stop and alias paths. Report only an upper bound."""

from __future__ import annotations

import json
import re
from collections import Counter

from lab import FLAGS
from page_screen import get
from spill_capture import body, one, summary, ways
from spill_trial import REF, ROOT


def inspect(arm, l):
    f = body(arm, l, "edit")
    ops = dict(f)
    start = max(pc for pc, op in f if re.fullmatch(r"mov QWORD PTR \[.*\+0x2d8\],0x0", op))
    clear = one(f, r"mov QWORD PTR \[.*\+0x2f0\],0x0")
    last = one(f, r"mov QWORD PTR \[.*\+0x2d8\],r14")
    failure = one(f, r"mov BYTE PTR \[.*\+0x263\],0x1")
    tail, wide = [pc for pc, op in f if "append_elements" in op]
    leave = next(pc for pc, op in f if pc > last and op.startswith("jb "))
    site = int(ops[leave].split()[1], 16)
    assert start < site < clear < tail < wide < last < leave < failure
    assert next(op for pc, op in f if pc >= site and op.startswith("j")).endswith(f" {failure:x}")
    d = {}

    def put(key, p):
        assert key not in d
        d[key] = summary(ops, p)

    # Through the first stop, then the two actual source classes
    # before loading a count. Skip growth helpers and every refusal.
    for _, p in ways(f, start, (site,)):
        put("start", p)
    for _, p in ways(f, site, (clear,)):
        if failure in p:
            continue
        assert any(ops[pc].endswith(",0xff") for pc in p)
        long = any(ops[pc].endswith("+0xb8]") for pc in p)
        # Reject the internal bounds error. This block sets the flag to
        # one, then tests the same register and must branch out.
        if long and any(re.fullmatch(r"mov [ac]l,0x1", ops[pc]) for pc in p):
            continue
        put("wide" if long else "short", p + (clear,))
    # The first append_elements finishes the common tail. Before the
    # backedge all alternatives commit one saved edge and one new ID.
    for _, p in ways(f, tail, (leave,), ("append_elements", "memcpy")):
        assert last in p
        code = [ops[k] for k in p]
        if wide in p:
            key = "long"
        elif any(op.endswith(",0x100") for op in code):
            key = "empty"
        elif any(op.endswith(",0x200") for op in code):
            key = "byte"
        else:
            key = "normal"
        assert ("memcpy" in " ".join(code)) == (key != "long")
        pair = [
            op for op in code if re.fullmatch(r"mov QWORD PTR \[.*\+0x(118|130)\],r[a-z0-9]+", op)
        ]
        assert len(pair) == 2 * int(key in ("long", "normal"))
        put(key, p + (leave,))
    expected = {"start", "wide", "short", "long", "normal"}
    assert set(d) == (expected if arm == REF else expected | {"empty", "byte"}), d.keys()
    return dict(
        anchors={
            n: f"{x:x}"
            for n, x in dict(
                start=start,
                site=site,
                clear=clear,
                tail=tail,
                wide=wide,
                last=last,
                leave=leave,
                failure=failure,
            ).items()
        },
        paths=d,
    )


def compare(split, old, new):
    p = get("f27/spill-" + split + ".json")["counts"]
    a = get("f29/expected-wikidata.json")["total"][split]["OmitPair"]["raw"]
    need = get("f29/omitpair-capture.json")["D"][split]["mix"]["counts"]
    assert p["edits"] == need["edits"]
    assert need["zero"] == a["alias_zero"] and need["byte"] == a["alias_byte"]
    # Charge all inspected Programs at full entry where the hot edge
    # would be taken. Each edit has one source and one final tag.
    import numpy as np
    from band_budget import original
    from spill_census import positions, records

    visits = []
    for layout in FLAGS:
        v = Counter()
        for t, r in records(split, layout):
            z = positions(t)
            original(t, z, r, split, layout, False)
            from lab import HOME

            index = r["open"]
            q = np.fromfile(HOME / f"mass-wikidata-{layout}/{index:04}.mass", dtype="<u4")
            pre = t.widths[q[2 + t.original :]] > 16
            post = t.widths[t.original :]
            assert len(pre) == len(post)
            v.update(
                wide=int(pre.sum()),
                short=int((~pre).sum()),
                empty=int((post == 0).sum()),
                byte=int((post == 1).sum()),
                normal=int(((post >= 2) & (post <= 16)).sum()),
                long=int((post > 16).sum()),
                start=int(len(pre) > 0),
            )
        visits.append(v)
    assert visits[0] == visits[1]
    x = visits[0]
    assert x["long"] == p["edits"] - p["holes"]
    assert x["short"] + x["wide"] == x["empty"] + x["byte"] + x["normal"] + x["long"] == p["edits"]
    assert x["empty"] == a["alias_zero"] and x["byte"] == a["alias_byte"]
    delta = {}
    for k, v in new.items():
        parent = old["normal" if k in ("byte", "empty") else k]
        assert len(parent["calls"]) == len(v["calls"])
        delta[k] = v["ops"] - parent["ops"]
    # One logical stop per row. The final-tag allowance has 3+2
    # phase and classification slots, plus 4+2 on an alias with
    # 11 removed. Compare before applying the 85% credit cap.
    need = {"start": 2, "wide": 1, "short": 1, "long": 5, "normal": 5, "empty": 0, "byte": 0}
    deficits = {k: max(0, d - need[k]) * x[k] for k, d in delta.items()}
    return dict(
        delta=delta,
        budget=need,
        counts=x,
        excess=deficits,
        debit=sum(deficits.values()),
        upper_bound=True,
        exclusions=[
            "Unchanged source hit loop and sort can lower differently",
            "Capacity growth paths outside recurring row bodies",
        ],
    )


if __name__ == "__main__":
    out = {}
    for l in FLAGS:
        q = {k: inspect(k, l) for k in (REF, "OmitPair")}
        print(
            l, {a: {k: p["ops"] for k, p in v["paths"].items()} for a, v in q.items()}, flush=True
        )
        for split in ("train", "held"):
            q[split] = compare(split, q[REF]["paths"], q["OmitPair"]["paths"])
            print(l, split, q[split]["delta"], q[split]["debit"], flush=True)
        out[l] = q
    (ROOT / "editor.json").write_text(json.dumps(out, sort_keys=True, indent=1) + "\n")
