#!/usr/bin/env python3
"""Per-window content features of decoded windows: \\u escapes, hex-digit share, label/language keys."""
import bz2, re, sys
for spec in sys.argv[1:]:
    name, path, *lim = spec.split("=")
    d = bz2.BZ2Decompressor()
    raw = open(path, "rb").read()
    out = []
    data = raw
    while data:
        d = bz2.BZ2Decompressor()
        out.append(d.decompress(data))
        data = d.unused_data
    t = b"".join(out)
    if lim:
        t = t[: int(lim[0])]
    n = len(t)
    esc = t.count(b"\\u")
    lang = len(re.findall(rb'"language":"', t))
    site = len(re.findall(rb'"site":"', t))
    ents = len(re.findall(rb'\{"type":"item","id":"Q', t))
    print(f"{name}\t{n}\tesc_per_kb {1000*esc/n:.2f}\tesc_bytes {6*esc/n:.3f}\tlang_per_kb {1000*lang/n:.2f}\tsite_per_kb {1000*site/n:.3f}\tentities_per_MB {1e6*ents/n:.1f}")
