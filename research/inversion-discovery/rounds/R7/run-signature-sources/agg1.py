import json, sys, collections
wc = [json.loads(l) for l in open("wincount8.jsonl")]
gr = [json.loads(l) for l in open("greedy8.jsonl")]
fit = {11, 43, 93, 118}
def agg(rows, sel):
    s = collections.defaultdict(lambda: collections.Counter())
    for d in rows:
        if not sel(d["block"]): continue
        for k, v in d.items():
            if isinstance(v, (int, float)) and k not in ("block", "W"): s[d["W"]][k] += v
            if isinstance(v, list) and k.startswith("k_hist") and k != "k_hist_edges":
                for q, x in enumerate(v): s[d["W"]][f"{k}_{q}"] += x
            if isinstance(v, dict):
                for kk, vv in v.items(): s[d["W"]][f"{k}.{kk}"] += vv
    return s
for name, sel in [("all8", lambda b: True), ("fit4", lambda b: b in fit), ("held4", lambda b: b not in fit)]:
    a = agg(wc, sel); g = agg(gr, sel)
    print(f"== {name} ==")
    for W in sorted(a):
        x = a[W]; y = g[W]
        m = x["m"]
        d1 = x["k_hist_ret_0"]
        ge2 = x["cert_ret"] - d1
        print(f"W={W}: n={x['n']} r={x['r']} m={m} classes/windows={x['classes']/x['windows']:.4f} B_win={x['B_windows']} (mtf-key {x['B_windows_mtf']})"
              f" cov_ret/m={x['cov_ret']/m:.4f} cert_ret/m={x['cert_ret']/m:.4f} depth1-only share={d1/max(x['cert_ret'],1):.3f}"
              f" depth>=2 ret/m={ge2/m:.4f} depth>=16 ret/m={sum(x[f'k_hist_ret_{q}'] for q in range(4,9))/m:.4f}"
              f" | greedy free skip/m={y['free.skipped']/m:.4f} copies={y['free.copies']} visits/copy={y['free.skipped']/max(y['free.copies'],1):.2f}"
              f" strict skip/m={y['strict.skipped']/m:.4f}")
