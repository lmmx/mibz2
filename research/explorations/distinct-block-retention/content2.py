#!/usr/bin/env python3
"""Byte shares of content classes in decoded windows: random hex ids (40-hex hashes, GUIDs),
\\uXXXX escapes, numerals, and the rest."""
import bz2, re, sys
HASH = re.compile(rb'[0-9a-f]{40}')
GUID = re.compile(rb'[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}')
ESC = re.compile(rb'\\u[0-9a-fA-F]{4}')
NUM = re.compile(rb'[0-9][0-9.]*')
def dec(path, lim):
    data, out = open(path, "rb").read(), []
    while data:
        d = bz2.BZ2Decompressor(); out.append(d.decompress(data)); data = d.unused_data
    t = b"".join(out)
    return t[:lim] if lim else t
print("window\tbytes\thash40\tguid\tesc\tnum\trandom_id_share")
for spec in sys.argv[1:]:
    name, path, *lim = spec.split("=")
    t = dec(path, int(lim[0]) if lim else 0)
    n = len(t)
    h = 40 * len(HASH.findall(t)); g = 36 * len(GUID.findall(t)); e = 6 * len(ESC.findall(t))
    nm = sum(len(x) for x in NUM.findall(t))
    print(f"{name}\t{n}\t{h/n:.4f}\t{g/n:.4f}\t{e/n:.4f}\t{nm/n:.4f}\t{(h+g)/n:.4f}")
