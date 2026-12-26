"""Frontier envelope, exchange rates and per-block class choice (x1 ms; price.py model).

usage: python3 envelope.py out/train-even.jsonl out/train-odd.jsonl
  1. net(c) for every family on a c grid; the envelope (best family at each c) and where it crosses the bar
  2. exchange rate vs SPI(','): dB/dE (ns of budget lost per chargeable forward event removed)
  3. per-block ORACLE choice among the single/multi-byte separator classes (sep:*): net(c) and its crossing
"""
import json
import sys
from collections import defaultdict

sys.path.insert(0, __file__.rsplit("/", 1)[0])
import price as PR  # noqa: E402

GRID = [round(0.25 * i, 2) for i in range(1, 17)]


def main(paths):
    fam, blocks = PR.load(paths)
    op = fam["open"]; nb = len(blocks["open"]); m_tr = op["V"]; scale = PR.M_X1 / m_tr
    kb = PR.OPEN_BANDS_X1 / (op["p_G"] * scale)
    res = {name: PR.price_family(name, F, scale, nb, kb, m_tr) for name, F in fam.items() if len(blocks[name]) == nb}
    print(f"== 1. net(c), central, x1 ms (bar {PR.BAR}); blocks {nb}")
    names = sorted(res, key=lambda k: -res[k]["c_allin"])
    print("c     " + " ".join(f"{n[:11]:>11s}" for n in names[:12]))
    env = []
    for c in GRID:
        nets = {n: res[n]["B"][0] + PR.BAR - res[n]["E_ch_x1"] * c for n in res}
        best = max((n for n in nets if n != "open"), key=lambda n: nets[n])
        env.append((c, best, nets[best], nets["open"]))
        print(f"{c:4.2f} " + " ".join(f"{nets[n]:11.2f}" for n in names[:12]) + f"   envelope(excl open) {best} {nets[best]:.2f}")
    cross = [e for e in env if e[2] >= PR.BAR]
    print("envelope (excluding the Open/P8 control) >= bar up to c =", cross[-1][0] if cross else None)
    print("\n== 2. exchange rate vs sep:, (ns of budget lost per chargeable event removed; >0 = hybrid pays)")
    s = res["sep:,"]
    for n in names:
        r = res[n]
        dE = s["E_ch_x1"] - r["E_ch_x1"]; dB = s["B"][0] - r["B"][0]
        if abs(dE) > 0.05:
            print(f"  {n:40s} dV/m {r['V_m'] - s['V_m']:+7.3f}  dE {-dE:+7.2f} M  dB {-dB:+8.2f}  rate {dB / dE:+7.2f} ns/event")
    print("\n== 3. per-block oracle choice among sep:* classes")
    rows = [json.loads(l) for p in paths for l in open(p) if l.strip()]
    byblk = defaultdict(dict)
    for r in rows:
        byblk[r["id"]][r["fam"]] = r
    seps = [n for n in res if n.startswith("sep:")]
    picks = defaultdict(lambda: defaultdict(int))
    for c in GRID:
        tot = 0.0
        for bid, fams in byblk.items():
            best = None
            for n in seps:
                F = {k: v for k, v in fams[n].items() if isinstance(v, (int, float))}
                q = PR.price_family(n, F, scale, 1, kb, m_tr)
                cost = q["consumer"][0] + q["fixed"][0] - 8.6 + q["E_ch_x1"] * c
                if best is None or cost < best[0]:
                    best = (cost, n)
            tot += best[0]; picks[c][best[1]] += 1
        net = PR.REMOVED[0] - 8.6 - tot
        top = sorted(picks[c].items(), key=lambda t: -t[1])[:4]
        print(f"  c {c:4.2f}  oracle per-block net {net:7.2f}   best single {max((res[n]['B'][0] + PR.BAR - res[n]['E_ch_x1'] * c) for n in seps):7.2f}   picks {top}")


if __name__ == "__main__":
    main(sys.argv[1:])
