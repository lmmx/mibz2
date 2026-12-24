"""Skip-wiring K=2, cheap realisable version (literal-streaks R1).
J(x) = psi_R^2(x) when y = psi_R(x) is skippable: y lies in a maximal L-run of width W0..16, y is a literal
visit (psi_R(y) = psi(y)), y != p, y not a lane anchor, and |W(x)| + 1 <= 16 (composite = W(x)+[F(y)] inline).
The wiring computes J for every such x (liveness is not known); the tour is the J-orbit from p.
Counts (oracle tour used only to simulate and to measure): dead rows, J rows, per-run events (w>=W0 thin
runs R with >= 1 skippable row, split by distinct x-word groups), distinct composite words per block,
code-space headroom, and an exactness replay of the J-orbit output against T.
usage: skipwire2.py W0 IDS [--replay]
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
    rows, t, lens = b.tour(mask)                     # tour order; rows[0] = p
    D = np.full(n, -1, np.int64); D[R] = np.arange(m)
    root = D[p]
    anc_D = (root + (np.arange(96) * m) // 96) % m
    anc = np.zeros(n, bool); anc[R[anc_D]] = True
    wrow = np.repeat(ln, ln); runid = np.repeat(np.arange(len(st)), ln)
    # successor in tour order (cyclic): visit j -> j+1
    nxt_len = np.roll(lens, -1)
    y_rows = np.roll(rows, -1)
    skp_y = (wrow[y_rows] >= W0) & (wrow[y_rows] <= LIMIT) & (y_rows != p) & ~anc[y_rows] & (nxt_len == 1) & (lens + 1 <= 16)
    # greedy J-orbit from p (visit index 0)
    sk = skp_y.tolist()
    i = 0; visits = 0; dead = 0
    out_ok = True
    jumps_from = []
    while i < m:
        visits += 1
        if i + 1 < m and sk[i]:      # x = visit i, y = visit i+1 skippable
            dead += 1; jumps_from.append(i); i += 2
        else:
            i += 1
    # exactness replay: J-orbit words concatenated == T (words are T slices by construction; check tiling)
    if replay:
        T = b.T; tt = t
        pos = 0; i = 0; ok = True
        js = set(jumps_from)
        while i < m:
            if i in js:
                wlen = lens[i] + 1; i2 = i + 2
            else:
                wlen = lens[i]; i2 = i + 1
            # word of the J-edge from visit i: T[t_i .. t_i + wlen); next visited time must be t_i + wlen
            nt = tt[i2] if i2 < m else n
            if tt[i] != pos or tt[i] + wlen != nt: ok = False; break
            pos = nt; i = i2
        out_ok = ok and pos == n
    # per-run events: thin runs (w>=W0) holding >= 1 skippable y; split by distinct predecessor word length
    yr = runid[y_rows[skp_y]]
    xl = lens[skp_y]
    ev = len(set(zip(yr.tolist(), xl.tolist())))
    runs_ev = len(np.unique(yr))
    # distinct composite words (content): W(x) ++ [F(y)] = T[t_x .. t_x + l_x + 1)
    T = b.T
    comp = set()
    xs = np.flatnonzero(skp_y)
    for j in xs.tolist():
        s0 = int(t[j]); comp.add(bytes(T[s0:s0 + int(lens[j]) + 1]) if s0 + lens[j] + 1 <= n else bytes(np.concatenate([T[s0:], T[:(s0 + lens[j] + 1) % n]])))
    bits = math.ceil(math.log2(m)); cap = 2 ** (31 - bits)
    base_codes = 256 + int(bc[b.id]["bands_short"]) + int(bc[b.id]["bands_long"])
    return dict(id=b.id, m=m, visits=visits, dead=dead, j_rows=int(skp_y.sum()), run_events=ev, runs_touched=runs_ev,
                comp_words=len(comp), comp_words_2B=sum(1 for c in comp if len(c) == 2), base_codes=base_codes, code_cap=cap,
                code_over=int(base_codes + len(comp) > cap), replay_ok=bool(out_ok) if replay else None,
                cand_runs=int(((ln >= W0) & (ln <= LIMIT)).sum()))

tot = collections.Counter(); worst = []
for i in ids:
    o = sim(B.load(i)); print(json.dumps(o), flush=True)
    for k, v in o.items():
        if isinstance(v, (int,)) and not isinstance(v, bool) and k != "id": tot[k] += v
    worst.append(((o["base_codes"] + o["comp_words"]) / o["code_cap"], o["id"]))
    if replay and not o["replay_ok"]: tot["replay_fail"] += 1
tot = dict(tot)
print("TOTAL", json.dumps(tot))
print("dead / m = %.4f ; j_rows / m = %.4f ; run_events = %d ; worst code use %s" % (tot["dead"] / tot["m"], tot["j_rows"] / tot["m"], tot["run_events"], sorted(worst)[-3:]))
