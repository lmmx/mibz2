"""Own experiment (22:25Z): what does k-locality cost if neighbourhoods are evaluated lazily?

ChatGPT (22:25Z) prices eager k-neighbourhoods at 2k*r moves (0.584 per byte at k = 4, r/n = 0.073), against
W/n = 0.206 band scans: not noise, as Claude claimed at 21:59Z. But by the long-join gap theorem the sweep only needs
F_k at positions it visits while *not* inside a copy and whose rank is within k of a long join (letters differ, LCP >= L);
everywhere else F_k(p) = F_k(p-1) - 1 < L. Each such evaluation needs at most 2k phi/phi^-1 steps. Count, per kB:
  S = spelled bytes (one LF step each), E = lazy evaluations (<= 2k phi-steps each), z = copies (one LCE each),
and compare with the eager neighbourhood cost 2k*r_L. Overlap-allowing threshold-greedy, linear SA of RLE1 bytes."""

import sys, os, bz2, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
R = os.path.join(HERE, "../../../../")
exec(
    open(os.path.join(HERE, "greedy_vs_optimal.py")).read().split("\nif __name__ == '__main__':")[0]
)


def lazy_cost(t, sa, lcp, k, L):
    n = len(t)
    isa = np.empty(n, np.int64)
    isa[sa] = np.arange(n)
    bwt = np.frombuffer(t, np.uint8)[(sa - 1) % n]
    longj = np.zeros(n + 1, np.int64)
    b = np.arange(1, n)
    longj[1:n] = (bwt[1:] != bwt[:-1]) & (lcp[1:n] >= L)
    cum = np.cumsum(longj)  # cum[y] = #long joins b <= y
    x = np.arange(n)
    hi = np.minimum(x + k, n - 1)
    lo = np.maximum(x - k, 0)
    marked_rank = (cum[hi] - cum[lo]) > 0  # some long join b with x-k < b <= x+k
    marked = marked_rank[isa]  # by text position
    lim = lim_k(sa, lcp, k, False).tolist()
    mk = marked.tolist()
    i = 0
    S = E = z = 0
    prev_in_gap = False
    while i < n:
        if mk[i] or not prev_in_gap:
            E += 1  # evaluation needed (first position after a copy too)
        elif lim[i] >= L:
            raise AssertionError(("unmarked start after a gap", i))
        if lim[i] >= L:
            z += 1
            i += lim[i]
            prev_in_gap = False
        else:
            S += 1
            i += 1
            prev_in_gap = True
    rL = int(longj.sum())
    return S, E, z, rL


if __name__ == "__main__":
    tests = [
        (
            "JSON decoder logs + census (Wikidata density)",
            b"".join(
                open(R + p, "rb").read()
                for p in [
                    "docs/journal/2026-10-29-cooperative-decoder/coop-decoder-20261029T174657Z.jsonl",
                    "docs/journal/2026-11-05-binding-census/results.json",
                    "docs/notebook/2026-12-02-default-a5a6a-vm-gate/run1-guards.jsonl",
                ]
            ),
        ),
        (
            "JSONL benchmark records",
            open(
                R + "docs/notebook/2026-12-02-segmented-scratch-decoupled-flush/runs.jsonl", "rb"
            ).read(),
        ),
        (
            "Rust source",
            bz2.decompress(
                open(
                    R + "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2", "rb"
                ).read()
            ),
        ),
    ]
    N = int(sys.argv[1]) if len(sys.argv) > 1 else 200000
    for name, raw in tests:
        t = rle1(raw[:N])
        n = len(t)
        sa = sa_doubling(t, False)
        lcp = lcp_array(t, sa)
        r = runs_of_bwt(t)
        print(
            f"{name}: n={n}, r/n {r / n:.3f}  (per byte: S spelled LF steps, lazy phi-steps <= 2k*E, eager 2k*r_L, copies z)"
        )
        for L in (8, 16):
            base = None
            for k in (1, 2, 4, 8):
                S, E, z, rL = lazy_cost(t, sa, lcp, k, L)
                lazy = 2 * k * E / n
                eager = 2 * k * rL / n
                if base is None:
                    base = (S, lazy)
                print(
                    f"   L={L:>2} k={k}: spelled {S / n:.3f}, lazy phi {lazy:.3f} (E {E / n * 1000:.1f}/kB), eager phi {eager:.3f}, "
                    f"copies {z / n * 1000:.1f}/kB; vs k=1: spelled saved {(base[0] - S) / n:.3f}, extra lazy phi {lazy - base[1]:.3f}"
                )
