"""what is held at the peak, from `tool log`"""
import sys, re, collections
def go(lines):
    live, best, at = collections.Counter(), 0, None
    for l in lines:
        m = re.match(r"(\w+) (\d+) -> (\d+)  held (\d+)", l)
        if not m: continue
        k, a, b, h = m[1], int(m[2]), int(m[3]), int(m[4])
        if k in ("get", "zeroed"): live[b] += 1
        elif k == "give": live[a] -= 1
        else: live[a] -= 1; live[b] += 1
        if h > best: best, at = h, collections.Counter({x: n for x, n in live.items() if n > 0})
    small = sum(x * n for x, n in at.items() if x < 60000)
    return best, small, sorted(((x, n) for x, n in at.items() if x >= 60000), reverse=True)
t = sys.stdin.read().split("== ")
for p in t[1:]:
    b, s, v = go(p.split("\n")); print(p.split("\n")[0], "peak", b, "small", s, " ".join(f"{x}x{n}" for x, n in v))
