import struct
import sys
import numpy as np

f = open(sys.argv[1], "rb")
z = 0
hist = np.zeros(257, np.int64)
C = np.zeros((64, 64), np.int64)
L = np.zeros(24, np.int64)
k = 0
first = 0
while b := f.read(16):
    _, _, eob, n = struct.unpack("<IIII", b)
    f.read(256)
    a = np.frombuffer(f.read(2 * n), dtype="<u2")
    assert a[-1] == eob
    hist += np.bincount(a[:-1], minlength=257)
    b = np.flatnonzero(a >= 2)
    first += b[0] > 0
    s = a[b[:-1]].astype(np.int64) - 1
    L += np.bincount(np.diff(b), minlength=24)
    t = s[: 2 * (len(s) // 2)].reshape(-1, 2)
    np.minimum(t, 63, out=t)
    C += np.bincount(t[:, 0] * 64 + t[:, 1], minlength=4096).reshape(64, 64)
    z += n
    k += 1
print(k, z, first)
print(hist)
print(L)
print("long", L[8:].sum(), L[9:].sum(), L[10:].sum())
for w in (8, 16, 24, 28, 30, 32, 36, 40, 48, 56, 63):
    print(w, C[:w, :w].sum() / C.sum(), (hist[2 : w + 1].sum()) / hist[2:].sum())
for i in (32, 64, 128, 256, 512, 1024):
    print(i, 1 - np.sort(C[1:32, 1:32].ravel())[-i:].sum() / C.sum())
