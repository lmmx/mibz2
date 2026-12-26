#!/usr/bin/env python3
"""What pairing blocks costs: the mean of the Huffman loop by pairing rule, and the end of the file with ten workers.
usage: pairing.py BLOCKS   (index, level, first bit, symbols, ...; from `blocks`)
Model figures only. Loop: 4.01 cycles a symbol with one lane running, 5.0 a joint step with two (fits 73+75 at 520 k)."""
import sys, heapq
ONE, JOINT = 4.01, 5.0
B = [int(l.split()[3]) for l in open(sys.argv[1]) if l.split() and l.split()[0].isdigit()]
FULL = 3200
cost = lambda x, y: JOINT * min(x, y) + ONE * abs(x - y)
full = [x for x in B if x >= FULL]
n = len(full)
def pairs(v): return sum(cost(v[k], v[k + 1]) for k in range(0, len(v) - 1, 2)) + (ONE * v[-1] if len(v) % 2 else 0)
print(f"blocks {len(B)}, full {n}, symbols in full {sum(full)/sum(B):.5f}")
print("loop, thousands of cycles a full block")
print(f"  one lane                 {ONE*sum(full)/n/1e3:6.1f}")
print(f"  neighbours, even start   {pairs(B)/n/1e3:6.1f}")
print(f"  neighbours, odd start    {(ONE*B[0]+pairs(B[1:]))/n/1e3:6.1f}")
print(f"  next full block          {pairs(full)/n/1e3:6.1f}")
print(f"  a lane refilled at once  {JOINT/2*sum(full)/n/1e3:6.1f}")
# The end of the file: four copies, ten workers claiming in order. The wall of 125.77 ms is 6,798 k cycles a block by the
# forecasts' rate; that is used as each block's whole cost, spread by its symbols for the Huffman part only.
RATE, WALL, W = 0.0185, 125.77, 10
other = WALL / RATE * 1e3 - 652e3
X = full * 4
def run(claim):
    h = [0.0] * W; i = 0; heapq.heapify(h); end = 0
    while i < len(X):
        t = heapq.heappop(h); k, c = claim(i, len(X) - i); i += k; t += c; end = max(end, t); heapq.heappush(h, t)
    return end * RATE / 1e3 / (len(X) / W) * 1.0
head = lambda k: 20e3 * k                         # header and tables, a block
shipped = lambda i, left: (1, other + 652e3 * X[i] / (sum(full) / n))
def new(rule, save=0):
    def f(i, left):
        if left >= 2 and rule(left): return 2, 2 * (other - save) + head(2) + cost(X[i], X[i + 1])
        return 1, other - save + head(1) + ONE * X[i]
    return f
print("ten workers, x4, ms by the model (only differences mean anything)")
a = run(shipped); print(f"  shipped                  {a:7.2f}")
for name, r in (("one lane", lambda l: False), ("always in pairs", lambda l: True), ("pairs while > 1 pair a worker is left", lambda l: l > 2 * W), ("pairs while > 2 pairs a worker are left", lambda l: l > 4 * W)):
    b = run(new(r)); print(f"  {name:40s} {b:7.2f}  saves {a-b:5.2f}")
ideal = (652e3 - 20e3 - pairs(full) / n) * RATE / 1e3; print(f"  no loss at the end: saves {ideal:.2f}")
