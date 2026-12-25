"""Four builds, paired: quad.py ARM_DIR FILE ROUNDS. Arms are ARM_DIR/<name>-def builds of
examples/fresh_call.rs: today, today-ranks, once (#3628 merged) and once-ranks. Used for the
over-1-GiB check in results/over-1gib-vm.txt. Every output hash must agree.
"""

import math, statistics as st, subprocess, sys

d, f, rounds = sys.argv[1], sys.argv[2], int(sys.argv[3])
arms = ["today", "today-ranks", "once", "once-ranks"]
T = {6: 2.571, 8: 2.365, 10: 2.262, 12: 2.201}
v = {a: [] for a in arms}
h = set()
for r in range(rounds):
    k = r % 4
    order = arms[k:] + arms[:k]
    if r // 4 % 2:
        order.reverse()
    for a in order:
        cmd = [f"{d}/{a}-def", f, "4", "2"]
        out = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout
        *ms, x = out.split()
        h.add(x)
        v[a].append(st.mean(map(float, ms)))
assert len(h) == 1, h
print(f.split("/")[-1], rounds, "rounds, one hash", *h)
for a in arms:
    print(f"  {a:12} {st.median(v[a]):8.1f} ms")
pairs = [("today-ranks", "today"), ("once-ranks", "once"), ("once", "today"), ("once-ranks", "today")]
for a, b in pairs:
    q = [math.log(x / y) for x, y in zip(v[a], v[b])]
    m, e = st.mean(q), T[rounds] * st.stdev(q) / rounds**0.5
    print(f"  {a}/{b}: {math.exp(m):.3f} [{math.exp(m - e):.3f}, {math.exp(m + e):.3f}]")
