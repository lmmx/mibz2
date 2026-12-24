"""Skip-wiring with K-1 sequential composition rounds (literal-streaks R1), K in {2,3}.
Round 1 (= skipwire3 pre-pass): for every literal row y of a thin run with W0 <= w <= 16 (y != p, not an
anchor; 'skippable'), J1[I(y)] = code(L(y),F(y)) | D(psi y), reading Q at the monotone index y - TI(y).
Round 2 (K=3): for every skippable y, z = psi(y) has I(z) = y - TI(y) (same monotone index), so
J2[I(y)] = code(L(y),F(y),F(z)) | dest(J1[I(z)]) when J1[I(z)] is valid (z skippable) -- a forward read
sweep of J1 plus per-byte stream writes, no random gather.  Wiring of a literal row x reads Q, J1 (and J2) at
tau(x) and keeps the longest valid jump.  The walk from p absorbs up to K-1 consecutive skippable visits after
a literal visit.  Composite codes are needed for every written entry, so they are counted over skippable y.
Oracle sa/T only to simulate and replay.
usage: skipwire4.py K W0 IDS [--replay]"""
import sys, json, collections, math, csv
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np
K = int(sys.argv[1]); W0 = int(sys.argv[2]); arg = sys.argv[3]; replay = "--replay" in sys.argv
ids = B.ids() if arg == "all" else [int(x) for x in arg.split(",")]
bc = {int(r["block"]): r for r in csv.DictReader(open("/home/user/mibz2/research/cost-map/results/block-costs.tsv"), delimiter="\t")}

def sim(b):
    n, p = b.n, b.p
    st, ln, by = b.runs()
    mask = b.open_retained(); R = np.flatnonzero(mask); m = len(R)
    rows, t, lens = b.tour(mask)
    D = np.full(n, -1, np.int64); D[R] = np.arange(m)
    anc = np.zeros(n, bool); anc[R[(D[p] + (np.arange(96) * m) // 96) % m]] = True
    wrow = np.repeat(ln, ln); psi = b.psi()
    skp = (wrow >= W0) & (wrow <= 16) & mask[psi] & (np.arange(n) != p) & ~anc
    T = b.T; sa = b.sa
    Lb = np.empty(n, np.int64); Lb[:] = np.repeat(by, ln)
    Fb = T[sa]
    pre_rows = int(skp.sum())
    pre_runs = int(len(np.unique(np.repeat(np.arange(len(st)), ln)[skp])))
    # entries written: J1 at every skippable y; J2 at skippable y whose successor psi(y) is skippable
    j2_written = skp & skp[np.where(skp, psi, 0)]
    c2 = np.unique(Lb[skp] * 256 + Fb[skp]).size
    c3 = np.unique((Lb[j2_written] * 256 + Fb[j2_written]) * 256 + Fb[psi[j2_written]]).size if K >= 3 else 0
    y = np.roll(rows, -1); y2 = np.roll(rows, -2)
    xlit = lens == 1
    s1 = (xlit & skp[y]).tolist(); s2 = (skp[y] & skp[y2]).tolist()
    i = 0; visits = 0; dead1 = dead2 = 0; jumps = []
    while i < m:
        visits += 1
        if i + 1 < m and s1[i]:
            if K >= 3 and i + 2 < m and s2[i]:
                jumps.append((i, 2)); dead2 += 1; i += 3
            else:
                jumps.append((i, 1)); dead1 += 1; i += 2
        else:
            i += 1
    dead = dead1 + 2 * dead2
    ok = None
    if replay:
        ab = np.zeros(m, np.int64)
        for j, k in jumps: ab[j] = k
        pos = 0; i = 0; ok = True
        while i < m:
            k = ab[i]; wl = int(lens[i:i + 1 + k].sum()); i2 = i + 1 + k
            nt = t[i2] if i2 < m else n
            if t[i] != pos or t[i] + wl != nt: ok = False; break
            pos = nt; i = i2
        ok = ok and pos == n
    j_rows = int(np.sum(s1)); j2_rows = int(np.sum(np.array(s1) & np.array(s2))) if K >= 3 else 0
    bits = math.ceil(math.log2(m)); cap = 2 ** (31 - bits)
    base = 256 + int(bc[b.id]["bands_short"]) + int(bc[b.id]["bands_long"])
    return dict(id=b.id, m=m, visits=visits, dead=dead, dead1=dead1, dead2=dead2, j_rows=j_rows, j2_rows=j2_rows,
                pre_runs=pre_runs, pre_rows=pre_rows, j2_written=int(j2_written.sum()), comp2=int(c2), comp3=int(c3),
                code_over=int(base + c2 + c3 > cap), code_use=round((base + c2 + c3) / cap, 3), replay_ok=ok)

tot = collections.Counter(); fails = 0; worst = 0
for i in ids:
    o = sim(B.load(i)); print(json.dumps(o), flush=True)
    for k, v in o.items():
        if isinstance(v, int) and not isinstance(v, bool) and k != "id": tot[k] += v
    if replay and not o["replay_ok"]: fails += 1
    worst = max(worst, o["code_use"])
tot = dict(tot); tot["replay_fail"] = fails if replay else None; tot["worst_code_use"] = worst
print("TOTAL", json.dumps(tot))
print("dead / m = %.4f" % (tot["dead"] / tot["m"]))
