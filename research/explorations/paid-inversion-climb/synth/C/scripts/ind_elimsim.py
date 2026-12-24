#!/usr/bin/env python3
"""ind_elimsim.py (INV1 induction; copy of INV1/scripts/elimsim.py): build-free replay of the shipped Open arena + right-end elimination (BM8 kernel
semantics, out_scratch_flat.rs:487-640 node build, :2060 eliminate_narrow_bm8_avx2) on the shared
captures, step by step, with per-step records for pricing new induction mechanisms.

Node ids as shipped: 0 sentinel, 1..ns strips in L order, then domain-gap nodes in L order, then
image-gap nodes in F order. Side 0 (top) = image gaps ++ domain items; side 1 (bot) = domain gaps ++
image items. Words are tracked as byte tuples (atoms = strip bytes, gaps empty) so the final bands
can be checked against the tour (sum of width x (len+1) = n) and against block-costs.tsv counts.

    python3 elimsim.py            # validate on the 16 captures, print per-block counts
Import: `from elimsim import arena, eliminate` (see run_block).
"""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

COSTS = INV.parents[2] / "research/cost-map/results/block-costs.tsv"


def arena(B):
    """Shipped node build. Returns (prev, nxt, width, word, kind, ns) with prev/nxt per side as lists."""
    st = [tuple(int(v) for v in r) for r in B.strips]   # (from, to, w, byte), L order
    ns = len(st)
    n = B.n
    prev = [[0], [0]]
    nxt = [[0], [0]]
    width = [0]
    word = [()]
    kind = ["sent"]   # strip / dgap / igap

    def node(w, wd, k):
        prev[0].append(0); prev[1].append(0); nxt[0].append(0); nxt[1].append(0)
        width.append(w); word.append(wd); kind.append(k)
        return len(width) - 1

    for (_f, _t, w, c) in st:
        node(w, (c,), "strip")
    order = [[0, 0], [0, 0]]       # (head, tail) per side
    terminals = [[0, 0], [0, 0]]

    def append_to(lst, i, side):
        if lst[1] == 0:
            lst[0] = i
        else:
            nxt[side][lst[1]] = i
        prev[side][i] = lst[1]
        lst[1] = i

    x = 0
    for i, (f, _t, w, _c) in enumerate(st):
        if x < f:
            g = node(f - x, (), "dgap")
            append_to(order[0], g, 0)
            append_to(terminals[1], g, 1)
        append_to(order[0], i + 1, 0)
        x = f + w
    if x < n:
        g = node(n - x, (), "dgap")
        append_to(order[0], g, 0)
        append_to(terminals[1], g, 1)
    image_order = sorted(range(ns), key=lambda i: (st[i][3], i))
    x = 0
    for i in image_order:
        _f, t, w, _c = st[i]
        if x < t:
            g = node(t - x, (), "igap")
            append_to(order[1], g, 1)
            append_to(terminals[0], g, 0)
        append_to(order[1], i + 1, 1)
        x = t + w
    if x < n:
        g = node(n - x, (), "igap")
        append_to(order[1], g, 1)
        append_to(terminals[0], g, 0)
    for side in (0, 1):
        p = 0
        for (h, t) in (terminals[side], order[side]):
            if t == 0:
                continue
            nxt[side][p] = h
            prev[side][h] = p
            p = t
        nxt[side][p] = 0
        prev[side][0] = p
    return prev, nxt, width, word, kind, ns


