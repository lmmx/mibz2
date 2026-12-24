"""Skip-wiring K=2 with a sequential J_side pre-pass (literal-streaks R1). Design:
 pre-pass over thin runs R (W0 <= w <= 16) in ROW order: y in R is 'literal' iff psi(y) is retained, i.e. the
 F-row y is outside every strip image; then I(psi y) = y - TI(y) (TI = strip-image width before y; merge with
 strips in F order), monotone in y, so Q[I(psi y)] is a monotone sweep of Q; write J_side[I(y)] =
 code[L(R)][F(R)] | Q[I(psi y)] (per-byte streams, aligned with Q). Wiring of bucket a reads Q_a and J_side in
 lockstep: a literal-band row x whose successor y = Q_a[k] has a valid J_side[k] gets link J_side[k].
 Skippable y: literal, W0 <= w(run) <= 16, y != p, y not a lane anchor; x must be literal (code = byte).
 Counts: dead rows of the greedy J-orbit from p, J rows (literal x with skippable y), pre-pass runs and rows,
 distinct (a,b) composites; oracle sa/T only to simulate and replay (tiling check of the J-tour words).
usage: skipwire3.py W0 IDS [--replay]
"""
import sys, json, collections, math, csv
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np
W0 = int(sys.argv[1]); arg = sys.argv[2]; replay = "--replay" in sys.argv
ids = B.ids() if arg == "all" else (B.split()[0] if arg == "fit" else (B.split()[1] if arg == "held" else [int(x) for x in arg.split(",")]))
LIMIT = 16
bc = {int(r["block"]): r for r in csv.DictReader(open("/home/user/mibz2/research/cost-map/results/block-costs.tsv"), delimiter="\t")}

def sim(b):
    n, p = b.n, b.p
    st, ln, by = b.runs()
    mask = b.open_retained(); R = np.flatnonzero(mask); m = len(R)
    rows, t, lens = b.tour(mask)
    D = np.full(n, -1, np.int64); D[R] = np.arange(m)
    anc = np.zeros(n, bool); anc[R[(D[p] + (np.arange(96) * m) // 96) % m]] = True
    wrow = np.repeat(ln, ln)
    psi = b.psi()
    lit_row = mask[psi]                        # F-row y has psi(y) retained  (= y literal if y retained)
    cand_row = (wrow >= W0) & (wrow <= LIMIT)  # rows of candidate thin runs (all retained)
    skippable = cand_row & lit_row & (np.arange(n) != p) & ~anc
    # pre-pass work: candidate runs with >= 1 literal row, and their literal rows (J_side writes)
    runid = np.repeat(np.arange(len(st)), ln)
    pre_rows = int((cand_row & lit_row).sum())
    pre_runs = int(len(np.unique(runid[cand_row & lit_row])))
    cand_runs = int(((ln >= W0) & (ln <= LIMIT)).sum())
    # tour-order flags
    y = np.roll(rows, -1)
    xlit = lens == 1
    sk = (xlit & skippable[y]).tolist()
    i = 0; visits = 0; jumps = []
    while i < m:
        visits += 1
        if i + 1 < m and sk[i]:
            jumps.append(i); i += 2
        else:
            i += 1
    dead = len(jumps)
    ok = None
    if replay:
        js = np.zeros(m, bool); js[np.array(jumps, np.int64)] = True
        pos = 0; i = 0; ok = True
        while i < m:
            wl = lens[i] + (lens[i + 1] if js[i] else 0); i2 = i + (2 if js[i] else 1)
            nt = t[i2] if i2 < m else n
            if t[i] != pos or t[i] + wl != nt: ok = False; break
            pos = nt; i = i2
        ok = ok and pos == n
    # composites (a, b): a = F(x) = L(y), b = F(y)
    T = b.T
    jx = np.flatnonzero(np.array(sk))
    comp = set(zip(T[t[jx]].tolist(), T[(t[jx] + 1) % n].tolist()))
    bits = math.ceil(math.log2(m)); cap = 2 ** (31 - bits)
    base = 256 + int(bc[b.id]["bands_short"]) + int(bc[b.id]["bands_long"])
    return dict(id=b.id, m=m, visits=visits, dead=dead, j_rows=int(np.sum(sk)), pre_runs=pre_runs, pre_rows=pre_rows,
                cand_runs=cand_runs, comp_words=len(comp), code_over=int(base + len(comp) > cap),
                code_use=round((base + len(comp)) / cap, 3), replay_ok=ok)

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
