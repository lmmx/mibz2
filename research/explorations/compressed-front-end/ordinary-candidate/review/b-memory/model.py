"""The pool of both trees as formulas: who takes which block when, and what is held. Blocks: ("s", ms) a padded header; ("b", rows, ms) a real block without
a list, padded by ms; ("c", level) the column's route; ("l", rows, ms) a list block. Times in ms."""
import heapq, random
SYMS = 900_100 + 72_008 + 2_000
def plan_ms(b):
    k = b[0]
    if k == "s": return b[1]
    if k == "b": return 5.0 * b[1] / 1e6 + b[2]
    if k == "c": return 0.1
    return 5.4 * b[1] / 1e6 + b[2]
def fin_ms(b): return {"s": 0.003, "c": 0.003, "b": 0.3, "l": 0.6}[b[0]]
def out(b): return {"s": 1, "c": 50}.get(b[0]) or (b[1] if b[0] == "b" else 4 * (b[1] // 5))
def lcap(rows):
    c = 4
    while c < rows // 5: c *= 2
    return 8 * c
class Pool:
    def __init__(s, w, ours):
        s.w, s.ours = w, ours; s.tab = [0] * w; s.seg = [0] * w; s.busy = [False] * w; s.ll = [0] * w; s.syms = [False] * w
        s.held = 0; s.peak = 0; s.free = []
    def more(s, x): s.held += x; s.peak = max(s.peak, s.held)
    def table(s, w, n):
        if s.ours:
            if s.tab[w] < n:
                r = [i for i in range(s.w) if i != w and not s.busy[i] and s.tab[w] < s.tab[i] <= n + n // 32]
                if r:
                    i = max(r, key=lambda i: s.tab[i]); s.tab[w], s.tab[i] = s.tab[i], s.tab[w]; s.seg[w], s.seg[i] = s.seg[i], s.seg[w]
            if s.tab[w] < n: s.more(-4 * s.tab[w] - s.seg[w]); s.tab[w] = n; s.seg[w] = 0; s.more(4 * n)
        elif s.tab[w] < n: c = max(2 * s.tab[w], n); s.more(4 * (c - s.tab[w])); s.tab[w] = c
        if n >= 65536 and s.seg[w] < 2.7 * n: c = max(2 * s.seg[w] if s.seg[w] < 2 * n else 0, int(2.8 * n)); s.more(c - s.seg[w]); s.seg[w] = c
    def pre(s, buf, n):
        if s.ours:
            n += 16
            if buf[0] < n:
                r = [x for x in s.free if buf[0] < x[0] <= n + n // 32]
                if r: x = max(enumerate(r), key=lambda t: (t[1][0], t[0]))[1]; buf[0], x[0] = x[0], buf[0]; buf[1], x[1] = x[1], buf[1]
            if buf[0] < n: s.more(-buf[0]); buf[0] = n; s.more(n)
        elif buf[0] < n: c = max(2 * buf[0], n); s.more(c - buf[0]); buf[0] = c
    def work(s, w, b, buf):
        """what a block takes once its header is read"""
        if b[0] == "s": s.pre(buf, 1); return
        s.busy[w] = True
        if b[0] == "c":
            n = b[1] * 100_000 + (16 if s.ours else 0)
            if s.ll[w] < n:
                if s.ours:
                    r = [i for i in range(s.w) if i != w and not s.busy[i] and s.ll[w] < s.ll[i] <= n + n // 32]
                    if r: i = max(r, key=lambda i: s.ll[i]); s.ll[w], s.ll[i] = s.ll[i], s.ll[w]
                if s.ll[w] < n: c = n if s.ours else max(n, 2 * s.ll[w]); s.more(c - s.ll[w]); s.ll[w] = c
            s.ll[w], buf[0] = buf[0], s.ll[w]; return
        s.table(w, b[1]); s.pre(buf, b[1])
        if b[0] == "l": c = lcap(b[1]); d = max(0, c - buf[1]); buf[1] += d; s.more(d)
def run(blocks, w, ours, g=None, jit=0.0, talk=False):
    p = Pool(w, ours); n = len(blocks); win = 4 * w; nxt = front = 0; pend = {}; wait = []; ev = []; q = 0
    def j(t): return t if g is None else t * (1 + jit * g.random()) + 0.03 * g.random() + (g.random() * 12 * jit if g.random() < 0.15 else 0)
    def push(t, *x):
        nonlocal q
        q += 1; heapq.heappush(ev, (t, q, *x))
    def take(t, me):
        nonlocal nxt, front
        if front == n: return
        if front in pend:
            i = front; front += 1; b = pend.pop(i); push(t + j(fin_ms(blocks[i])), "fin", me, i, b); wake(t); return
        if nxt < n and nxt - front < win:
            i = nxt; nxt += 1; buf = p.free.pop() if p.free else [0, 0]
            if not p.syms[me]: p.syms[me] = True; p.more(SYMS)
            b = blocks[i]; pad = b[1] if b[0] == "s" else b[2] if b[0] in "bl" else 0
            if talk: print(f"{t:7.2f} worker {me} takes {i} {b} buffer {buf} rest {p.free} tables {p.tab}")
            if pad: push(t + j(pad), "read", me, i, buf)
            else: p.work(me, b, buf); push(t + j(plan_ms(b)), "plan", me, i, buf)
            return
        wait.append(me)
    def wake(t):
        ws = wait[:]; wait.clear()
        for m in ws: push(t + 0.05, "go", m, 0, None)
    for m in range(w): push(0.05 * m, "go", m, 0, None)
    while ev:
        t, _, what, me, i, buf = heapq.heappop(ev)
        if what == "go": take(t, me)
        elif what == "read":
            b = blocks[i]; p.work(me, b, buf); push(t + j(plan_ms(b) - (b[1] if b[0] == "s" else b[2])), "plan", me, i, buf)
        elif what == "plan":
            p.busy[me] = False; pend[i] = buf
            if i == front: wake(t)
            take(t, me)
        else: p.free.append(buf); take(t, me)
    d = sum(map(out, blocks))
    if talk: print("tables", p.tab, "seg", p.seg, "free", p.free, "output", d)
    return p.peak + d + 20_000 * w + 30_000
def ratio(blocks, w, seeds=(None,), jit=0.0):
    r = []
    for s in seeds:
        a = run(blocks, w, False, s and random.Random(s), jit); b = run(blocks, w, True, s and random.Random(s), jit); r.append((b / a - 1, a, b))
    return r
