"""Aggregate spread-*.jsonl: totals over the 12 blocks per checkpoint fraction, ratios to m / r."""
import json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B

def load(mode):
    return [json.loads(l) for l in open(f"spread-{mode}.jsonl")]

def ref_counts(ids):
    tot = dict(n=0, m=0, r=0)
    for i in ids:
        b = B.load(i)
        st, ln, _ = b.runs()
        tot["n"] += b.n; tot["r"] += len(st); tot["m"] += int(b.open_retained().sum())
    return tot

if __name__ == "__main__":
    out = {}
    for mode in sys.argv[1:] or ["pir", "pii", "psi"]:
        rows = load(mode)
        ids = [d["block"] for d in rows]
        ref = ref_counts(ids)
        ncp = len(rows[0]["checkpoints"])
        allok = all(c["ok"] for d in rows for c in d["checkpoints"])
        P0 = sum(d["P0"] for d in rows)
        print(f"== {mode}: blocks {ids}; n {ref['n']} m {ref['m']} r {ref['r']} P0 {P0} (P0/m {P0/ref['m']:.4f}, P0/r {P0/ref['r']:.4f}); all bytes verified: {allok}")
        bm = sum(d['batch_mean'] * 1 for d in rows) / len(rows)
        print(f"   mean Zorich batch length (per-block mean of means): {bm:.3f}")
        hdr = "cp K_label W pieces steps zorich equal botW topW rules depth opens termleaves termlong termbytes reps repbytes rep<=16 rep17-64 rep>64 repfar(>256K) maxstack"
        print("   " + hdr)
        res = []
        for k in range(ncp):
            cps = [d["checkpoints"][k] for d in rows]
            t = lambda key: sum(c[key] for c in cps)
            rep = [c["rep"] for c in cps]
            reps = sum(r_.get("n", 0) for r_ in rep)
            repbytes = sum(r_.get("bytes", 0) for r_ in rep)
            def lc(lo_keys):
                return sum(r_["len_classes"][kk][0] for r_ in rep if r_.get("n") for kk in lo_keys)
            r16 = lc(["1-16"]); r64 = lc(["17-32", "33-64"]); rbig = lc(["65-256", "257-4096", "4097-inf"])
            far = sum(r_["dist_classes"]["256K-infK"] for r_ in rep if r_.get("n"))
            mid = sum(r_["dist_classes"]["32K-256K"] for r_ in rep if r_.get("n"))
            near = sum(r_["dist_classes"]["0K-32K"] for r_ in rep if r_.get("n"))
            row = dict(K=t("K"), W=t("W"), pieces=t("pieces"), steps=t("steps"), zorich=t("zorich"), equal=t("equal"),
                       bot=t("bot_wins"), top=t("top_wins"), rules=t("rules"), depth=max(c["depth_max"] for c in cps),
                       opens=t("opens"), term=t("term_leaves"), termlong=t("term_long"), termbytes=t("term_bytes"),
                       reps=reps, repbytes=repbytes, r16=r16, r64=r64, rbig=rbig, far=far, mid=mid, near=near,
                       maxstack=max(c["maxstack"] for c in cps))
            res.append(row)
            print("   " + " ".join(str(x) for x in [k, f"W/m={row['W']/ref['m']:.4f}", row['W'], row['pieces'], row['steps'], row['zorich'], row['equal'], row['bot'], row['top'], row['rules'], row['depth'], row['opens'], row['term'], row['termlong'], row['termbytes'], row['reps'], row['repbytes'], r16, r64, rbig, far, row['maxstack']]))
        print("   ratios: steps/m, steps/r, steps/(m-W), equal/steps, zorich/steps, (opens+term+reps)/m, reps/m, repbytes/n")
        for k, row in enumerate(res):
            print("   ", k, f"{row['steps']/ref['m']:.4f} {row['steps']/ref['r']:.4f} {row['steps']/max(1,(ref['m'] if mode!='psi' else ref['n'])-row['W']):.4f} {row['equal']/row['steps']:.3f} {row['zorich']/row['steps']:.3f} {(row['opens']+row['term']+row['reps'])/ref['m']:.4f} {row['reps']/ref['m']:.4f} {row['repbytes']/ref['n']:.4f}")
        out[mode] = dict(ref=ref, P0=P0, checkpoints=res, ids=ids)
    json.dump(out, open("spread-agg.json", "w"), indent=1)
