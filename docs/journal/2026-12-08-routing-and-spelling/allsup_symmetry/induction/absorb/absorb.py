#!/usr/bin/env python3
"""Classify every rule record Open's induction writes (shipped Narrow path, `join`) by how it is
later used, from the join log written by joinlog.patch (one file per admitted block):
event [0, id, left, right, len] per nonempty join (len 9999 = saturated, i.e. long), and
[1, id, 0, 0, 0] per surviving node word read by the top traversal's dictionary coding.
Ids <= 256 are literal bytes and have no record. A short rule (len < 16) stores its bytes
inline, so a child used only by one short parent is read exactly once, when the parent is built."""

import collections, glob, struct, sys

INLINE = 16
tot = collections.Counter()
example = None
for f in sorted(glob.glob(f"{sys.argv[1]}/*.bin")):
    b = open(f, "rb").read()
    ev = [struct.unpack_from("<5I", b, i) for i in range(0, len(b), 20)]
    joins = [e for e in ev if e[0] == 0]
    roots = {e[1] for e in ev if e[0] == 1 and e[1] > 256}
    created = {e[1]: (e[2], e[3], e[4], k) for k, e in enumerate(joins)}
    uses = collections.defaultdict(list)
    for k, (_, i, l, r, ln) in enumerate(joins):
        for c in (l, r):
            if c > 256:
                uses[c].append((i, ln < INLINE, k))
    tot["rules"] += len(created)
    for c, (l, r, ln, k) in created.items():
        us = uses.get(c, [])
        if c in roots:
            tot["referenced by a band word"] += 1
        elif not us:
            tot["never used"] += 1
        elif len(us) > 1:
            tot["used more than once"] += 1
        elif not us[0][1]:
            tot["single use, long parent (child pointer kept)"] += 1
        elif us[0][2] == k + 1:
            tot["single use, short parent, next join (absorbable from birth)"] += 1
            example = example or (f.rsplit("/", 1)[1], c, created[c], us[0][0], created[us[0][0]])
        else:
            tot["single use, short parent, later (disappears later)"] += 1
            tot["_gap_joins"] += us[0][2] - k
for k, v in tot.items():
    print(f"{v:8d}  {k}")
print("example", example)
