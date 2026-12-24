import json, sys, random, statistics as st

rows = json.load(open(sys.argv[1]))
random.seed(42)


def sel(a, e, T):
    return [x for x in rows if x["arm"] == a and x["env"] == e and x["T"] == T]


def boot(fn, b, h, n=4000):
    v = []
    for _ in range(n):
        try:
            v.append(fn(random.choices(b, k=len(b)), random.choices(h, k=len(h))))
        except ZeroDivisionError:
            pass
    v.sort()
    return fn(b, h), v[int(0.025 * len(v))], v[int(0.975 * len(v))]


for T in (4, 8):
    for e in ("default", "thr4M"):
        b, h = sel("base", e, T), sel("head", e, T)
        med = lambda xs, k: st.median(x[k] for x in xs)
        print(
            f"T={T} {e:7s} "
            + "  ".join(
                f"{k} {med(b, k):.4g}->{med(h, k):.4g}"
                for k in ("wall", "cpu", "sys", "nvcsw", "tlb", "minflt")
            )
        )
        wr = boot(lambda B, H: med(H, "wall") / med(B, "wall"), b, h)
        dt = boot(lambda B, H: med(H, "tlb") - med(B, "tlb"), b, h)
        dw = boot(lambda B, H: (med(H, "wall") - med(B, "wall")) * 1e3, b, h)
        print(
            f"   wall ratio {wr[0]:.3f} [{wr[1]:.3f},{wr[2]:.3f}]  dwall ms {dw[0]:.2f} [{dw[1]:.2f},{dw[2]:.2f}]  dTLB {dt[0]:.0f} [{dt[1]:.0f},{dt[2]:.0f}]"
        )
        if e == "default":
            c = boot(
                lambda B, H: (med(H, "wall") - med(B, "wall"))
                / (med(H, "tlb") - med(B, "tlb"))
                * 1e6,
                b,
                h,
            )
            print(f"   c us/shootdown {c[0]:.1f} [{c[1]:.1f},{c[2]:.1f}]")
