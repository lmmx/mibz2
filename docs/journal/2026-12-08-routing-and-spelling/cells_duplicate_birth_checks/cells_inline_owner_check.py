"""Share all inline spellings, keep long joins fresh, replay the original writer."""

import argparse
from pathlib import Path
from canonical_owner_scan_check import quotient, owner_scan
from w16_proxy_overlay_check import rle1


def check(path):
    t = rle1(Path(path).read_bytes()[:200000])
    rules, sizes, arena, start = quotient(t, False)
    named_rules = [tuple(x if isinstance(x, int) else arena[x] for x in ab) for ab in rules]
    named_arena = {v: v for v in arena.values()}
    new = (named_rules, sizes, named_arena, start)
    baseline = owner_scan(t, (rules, sizes, arena, start), old=True)
    result = owner_scan(t, new, old=True)
    assert result == baseline and result[0]
    print(
        path,
        "original owner scan correct, unchanged retained rules / commands",
        len(rules),
        result[1],
    )


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("paths", nargs="+")
    for p in ap.parse_args().paths:
        check(p)
