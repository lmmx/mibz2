"""Record census of a pass-1 dump (results/record-stats.txt). Usage: python3 record_stats.py DUMP"""
import array, collections, struct, sys

f = open(sys.argv[1], "rb").read()
o = 0
W = collections.Counter(); gap = collections.Counter()
N = thick = t127 = calls = merged = thin_it = blocks = 0
while o < len(f):
    n, p, cm, cs, ol, avx, L = struct.unpack_from("<7Q", f, o); o += 56
    r = array.array("H"); r.frombytes(f[o:o + 2 * L]); o += 2 * L
    blocks += 1; N += L; last = {}
    for i, x in enumerate(r):
        w, a = x & 255, x >> 8
        if w > 16:
            thick += 1; t127 += w == 127
            continue
        W[w] += 1
        if a in last:
            gap[min(i - last[a], 20)] += 1
        last[a] = i
    i = 0
    while i < L:
        x = r[i]; i += 1
        if x & 255 <= 16:
            thin_it += 1
            continue
        calls += 1
        if x & 255 == 127:
            while i < L and (r[i] & 0xFF00) == (x & 0xFF00):
                i += 1; merged += 1
t = sum(W.values()); g = sum(gap.values())
print("blocks", blocks, "records", N)
print("thick records (w>16): %d (%.2f%%), of which w==127: %d" % (thick, 100 * thick / N, t127))
print("thin w histogram:", " ".join("%d:%.1f%%" % (w, 100 * W[w] / t) for w in sorted(W)))
print("mean thin w %.2f" % (sum(w * c for w, c in W.items()) / t))
print("same-byte recurrence distance (20 = >=20):", " ".join("%d:%.1f%%" % (k, 100 * gap[k] / g) for k in sorted(gap)))
print("loop iterations %d: thin %d, take_thick calls %d (%.2f%%), records merged inside take_thick %d"
      % (thin_it + calls, thin_it, calls, 100 * calls / (thin_it + calls), merged))
