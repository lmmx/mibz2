"""Reconcile check: on TRAIN x1 blocks, is the p_extra word (the text's last chunk, ending at L[p] != ',') a strict
prefix of some ','-terminated word of the same block (the checkpoint's CE3 shape on real data)? Oracle T used for
counting only."""
import sys
sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
import blocks as B
ids = [int(x) for x in sys.argv[1:]]
tot = hits = 0
for i in ids:
    assert i < 117
    b = B.load(i, "x1"); T = b.T.tobytes(); L = b.L
    if L[b.p] == 44:
        print(f"ord {i}: L[p] is ',' (no p_extra)"); continue
    last = T[T.rfind(b",") + 1:]          # word ending at L[p] = T[n-1]
    words = set(T[:T.rfind(b",") + 1].split(b","))
    pref = [w for w in words if len(w) + 1 > len(last) and (w + b",").startswith(last)]
    tot += 1; hits += bool(pref)
    print(f"ord {i}: p_extra word {last[:40]!r} (len {len(last)}): strict prefix of {len(pref)} distinct ','-words, e.g. {sorted(pref, key=len)[:2]!r}")
print(f"p_extra strict-prefix blocks: {hits}/{tot}")
