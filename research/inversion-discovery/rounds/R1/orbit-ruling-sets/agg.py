"""aggregate r12.jsonl: per-family sums as fractions of m (visits) and n (bytes); fit vs held-out"""
import json, sys
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
fit, held = B.split()
rows = [json.loads(l) for l in open(sys.argv[1] if len(sys.argv) > 1 else "r12.jsonl")]
def tot(rs, f):
    return sum(f(r) for r in rs)
for name, rs in (("fit", [r for r in rows if r["id"] in fit]), ("held", [r for r in rows if r["id"] in held]), ("all", rows)):
    m = tot(rs, lambda r: r["m"]); n = tot(rs, lambda r: r["n"])
    tw = tot(rs, lambda r: r["twins"]); st = tot(rs, lambda r: r["strands"]); mb = tot(rs, lambda r: r["maximal_bands"])
    print(f"== {name}: blocks {[r['id'] for r in rs]}  n {n} m {m} twins {tw} ({tw/m:.3f} m) strands {st} ({st/m:.4f} m) "
          f"mean lambda {tw/st:.2f} maxbands {mb} twinsQ {tot(rs, lambda r: r['twinsQ'])/m:.3f} m lit {tot(rs, lambda r: r['visits_literal'])/m:.3f} long {tot(rs, lambda r: r['visits_long'])/m:.4f}")
    for t in ("1", "2", "4", "8", "16", "32", "64", "128"):
        c = tot(rs, lambda r: r["lambda_hist"][t]); ms = tot(rs, lambda r: r["lambda_mass_ge"][t])
        print(f"   strands lambda>={t:>3}: {c:7d} ({c/st:.3f})  mass {ms:8d} ({ms/tw:.3f} of twins, {ms/m:.3f} m)")
    print(f"   {'family':16s} {'S/m':>7s} {'segV':>6s} {'segB':>7s} {'cls/S':>6s} {'cpSeg/S':>7s} {'cpV/m':>6s} {'cpB/n':>6s} {'U/m':>6s} {'net/m':>7s} {'U/S':>6s} {'skLit/U':>7s} {'skLong/U':>8s} {'skB/n':>6s}")
    fams = rows[0]["fam"].keys()
    for f in fams:
        S = tot(rs, lambda r: r["fam"][f]["S"]); U = tot(rs, lambda r: r["fam"][f]["U"])
        segv = m / S; segb = n / S
        cls = tot(rs, lambda r: r["fam"][f]["classes"]); cps = tot(rs, lambda r: r["fam"][f]["copied_segs"])
        cpv = tot(rs, lambda r: r["fam"][f]["copied_visits"]); cpb = tot(rs, lambda r: r["fam"][f]["copied_bytes"])
        net = tot(rs, lambda r: r["fam"][f]["net_units"])
        sl = tot(rs, lambda r: r["fam"][f]["skip_literal"]); sg = tot(rs, lambda r: r["fam"][f]["skip_long"]); sb = tot(rs, lambda r: r["fam"][f]["skip_bytes"])
        print(f"   {f:16s} {S/m:7.4f} {segv:6.2f} {segb:7.1f} {cls/S:6.3f} {cps/S:7.3f} {cpv/m:6.3f} {cpb/n:6.3f} {U/m:6.3f} {net/m:7.3f} {U/S:6.2f} {sl/max(U,1):7.3f} {sg/max(U,1):8.3f} {sb/n:6.3f}")
    print("   selection (strand-start rulers chosen by a chase-free feature at the start; lcp is an ORACLE):")
    for feat in rows[0]["select"]:
        if feat == "lazy":
            continue
        thrs = [x["thr"] for x in rows[0]["select"][feat]]
        for thr in thrs:
            def g(r, k):
                for x in r["select"][feat]:
                    if x["thr"] == thr:
                        return x[k]
                return 0
            S = tot(rs, lambda r: g(r, "rulers")); U = tot(rs, lambda r: g(r, "U"))
            sl = tot(rs, lambda r: g(r, "skip_literal")); sg = tot(rs, lambda r: g(r, "skip_long")); sb = tot(rs, lambda r: g(r, "skip_bytes"))
            print(f"     {feat:10s} >= {thr:4d}: rulers {S/m:.4f} m  U {U/m:.3f} m  net {(U-S)/m:.3f} m  U/S {U/max(S,1):6.2f}  skip lit {sl/max(U,1):.3f} long {sg/max(U,1):.3f}  skipB/n {sb/n:.3f}")
    for L in rows[0]["select"]["lazy"]:
        c = tot(rs, lambda r: r["select"]["lazy"][L]["claims"]); U = tot(rs, lambda r: r["select"]["lazy"][L]["U"])
        print(f"     lazy claim after L={L:>2}: claims {c/m:.4f} m  U {U/m:.3f} m  U/claim {U/max(c,1):6.2f}")