def eliminate(prev, nxt, width, word, n, record=None):
    """eliminate_narrow_bm8_avx2 semantics (left = n rows to remove). record(step dict) per step."""
    left = n
    steps = 0
    x, y = prev[0][0], prev[1][0]
    aw, bw = width[x], width[y]
    wx, wy = word[x], word[y]
    puts = put_bytes = 0
    while left:
        w = min(aw, bw)
        assert 0 < w <= left
        left -= w
        steps += 1
        if x == y:
            px, py = prev[0][x], prev[1][x]
            nxt[0][px] = 0; nxt[1][py] = 0
            if record:
                record(dict(k="sc", x=x, y=y, aw=aw, bw=bw, lx=len(wx), ly=len(wy)))
            x, y = px, py
            aw, bw = width[x], width[y]
            wx, wy = word[x], word[y]
            continue
        if not wx:
            wd = wy
        elif not wy:
            wd = wx
        else:
            wd = wx + wy
            puts += 1
            put_bytes += len(wd)
        rec = dict(x=x, y=y, aw=aw, bw=bw, lx=len(wx), ly=len(wy))
        if aw < bw:
            px = prev[0][x]
            nxt[0][px] = 0
            ny = nxt[0][y]
            prev[0][x] = y; nxt[0][x] = ny; nxt[0][y] = x
            if ny:
                prev[0][ny] = x
            width[x] = aw; word[x] = wd
            bw -= aw
            rec.update(k="bw", back=(ny == 0), nx_new=px)
            if ny == 0:
                wx = wd
            else:
                x = px
                aw, wx = width[x], word[x]
        elif aw > bw:
            py = prev[1][y]
            nxt[1][py] = 0
            nx = nxt[1][x]
            prev[1][y] = x; nxt[1][y] = nx; nxt[1][x] = y
            if nx:
                prev[1][nx] = y
            width[y] = bw; word[y] = wd
            aw -= bw
            rec.update(k="tw", back=(nx == 0), ny_new=py)
            if nx == 0:
                wy = wd
            else:
                y = py
                bw, wy = width[y], word[y]
        else:
            px = prev[0][x]
            nxt[0][px] = 0
            py0, ny0 = prev[0][y], nxt[0][y]
            prev[0][x] = py0; nxt[0][x] = ny0; nxt[0][py0] = x
            if ny0:
                prev[0][ny0] = x
            py1 = prev[1][y]
            nxt[1][py1] = 0
            width[x] = aw; word[x] = wd
            rec.update(k="eq", back=(ny0 == 0))
            if ny0 == 0:
                wx = wd
            else:
                x = px
                aw, wx = width[x], word[x]
            y = py1
            bw, wy = width[y], word[y]
        if record:
            record(rec)
    prev[0][0] = x; prev[1][0] = y
    if x:
        width[x] = aw
    if y:
        width[y] = bw
    return steps, puts, put_bytes


def final_pieces(prev, nxt, width, word):
    """Surviving top list (side 0) from head: [(id, width, word)]."""
    out = []
    i = nxt[0][0]
    while i:
        out.append((i, width[i], word[i]))
        i = nxt[0][i]
    return out


def costs():
    lines = COSTS.read_text().splitlines()
    hdr = lines[0].split("\t")
    return {int(r.split("\t")[0]): dict(zip(hdr, r.split("\t"))) for r in lines[1:]}


def run_block(b, record=None):
    B = load(b)
    prev, nxt, width, word, kind, ns = arena(B)
    init_nodes = len(width) - 1
    steps, puts, put_bytes = eliminate(prev, nxt, width, word, B.n, record)
    fin = final_pieces(prev, nxt, width, word)
    m = int(B.meta["m"])
    assert sum(w for _i, w, _wd in fin) == m, (sum(w for _i, w, _wd in fin), m)
    mass = sum(w * (len(wd) + 1) for _i, w, wd in fin)
    return dict(B=B, ns=ns, init_nodes=init_nodes, steps=steps, puts=puts, put_bytes=put_bytes,
                final=len(fin), mass=mass, prev=prev, nxt=nxt, width=width, word=word, kind=kind)


def main():
    C = costs()
    for b in blocks():
        kinds = {"sc": 0, "bw": 0, "tw": 0, "eq": 0}
        r = run_block(b, lambda d: kinds.__setitem__(d["k"], kinds[d["k"]] + 1))
        B = r["B"]
        ok_mass = r["mass"] == B.n
        line = (f"{b[0]}-b{b[1]}: ns {r['ns']} init {r['init_nodes']} steps {r['steps']} "
                f"sc/bw/tw/eq {kinds['sc']}/{kinds['bw']}/{kinds['tw']}/{kinds['eq']} puts {r['puts']} "
                f"put_bytes {r['put_bytes']} final {r['final']} mass_ok {ok_mass}")
        if b[0] == "x1":
            c = C[b[1]]
            chk = [(k, r[k] if k in r else kinds[{'self_close': 'sc', 'bot_wins': 'bw', 'top_wins': 'tw',
                                                    'equal': 'eq'}[k]], int(c[k]))
                   for k in ("init_nodes", "steps", "puts", "put_bytes", "self_close", "bot_wins",
                             "top_wins", "equal")]
            chk.append(("final_nodes", r["final"], int(c["final_nodes"])))
            bad = [t for t in chk if t[1] != t[2]]
            line += "  production: " + ("exact" if not bad else f"MISMATCH {bad}")
        print(line, flush=True)


if __name__ == "__main__":
    main()
