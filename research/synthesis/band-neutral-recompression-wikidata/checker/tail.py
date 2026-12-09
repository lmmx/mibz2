"""Where the c1 rounds go: head collapse against a linear tail (descriptive, after the verdicts)."""
import json, statistics as st, sys
for f in sys.argv[1:]:
    B = [json.loads(l) for l in open(f)]
    first = lambda s, p: next((i for i, x in enumerate(s) if p(x)), len(s))
    hd = [first(b['D'], lambda x, b=b: x <= b['d0'] / 2) for b in B]
    hm = [first(b['M'], lambda x, b=b: x <= b['n'] / 2) for b in B]
    t10 = [first(b['D'], lambda x, b=b: x <= b['d0'] / 10) for b in B]
    share = [(b['R'] - i) / b['R'] for b, i in zip(B, t10)]
    slope = [(b['D'][i] - b['D'][-1]) / max(1, b['R'] - i) for b, i in zip(B, t10)]
    ups = sum(sum(b['D'][i + 1] > b['D'][i] for i in range(len(b['D']) - 1)) for b in B)
    Rr = [b['R'] / b['r'] for b in B]
    print(f"== {f.split('/')[-1]}")
    print(f" rounds to d <= d0/2 median/max {st.median(hd)}/{max(hd)}; to m <= n/2 {st.median(hm)}/{max(hm)}; to d <= d0/10 {st.median(t10)}/{max(t10)}")
    print(f" share of rounds after d <= d0/10 min/median {min(share):.3f}/{st.median(share):.3f}; bands removed per round there min/median/max {min(slope):.2f}/{st.median(slope):.2f}/{max(slope):.2f}")
    print(f" R/r min/median/max {min(Rr):.4f}/{st.median(Rr):.4f}/{max(Rr):.4f}; up-steps d_(t+1) > d_t in total {ups}")
    def corr(xs, ys):
        mx, my = st.mean(xs), st.mean(ys)
        return sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / (sum((x - mx) ** 2 for x in xs) * sum((y - my) ** 2 for y in ys)) ** 0.5
    R = [b['R'] for b in B]; rm = [b['R'] * b['median_mu'] for b in B]
    print(f" corr(R, r) {corr(R, [b['r'] for b in B]):.3f}; corr(R, 1/median mu) {corr(R, [1 / b['median_mu'] for b in B]):.3f}; R * median mu min/median/max {min(rm):.2f}/{st.median(rm):.2f}/{max(rm):.2f}")
