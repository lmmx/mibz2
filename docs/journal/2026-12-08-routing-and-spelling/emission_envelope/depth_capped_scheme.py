"""Own experiment (21:59Z): the depth-capped bidirectional macro scheme as a memcpy program.

ChatGPT (21:59Z): make the rows at offsets h, 2h, ... of every BWT run extra literal roots, A(h) = sum floor((w-1)/h);
then byte depth = offset mod h <= h - 1. The missing measurement is how many physical copy instructions remain.
Here: pieces F(h) = maximal stretches of consecutive text positions in one copy phrase (consecutive sources) with equal
depth. Level-synchronous execution of these pieces (h - 1 levels, all pieces of a level independent) is a valid
program; ChatGPT's boundary-propagation schedule produces at least as many pieces (a pair of adjacent bytes it keeps
together moves in lockstep, hence has equal depth). Instructions per byte = (r + A(h) + F(h)) / n."""

import sys, os, bz2, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
R = os.path.join(HERE, "../../../../")
exec(open(os.path.join(HERE, "lz77_envelope.py")).read().split("def lz_envelope")[0])


def capped(t, hs):
    n = len(t)
    sa = sa_doubling(t, True)
    isa = np.empty(n, np.int64)
    isa[sa] = np.arange(n)
    L = np.frombuffer(t, np.uint8)[(sa - 1) % n]
    head = np.r_[True, L[1:] != L[:-1]]
    r = int(head.sum())
    hp = np.maximum.accumulate(np.where(head, np.arange(n), 0))
    off_row = np.arange(n) - hp
    widths = np.diff(np.r_[np.nonzero(head)[0], n])
    q = np.arange(n)
    x = isa[(q + 1) % n]
    off = off_row[x]
    srcrow = np.maximum(x - 1, 0)
    src = (sa[srcrow] - 1) % n
    out = []
    for h in hs:
        lit = (off % h) == 0  # run heads (off 0) and the extra roots
        A = int(lit.sum()) - r
        assert A == int(((widths - 1) // h).sum())
        d = off % h  # depth under the cap
        s = np.where(lit, -1, src)
        assert np.all(d[~lit] == d[s[~lit]] + 1)  # every copy byte reads a byte one level lower
        cont = (~lit) & (q > 0) & (~lit[q - 1]) & (s == (s[q - 1] + 1) % n) & (d == d[q - 1])
        F = int(((~lit) & ~cont).sum())
        out.append((h, A, F, (r + A + F) / n, (n - r - A) / max(F, 1)))
    return n, r, out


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
        _, r, _ = capped(t, [n])
        hn = -(-n // r)
        n, r, out = capped(t, [2, 4, 8, hn, 32, 128, 1024, n])
        print(f"{name}: n={n}, r={r}, n/r={n / r:.1f}")
        for h, A, F, ipb, bpp in out:
            print(
                f"   h={h if h < n else 'inf':>6}: extra roots A={A} ({A / r:.2f} r), pieces F={F} ({F / n:.3f} n), "
                f"{bpp:.1f} B/piece, instructions per byte {(ipb):.3f}"
            )
