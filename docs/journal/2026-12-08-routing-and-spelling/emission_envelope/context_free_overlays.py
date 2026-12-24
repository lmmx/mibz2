"""Own experiment (01:15Z, 9 Dec): how much tape consolidation survives without a context pool?

ChatGPT (01:15Z): at L' = 64 the context windows cover 92.97% of the JSON block, so materialising the pool is nearly
decoding it. But the overlays' value is consolidation (01:02Z), not coverage. Here the k = 1 overlays use clipped
lengths a(x) + min(c, Y_e) for c = 1 (the terminal's equal first letter, known from the column: no pool at all),
c = 16, 64, and unclipped, and are spliced into the first-occurrence tape of the unbundled right-end grammar, followed
by peephole coalescing of the surviving fragments (as tape_overlay_census.py). Encoded coordinates, root order.
For c = 2, 4 without a pool, each terminal pays up to 2(c - 1) psi-steps comparing first letters: reported per byte."""

import sys, os, bz2, subprocess, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
R = HERE + "/../../../../"
exec(
    open(os.path.join(HERE, "tape_overlay_census.py")).read().split("\nfor name, raw in tests:")[0]
)
exec(
    open(os.path.join(HERE, "clipped_residual_parse.py"))
    .read()
    .split("\nif __name__ == '__main__':")[0]
)
src = open(os.path.join(HERE, "tape_overlay_census.py")).read()
coalesce_src = src[
    src.index("def coalesce") : src.index("for name, raw in tests:", src.index("def coalesce"))
]
exec(coalesce_src)


def splice_count(tape, ov):
    frags = []
    j = 0
    for p, w, k, s in tape:
        a, b = p, p + w
        while j < len(ov) and ov[j][1] <= a:
            j += 1
        x = a
        jj = j
        while x < b:
            if jj < len(ov) and ov[jj][0] <= x < ov[jj][1]:
                x = min(b, ov[jj][1])
                jj += 1
                continue
            y = min(b, ov[jj][0]) if jj < len(ov) and ov[jj][0] < b else b
            frags.append((x, y - x, k, (s + (x - p)) if k == "copy" else s))
            x = y
    return len(coalesce(frags, True)) + len(ov)


for name, raw in tests:
    raw = raw[:200000]
    open(os.path.join(TMP, "p.bz2"), "wb").write(bz2.compress(raw, 9))
    lines = subprocess.run(
        [DUMP, os.path.join(TMP, "p.bz2")], capture_output=True, text=True
    ).stdout.split("\n")
    n, r, N, root, anchor, primary = map(int, lines[0].split())
    nodes = [tuple(map(int, l.split())) for l in lines[1 : 1 + N]]
    rules = [None if a < 0 else (a, b) for a, b, h in nodes]
    heads = [h for a, b, h in nodes]
    out = bytearray()
    st = [root]
    while st:
        x = st.pop()
        if rules[x] is None:
            out.append(heads[x])
        else:
            st.append(rules[x][1])
            st.append(rules[x][0])
    t = bytes(out)
    tape = scatter(rules, [root])
    sa = sa_doubling(t, False)
    lcp = lcp_array(t, sa)
    a, Y = gap_parts(t, sa, lcp)
    base = len(coalesce(tape, True))
    term_mask = np.zeros(n + 1, bool)
    term_mask[1:n] = a[1:n] == 0
    Yt = Y[term_mask]  # one value per terminal gap
    print(
        f"{name}: tape t={len(tape)} ({len(tape) / n * 1000:.0f}/kB); coalesced alone {base / len(tape):.3f} t"
    )
    for L in (8, 16):
        cells = []
        for clip in (0, 1, 2, 4, 16, 64, None):
            lim = lim_k(sa, lcp, 1, False) if clip is None else lim_clipped(sa, lcp, a, Y, clip)
            lp = lim.tolist()
            i = 0
            ov = []
            while i < n:
                if lp[i] >= L:
                    ov.append((i, i + lp[i]))
                    i += lp[i]
                else:
                    i += 1
            e = splice_count(tape, ov)
            cost = (
                ""
                if clip in (None, 0, 1)
                else f", {2 * np.minimum(np.maximum(Yt - 1, 0), clip - 1).sum() / n:.2f} psi/B"
            )
            cells.append(
                f"c={'inf' if clip is None else clip}: {e / len(tape):.3f} t ({e / n * 1000:.0f}/kB{cost})"
            )
        print(f"   L={L:>2} overlays + coalescing: " + ", ".join(cells))
