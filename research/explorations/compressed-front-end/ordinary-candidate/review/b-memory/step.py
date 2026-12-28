"""step.py: list blocks one at a time, each behind a wait that fills the window, so that no worker's speed matters.
A step: a long header; W - 2 short ones (the block before is given back meanwhile); the list block; W - 2 middle ones (its own buffer is chosen meanwhile); tiny ones until the window is full"""
import json, sys, model
def step(w, n, P=25.0, D=2.0, M=10.0, tiny=None):
    t = 4 * w - 2 - 2 * (w - 2) if tiny is None else tiny
    return [("s", P)] + [("s", D)] * (w - 2) + [("l", n, 0)] + [("s", M)] * (w - 2) + [("s", 0.0)] * t
def lay(w, name, tables, setup, sizes, P=25.0, D=2.0, M=10.0, wait=40.0, tiny=None):
    f = [("b", tables[0], wait)] + [("b", n, 0) for n in tables[1:]] + setup
    k = len(f); assert k <= 4 * w, k
    f += [("s", 0.0)] * (4 * w - k)
    for n in sizes: f += step(w, n, P, D, M, tiny)
    json.dump({"setup": k, "blocks": f}, open(f"lay/{name}.json", "w")); return f
def chain(w, base, cols, top):
    """sizes of list blocks and of real ones so that each finds a buffer a little larger"""
    s = [base]; reals = []; have = base + 16
    c = sorted(cols)
    while True:
        need = have + 1 - 16 + 7
        nxt = next((x for x in c if x * 100_000 + 16 > have), None)
        lim = (need + 16) * 33 // 32
        if nxt and nxt * 100_000 + 16 <= lim + 25_000 + (0 if nxt * 100_000 > lim + 25_000 else 0) or nxt and not top:
            b = nxt * 100_000 + 16; n = max(need, (b * 32 + 32) // 33 - 16 + 8); s.append(n); have = b; c.remove(nxt)
        elif top:
            b = lim - 4
            if b - 16 > 899_000: break
            reals.append(b - 16); s.append(need); have = b; top -= 1
        else: break
    return s, reals
if __name__ == "__main__":
    for w in (2, 4, 8):
        s, r = chain(w, 655_370, [7, 8], 20); print(w, s, r)
        s, r = chain(w, 655_370, [7, 8], 0); print(w, s, r)
