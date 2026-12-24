"""aggregate q2_sample10.txt; add the per-segment bound sum(max(0, s-1)) (s = visits wholly inside one
maximal copyable segment; one jump must replace them), and the 233-block gcd census for question 1."""
import ast, math, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
from q2_stretches import true_runs, cover, Q, LAMS

rows = [ast.literal_eval(l) for l in open("q2_sample10.txt") if l.startswith("{")]
keys = [k for k in rows[0] if k not in ("id", "qhist", "vin1_meanlen", "v_meanlen", "sec")]
tot = {k: sum(r[k] for r in rows) for k in keys}
tot["qhist"] = [sum(r["qhist"][j] for r in rows) for j in range(len(rows[0]["qhist"]))]
print("blocks", [r["id"] for r in rows])
print("totals", tot)
n, m = tot["n"], tot["m"]
print(f"stretch coverage {tot['stretch_B']/n:.4f} of T; copyable (lam=1) {tot['cop1_B']/n:.4f}; "
      f"lam>=8 {tot['cop8_B']/n:.5f}; lam>=16 {tot['cop16_B']/n:.6f}; lam>=32 {tot['cop32_B']/n:.7f}")
print(f"visits wholly inside: lam1 {tot['vin1']/m:.4f} of m ({tot['vin1']}), lam8 {tot['vin8']/m:.5f}, "
      f"lam16 {tot['vin16']/m:.6f}, lam32 {tot['vin32']/m:.7f}; LZ<=512 >=16B (context) {tot['vinlz16']/m:.4f}")
print(f"copyable rows thick (already strip-contracted) {tot['cop1_rows_thick']/tot['cop1_B']:.3f}, thin {tot['cop1_rows_thin']/tot['cop1_B']:.3f}")
print(f"run-space signature: unit translation {tot['sig_unit']}/{tot['cop1_B']} = {tot['sig_unit']/tot['cop1_B']:.6f}; "
      f"same L-run {tot['sig_samerun']/tot['cop1_B']:.3f}; constant delta along phase chain {tot['sig_const']}/{tot['sig_const_pairs']}; "
      f"visits inside with unit signature {tot['vin1_unit']}/{tot['vin1']}")
print("period histogram of copyable bytes (q<=1,2,4,8,16,32,64,128,256,512):", tot["qhist"])
print("long-period tail (q>512, adjacent-row detector) bytes:", tot["long_tail_B"])

# per-segment bound: one jump replaces s visits -> removable <= sum(max(0, s-1)) over maximal segments
seg_bound = {lam: 0 for lam in LAMS}
for r in rows:
    b = B.load(r["id"]); T = b.T; nn = b.n
    rw, tm, ln = b.tour(b.open_retained())
    dst = {lam: ([], []) for lam in LAMS}
    for q in range(1, Q + 1):
        st, l = true_runs(T[:-q] == T[q:])
        k = l >= q
        st, l = st[k], l[k]
        for lam in LAMS:
            kk = l >= lam
            dst[lam][0].append(st[kk] + q); dst[lam][1].append(st[kk] + q + l[kk])
    for lam in LAMS:
        c = cover(nn, np.concatenate(dst[lam][0]), np.concatenate(dst[lam][1]))
        P = np.concatenate(([0], np.cumsum(c)))
        full = (P[tm + ln] - P[tm]) == ln
        # maximal segments of c: label positions, visits inside share the label of their start
        e = np.concatenate(([0], c.view(np.int8), [0])); d = np.diff(e)
        sst = np.flatnonzero(d == 1)
        lab = np.searchsorted(sst, tm[full], side="right") - 1
        s = np.bincount(lab, minlength=len(sst))
        seg_bound[lam] += int(np.maximum(s - 1, 0).sum())
print("per-segment removable bound sum(max(0,s-1)):", seg_bound, "of m", m)

# question-1 census on all 233 blocks: gcd of maximal run widths, records read until gcd == 1
gs, reads = [], []
for i in B.ids():
    L = np.fromfile(B.DATA / f"b{i:03d}.L", np.uint8)
    head = np.ones(len(L), bool); head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head); w = np.diff(np.append(st, len(L)))
    g, k = 0, 0
    for k, x in enumerate(w[:10000]):
        g = math.gcd(g, int(x))
        if g == 1:
            break
    gs.append(g); reads.append(k + 1)
print("233-block census: blocks with gcd > 1:", sum(g > 1 for g in gs),
      "; maximal runs read until gcd == 1: max", max(reads), "mean", round(sum(reads) / len(reads), 2))
