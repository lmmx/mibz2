"""Own experiment (22:09Z): does the k = 1 emitter need forward LCP samples at all?

ChatGPT (22:09Z) points out that the threshold-greedy sweep needs the true irreducible (forward) LCP at run boundaries,
which delta-matching does not supply, and which costs extra computation (I and Koppl, Thm 11). But the sorted marks
alone give a lower bound on every match: phi(j+1) = phi(j) + 1 exactly when ISA[j+1] is not a run head, and then
T[j] = T[phi(j)]. So from position i the text agrees with T[phi(i)...] for at least m(i) = the number of consecutive
continuity steps of phi starting at i (the remaining length of i's phi-piece), and likewise for phi^-1 (run tails).
Piece boundaries are exactly the sorted marks; no LCP is needed. Compare threshold-greedy coverage with these
piece-limited lengths against the true-LCP k = 1 lengths (both: source earlier-starting, overlap allowed)."""

import sys, os, bz2, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
R = os.path.join(HERE, "../../../../")
exec(
    open(os.path.join(HERE, "greedy_vs_optimal.py")).read().split("\nif __name__ == '__main__':")[0]
)


def run_lengths(cont):
    """m[i] = number of consecutive True in cont starting at i."""
    n = len(cont)
    m = np.zeros(n + 1, np.int64)
    c = cont.astype(np.int64)
    for i in range(n - 1, -1, -1):
        m[i] = (m[i + 1] + 1) if c[i] else 0
    return m[:n]


def piece_limited(t, sa):
    n = len(t)
    isa = np.empty(n, np.int64)
    isa[sa] = np.arange(n)
    a = np.frombuffer(t, np.uint8)
    out = np.zeros(n, np.int64)
    for sign in (-1, 1):
        x = isa
        y = x + sign
        ok = (y >= 0) & (y < n)
        phi = np.where(ok, sa[np.clip(y, 0, n - 1)], -1)  # SA of the neighbouring row
        cont = np.zeros(n, bool)
        cont[:-1] = ok[:-1] & ok[1:] & (phi[1:] == phi[:-1] + 1)  # phi(j+1) = phi(j) + 1
        m = run_lengths(cont)  # T[i..i+m) = T[phi(i)..phi(i)+m)
        earlier = ok & (phi < np.arange(n))
        out = np.where(earlier, np.maximum(out, m), out)
    return out


def copies_per_kb(lim, L):
    n = len(lim)
    lp = lim.tolist()
    i = 0
    c = 0
    while i < n:
        if lp[i] >= L:
            c += 1
            i += lp[i]
        else:
            i += 1
    return 1000 * c / n


if __name__ == "__main__":
    tests = [
        (
            "JSONL benchmark records",
            open(
                R + "docs/notebook/2026-12-02-segmented-scratch-decoupled-flush/runs.jsonl", "rb"
            ).read(),
        ),
        (
            "JSON decoder logs + census",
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
        true1 = lim_k(sa, lcp, 1, False)
        pl = piece_limited(t, sa)
        viol = int((pl > true1).sum())
        pl = np.minimum(pl, true1)  # edge cells of the sentinel-free linear SA
        print(
            f"{name}: n={n}, r/n {runs_of_bwt(t) / n:.3f}; piece-limited > true LCP at {viol} positions (linear-SA edge); "
            f"equal at {np.mean(pl == true1):.1%} of positions"
        )
        for L in (1, 2, 4, 8, 16, 64):
            print(
                f"   L={L:>2}: true-LCP k=1 greedy {greedy(true1, L):5.1%} ({copies_per_kb(true1, L):5.1f} copies/kB);"
                f"  LCP-free greedy {greedy(pl, L):5.1%} ({copies_per_kb(pl, L):5.1f} copies/kB), optimal {optimal(pl, L):5.1%}"
            )
