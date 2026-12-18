"""Census of the Program tape over every recorded Open walk.

Program tape census over every recorded Open walk: tape entries (codes the chase visits, one a
dependent load) per output byte, and the dictionary the tape indexes (inline 16-byte slots,
widths, long-word spelling).
"""

import os, re, sys
import numpy as np

sys.path.insert(0, os.path.dirname(__file__))
from dstl import read

print(
    "block\tn\tm\tentries\tentries_per_byte\tbytes_per_entry\tdict_words\tdict_long_bytes\tlong_stores\tinline_stores"
)
for name in sorted(os.listdir(sys.argv[1]), key=lambda s: int(s[5:-5])):
    h, r = read(os.path.join(sys.argv[1], name))
    meta = " ".join(h["meta"])
    n = int(re.search(r" n (\d+)", meta).group(1))
    m = int(re.search(r" m (\d+)", meta).group(1))
    st = {v: k for k, v in h["stages"].items()}
    lb, ln = h["regions"]["links"]
    chase = (
        (r["stage"] == st["chase"]) & (r["kind"] == 0) & (r["addr"] >= lb) & (r["addr"] < lb + ln)
    )
    e = int(chase.sum())
    ob, on = h["regions"]["out"]
    longst = int(((r["stage"] == st["long"]) & (r["kind"] == 1)).sum())
    inl = int(
        (
            (r["stage"] == st["spell"])
            & (r["kind"] == 1)
            & (r["addr"] >= ob)
            & (r["addr"] < ob + on)
        ).sum()
    )
    print(
        f"{name[5:-5]}\t{n}\t{m}\t{e}\t{e / n:.4f}\t{n / e:.2f}\t{h['regions']['widths'][1]}\t{h['regions']['long'][1]}\t{longst}\t{inl}"
    )
