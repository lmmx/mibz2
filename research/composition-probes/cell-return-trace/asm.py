"""Inspect actual linked callees. Require common Skylake codegen and BM8."""

from pathlib import Path
import hashlib
import re
import sys


def check(file):
    data = file.with_suffix(".s").read_text().splitlines()
    print(file.name, hashlib.sha256(file.read_bytes()).hexdigest())
    fns = {}
    calls = []
    for row in data:
        h = re.match(r"^([0-9a-f]+) <(.*)>:$", row)
        if h:
            current = fns.setdefault(h[2], [])
        elif row.strip() and "\t" in row and fns:
            current.append(row.strip())
            if re.search(r"\bcall\s", row):
                calls.append(row.strip())

    def take(label):
        (name,) = [n for n in fns if n.endswith(label)]
        ref = [line for line in calls if line.endswith(label + ">")]
        assert ref, name
        body = "\n".join(fns[name])
        assert "%zmm" not in body
        print(name, len(fns[name]), "ymm", body.count("%ymm"))
        print(ref[0])
        return body

    take("Kernel>::induced_out_scratch_flat")
    bm = take("::eliminate_narrow_bm8_avx2")
    assert "%ymm" in bm
    print(next(x for x in bm.splitlines() if "%ymm" in x))
    lanes = any(n.endswith("::cells::lanes::trace::<false>") for n in fns)
    take("::cells::lanes::trace::<false>" if lanes else "::cells::trace::<false>")
    pair = any(n.endswith("::cells::inline::Chart>::compile") for n in fns)
    if pair:
        take("::cells::inline::Chart>::compile")
        chart = take("::cells::inline::Chart>::compile::{closure#0}")
    else:
        chart = take("::cells::Chart>::compile")
    assert "vpbroadcastq" in chart and "%ymm" in chart
    print(next(x for x in chart.splitlines() if "vpbroadcastq" in x))
    if lanes:
        walk = take("::cells::lanes::Schedule>::walk::<false>")
        take("::cells::lanes::Lane>::reassemble")
        take("::cells::lanes::Lane>::exit")
        rows = walk.splitlines()
        j = next(i for i, x in enumerate(rows) if "$0x31," in x)
        loads = [x for x in rows[j - 20 : j] if re.search(r"\bmov\s+\(.*?,8\)", x)]
        assert len(loads) == 4 and "$0x14," in walk
        print("\n".join(rows[rows.index(loads[0]) : j + 4]))
        return
    walk = take("::cells::trace::<false>::{closure#0}")
    assert "$0x14," in walk and "$0xfffff," in walk
    assert "$0x31," in walk
    rows = walk.splitlines()
    if pair:
        j = next(i for i, x in enumerate(rows) if "$0x3b," in x)
        snippet = "\n".join(rows[j - 11 : j + 7])
        assert "cmov" in snippet and "0x8(" in snippet
        print(snippet)
        return
    j = next(i for i, x in enumerate(rows) if re.search(r"\bmov\s+\(.*?,8\)", x))
    print("\n".join(rows[j : j + 13]))
    print(next(x for x in rows if "$0x31," in x))


if __name__ == "__main__":
    for m in ("default", "jcc32"):
        check(Path(sys.argv[1]) / m)
