"""Own experiment (01:02Z, 9 Dec): the first-occurrence tape of the unbundled right-end orbit grammar on 200 kB proxy
blocks, against k = 1 threshold-greedy overlays: ChatGPT's identity t_hybrid = t + u - v, the share of overlay bytes
already inside rule copies, peephole coalescing alone, and overlays plus coalescing of the surviving fragments."""

import sys, os, bz2, subprocess, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
R = HERE + "/../../../../"
TMP = os.environ.get("TMPDIR", "/tmp")
DUMP = os.path.join(TMP, "grammar_dump")
if not os.path.exists(DUMP):
    subprocess.run(
        [
            "c++",
            "-O2",
            "-std=c++17",
            "-I" + HERE + "/../bwt_surface_and_output_cuts/grammar",
            HERE + "/grammar_dump.cpp",
            "-o",
            DUMP,
        ],
        check=True,
    )
exec(open(HERE + "/greedy_vs_optimal.py").read().split("\nif __name__ == '__main__':")[0])
exec(open(HERE + "/../first_open_scatter_check.py").read().split("\ndef main")[0])
tests = [
    (
        "JSON (Wikidata density)",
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
        "JSONL records",
        open(
            R + "docs/notebook/2026-12-02-segmented-scratch-decoupled-flush/runs.jsonl", "rb"
        ).read(),
    ),
    (
        "Rust source",
        bz2.decompress(
            open(R + "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2", "rb").read()
        ),
    ),
]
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
    # expand root iteratively
    out = bytearray()
    st = [root]
    while st:
        x = st.pop()
        if rules[x] is None:
            out.append(heads[x])
        else:
            st.append(rules[x][1])
            st.append(rules[x][0])
    enc = rle1(raw)
    assert len(enc) == n == len(out)
    dd = enc + enc
    sh = bytes(dd).find(bytes(out))
    assert sh >= 0
    t = bytes(out)  # root (writing) order = encoded text rotated by sh
    tape = scatter(rules, [root])
    assert tape == stack_oracle(rules, [root])
    copies = [e for e in tape if e[2] == "copy"]
    cb = sum(e[1] for e in copies)
    bounds = set(np.cumsum([0] + [e[1] for e in tape]).tolist())
    sa = sa_doubling(t, False)
    lcp = lcp_array(t, sa)
    print(
        f"{name}: n={n}, r={r}, g={N - r} ({(N - r) / r:.2f} r), rotation shift {sh}; first-occurrence tape: {len(tape)} events "
        f"({len(tape) / n * 1000:.1f}/kB), copies {len(copies)} covering {cb / n:.1%} (mean {cb / max(len(copies), 1):.1f} B), single-byte writes {len(tape) - len(copies)}"
    )
    copy_mask = np.zeros(n, bool)
    for p, w, k, s in copies:
        copy_mask[p : p + w] = True
    for L in (8, 16, 64):
        lim = lim_k(sa, lcp, 1, False).tolist()
        i = 0
        ov = []
        while i < n:
            if lim[i] >= L:
                ov.append((i, i + lim[i]))
                i += lim[i]
            else:
                i += 1
        ends = {p for a, b in ov for p in (a, b)}
        u = len(ends - bounds)
        v = sum(1 for p in bounds if any(False for _ in ()))
        bl = np.array(sorted(bounds))
        v = 0
        for a, b in ov:
            v += int(np.searchsorted(bl, b, "left") - np.searchsorted(bl, a, "right"))
        ovb = sum(b - a for a, b in ov)
        m = np.zeros(n, bool)
        for a, b in ov:
            m[a:b] = True
        print(
            f"   k=1 L={L:>2}: overlays {len(ov)} covering {ovb / n:.1%}; of overlay bytes, already in tape copies {(m & copy_mask).sum() / max(ovb, 1):.1%}; "
            f"u={u}, v={v}, t_hybrid = t + u - v = {len(tape) + u - v} ({(len(tape) + u - v) / len(tape):.3f} t)"
        )

print("--- peephole coalescing of the baseline tape (no k-local machinery) ---")


def coalesce(tape, literals=True):
    out = []
    for p, w, k, s in tape:
        if out:
            P, W, K, S = out[-1]
            if k == "copy" and K == "copy" and S + W == s and P + W == p:
                out[-1] = (P, W + w, K, S)
                continue
            if literals and k == "spell" and K == "spell" and P + W == p:
                out[-1] = (P, W + w, K, S)
                continue
        out.append((p, w, k, s))
    return out


for name, raw in tests:
    raw = raw[:200000]
    open(os.path.join(TMP, "p.bz2"), "wb").write(bz2.compress(raw, 9))
    lines = subprocess.run(
        [DUMP, os.path.join(TMP, "p.bz2")], capture_output=True, text=True
    ).stdout.split("\n")
    n, r, N, root, anchor, primary = map(int, lines[0].split())
    nodes = [tuple(map(int, l.split())) for l in lines[1 : 1 + N]]
    rules = [None if a < 0 else (a, b) for a, b, h in nodes]
    tape = scatter(rules, [root])
    c1 = coalesce(tape, False)
    c2 = coalesce(tape, True)
    cc = [e for e in c2 if e[2] == "copy"]
    print(
        f"{name}: tape {len(tape)} -> contiguous-source copies merged {len(c1)} ({len(c1) / len(tape):.3f} t) -> plus literal runs {len(c2)} ({len(c2) / len(tape):.3f} t, {len(c2) / n * 1000:.1f}/kB); "
        f"copies {len(cc)}, mean {sum(e[1] for e in cc) / max(len(cc), 1):.1f} B"
    )

print("--- overlays plus peephole coalescing of the surviving baseline fragments ---")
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
    lim = lim_k(sa, lcp, 1, False).tolist()
    cells = []
    for L in (8, 16):
        i = 0
        ov = []
        while i < n:
            if lim[i] >= L:
                ov.append((i, i + lim[i]))
                i += lim[i]
            else:
                i += 1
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
        cf = coalesce(frags, True)
        cells.append(
            f"L={L}: {len(cf)}+{len(ov)} = {len(cf) + len(ov)} ({(len(cf) + len(ov)) / len(tape):.3f} t, {(len(cf) + len(ov)) / n * 1000:.1f}/kB)"
        )
    print(f"{name}: " + "; ".join(cells))
