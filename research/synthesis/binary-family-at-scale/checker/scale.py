"""T17 wrapper: imports the journal scripts at docs/journal/2026-12-08-routing-and-spelling unmodified.
  python3 -I checker/scale.py partA  > data/partA.tsv
  python3 -I checker/scale.py partB  > data/partB.tsv
  python3 -I checker/scale.py verdict data/partB.tsv > data/verdict.txt"""
import collections, contextlib, io, math, os, random, statistics, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
J = os.path.normpath(os.path.join(HERE, "../../../../docs/journal/2026-12-08-routing-and-spelling"))
sys.path.insert(0, J)
with contextlib.redirect_stdout(io.StringIO()):
    import recompression_check as rc, observable_recompression_check as oc
    from binary_family_check import Lk, disjoint_rounds
    from rauzy_lane_packet_check import geometry
    from rauzy_pieces import pieces
    from connection_spectrum_check import structure

K = [2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 160, 200]
ARMS = ["T-neutral", "T-full", "H-c1", "H-stretch", "H-full", "I-c1", "I-stretch", "I-full"]

def partA():
    print("k\tn\tr\tr2-1\tz0\tspectrum_ok\tS\tU\trounds\tseconds")
    for k in list(range(1, 81)) + [100, 128, 160, 200]:
        col = Lk(k); n = len(col); t = time.time(); b = geometry(col)
        ok = bool(b) and len(b) == 2*k + 2 and n == (k+1)*(k+2)
        L = sorted((len(c) for c in structure(b)[3].values()), reverse=True)
        spec = L == list(range(2*k+1, 2, -2)) + [1]*(k+1)
        R, S, U = disjoint_rounds(dict(b)); dt = time.time() - t
        print(f"{k}\t{n}\t{len(b)}\t{pieces(col,2)-1}\t{L.count(1)}\t{ok and spec}\t{S}\t{U}\t{R}\t{dt:.2f}", flush=True)
        if dt > 300: break

def one(arm, col, perm, lab, seed):
    rng = random.Random(seed)
    if arm.startswith("T"):
        st = collections.Counter({"pair min removed fraction": 1.0, "block max d'/d": 0.0})
        o = rc.run(col, rng, arm == "T-neutral", st)
        D, R, pr, fb, prods, mu = o["D"], o["R"], st["pair rounds"], o["fallback"], o["cells"] + o["power"], o["nfrac"]
    else:
        mode = {"H": "height", "I": "itin"}[arm[0]]; pol = arm.split("-")[1]
        o = oc.run(perm, lab, mode, pol, rng)
        D, R, pr, fb, prods, mu = o["D"], o["R"], len(o["mu"]), o["fb"], o["prods"], o["mu"]
    d0 = D[0]
    return dict(R=R, block=R - pr, pair=pr, fb=fb, maxd=max(D)/d0, sumd=sum(D)/d0, prods=prods, d0=d0,
                minmu=min(mu) if mu else float("nan"))

def partB():
    cols = ["arm", "k", "n", "r2-1", "seed", "R", "block", "pair", "fb", "d0", "maxd/d0", "sumd/d0", "prods", "min_mu"]
    print("\t".join(cols))
    for k in K:
        col = Lk(k); perm, lab = oc.bwt_input(col)
        for arm in ARMS:
            for seed in range(8):
                o = one(arm, col, perm, lab, seed)
                print(f"{arm}\t{k}\t{len(col)}\t{3*k+1}\t{seed}\t{o['R']}\t{o['block']}\t{o['pair']}\t{o['fb']}\t{o['d0']}\t"
                      f"{o['maxd']:.3f}\t{o['sumd']:.2f}\t{o['prods']}\t{o['minmu']:.3f}", flush=True)

def fit(xs, ys):
    mx, my = statistics.fmean(xs), statistics.fmean(ys)
    b = sum((x-mx)*(y-my) for x, y in zip(xs, ys)) / sum((x-mx)**2 for x in xs); return my - b*mx, b

def verdict(path):
    rows = [l.rstrip("\n").split("\t") for l in open(path)][1:]
    by = collections.defaultdict(list)
    for r in rows: by[(r[0], int(r[1]))].append(r)
    print("arm\tk\tR med [min,max]\tpair med\tblock med\tprods med\tprods/(r2-1)\tmax d/d0 max\tsum d/d0 med\tmin mu min")
    summary = {}
    for arm in ARMS:
        med, mx = [], []
        for k in K:
            g = by[(arm, k)]; Rs = [int(r[5]) for r in g]
            m = statistics.median(Rs); med.append(m); mx.append(max(Rs))
            pm = statistics.median(int(r[12]) for r in g)
            print(f"{arm}\t{k}\t{m:g} [{min(Rs)},{max(Rs)}]\t{statistics.median(int(r[7]) for r in g):g}\t"
                  f"{statistics.median(int(r[6]) for r in g):g}\t{pm:g}\t{pm/(3*k+1):.2f}\t{max(float(r[10]) for r in g):.3f}\t"
                  f"{statistics.median(float(r[11]) for r in g):.2f}\t{min(float(r[13]) for r in g):.3f}")
        summary[arm] = (med, mx)
    print("\narm\tbeta(median)\tbeta(seed-max)\tR=a+b*log2k (a,b)\tmax/min of R/log2k on [16,200]\tverdict")
    for arm in ARMS:
        med, mx = summary[arm]; sel = [i for i, k in enumerate(K) if k >= 16]
        lk = [math.log(K[i]) for i in sel]
        _, beta = fit(lk, [math.log(med[i]) for i in sel]); _, betax = fit(lk, [math.log(mx[i]) for i in sel])
        a, b = fit([math.log2(K[i]) for i in sel], [med[i] for i in sel])
        ratio = [med[i]/math.log2(K[i]) for i in sel]; spread = max(ratio)/min(ratio)
        v = ("consistent with log k" if beta <= 0.25 and spread <= 2 else "polynomial" if beta >= 0.5 else "inconclusive at this range")
        if v == "consistent with log k" and betax >= 0.5: v += " (caveat: seed-max beta >= 0.5)"
        print(f"{arm}\t{beta:.3f}\t{betax:.3f}\t({a:.2f}, {b:.2f})\t{spread:.2f}\t{v}")

if __name__ == "__main__":
    {"partA": partA, "partB": partB}.get(sys.argv[1], lambda: verdict(sys.argv[2]))()
