"""identifier-core R2: structure counts that price the two-phase design D2, per class rule (analysis; tour = oracle order).

Rules: p1AA_id = thin & A[F] & A[L] (Pass-1 class bit per run);  rA_id = R & A[F] (F-bucket class: whole D-ranges of
the identifier-alphabet F buckets; no Pass-1 test; a band never crosses an F bucket because all its rows share the
first byte of their word).  All exclude p.  Stretch = maximal run of consecutive K visits (tour order); entry
predecessor z = the non-K visit before it; exit e = last K visit.
Unit spelled for z's patched visit: if z is literal, F[z] (= L[x]) is prepended to the stretch bytes (1 code);
otherwise z keeps its own code and the stretch follows (2 codes, one extra dispatch).
usage: d2counts.py IDS|s12|all OUT.json
"""
import sys, json, time
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np

S12 = [47, 120, 194, 85, 5, 41, 359, 367, 305, 321, 399, 387]
arg = sys.argv[1]
ids = S12 if arg == "s12" else (B.ids() if arg == "all" else [int(x) for x in arg.split(",")])
A = np.zeros(256, bool)
for ch in b"0123456789abcdefABCDEF$-": A[ch] = True
UB = [1, 17, 33, 65, 1 << 40]           # unit byte classes [1,16] [17,32] [33,64] [65,..)
SB = [1, 2, 4, 8, 16, 32, 64, 1 << 40]  # stretch visit classes

def add(d, k, v):
    if isinstance(v, list):
        d[k] = [a + b for a, b in zip(d.get(k, [0] * len(v)), v)]
    else:
        d[k] = d.get(k, 0) + v

tot = {"p1AA_id": {}, "rA_id": {}}
per_block = {"p1AA_id": [], "rA_id": []}
t0 = time.time()
for i in ids:
    b = B.load(i); n, p = b.n, b.p
    st, ln, by = b.runs(); w = np.repeat(ln, ln)
    R = b.open_retained(); m = int(R.sum())
    cnt = np.bincount(b.L, minlength=256); F = np.repeat(np.arange(256, dtype=np.uint8), cnt)
    notp = np.ones(n, bool); notp[p] = False
    tr, tt, tl = b.tour(R)
    bits = int(np.ceil(np.log2(m)))
    for name, K in (("p1AA_id", R & (w <= 16) & A[F] & A[b.L] & notp), ("rA_id", R & A[F] & notp)):
        kv = K[tr]
        assert not kv[0]
        d = np.diff(np.concatenate(([0], kv.astype(np.int8), [0])))
        s0 = np.flatnonzero(d == 1); s1 = np.flatnonzero(d == -1); sl = s1 - s0
        zlit = tl[s0 - 1] == 1                              # entry predecessor literal?
        csum = np.concatenate(([0], np.cumsum(np.where(kv, tl, 0))))
        sbytes = csum[s1] - csum[s0]                        # stretch bytes (K words incl. non-literal)
        ubytes = sbytes + zlit                              # unit bytes (prepend F[z] when z literal)
        nonlit = kv & (tl != 1)
        last = np.zeros(m, bool); last[s1 - 1] = True
        D_cls = K[np.flatnonzero(R)]                        # class sequence in D order
        alt = int((D_cls[1:] != D_cls[:-1]).sum())
        r = dict(m=m, K=int(kv.sum()), N=int((~kv).sum()), stretches=len(sl), zlit=int(zlit.sum()),
                 nonlit=int(nonlit.sum()), nonlit_exit=int((nonlit & last).sum()),
                 nonlit_long=int((nonlit & (tl > 16)).sum()), nonlit_bytes=int(tl[nonlit].sum()),
                 K_bytes=int(tl[kv].sum()), D_alternations=alt,
                 unit_c=[int(((ubytes >= a) & (ubytes < c)).sum()) for a, c in zip(UB[:-1], UB[1:])],
                 unit_b=[int(ubytes[(ubytes >= a) & (ubytes < c)].sum()) for a, c in zip(UB[:-1], UB[1:])],
                 str_c=[int(((sl >= a) & (sl < c)).sum()) for a, c in zip(SB[:-1], SB[1:])],
                 str_v=[int(sl[(sl >= a) & (sl < c)].sum()) for a, c in zip(SB[:-1], SB[1:])],
                 code_room=int(2 ** (32 - bits)))
        for k, v in r.items(): add(tot[name], k, v)
        per_block[name].append(dict(id=i, K_KiB=r["K"] * 4 / 1024, N_KiB=r["N"] * 4 / 1024, stretches=len(sl),
                                    code_room=r["code_room"], m=m))
out = {}
for name in tot:
    pb = per_block[name]
    kk = np.array([x["K_KiB"] for x in pb]); nn = np.array([x["N_KiB"] for x in pb]); ss = np.array([x["stretches"] for x in pb])
    room = np.array([x["code_room"] for x in pb])
    out[name] = dict(tot[name], K_KiB_mean=float(kk.mean()), K_KiB_max=float(kk.max()), K_over_256=int((kk > 256).sum()),
                     N_KiB_mean=float(nn.mean()), N_KiB_max=float(nn.max()), N_over_256=int((nn > 256).sum()),
                     stretches_per_block_median=float(np.median(ss)), stretches_per_block_max=int(ss.max()),
                     blocks_stretch_ids_over_half_code_room=int((ss > room // 2).sum()))
out["unit_classes"] = ["1-16 B", "17-32 B", "33-64 B", ">64 B"]
out["stretch_classes"] = [f"[{a},{c})" for a, c in zip(SB[:-1], SB[1:])]
json.dump(out, open(sys.argv[2], "w"), indent=1)
print(json.dumps(out, indent=1))
print(f"# {len(ids)} blocks {time.time() - t0:.1f} s", file=sys.stderr)
