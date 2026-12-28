"""one.py OUT K [N1]: K pairs of the walk's buffers grow for blocks of N1 rows, then the same for blocks of 899,000: with one worker"""
import sys; sys.path.insert(0, "/home/user/mibz2/target/cfe-text/b-memory")
import heavy
out, k = sys.argv[1], int(sys.argv[2]); n1 = int(sys.argv[3]) if len(sys.argv) > 3 else 470_000; n2 = 899_000
ok = lambda x: len(set(heavy.starts(x, 511))) == 511
while not ok(n1): n1 -= 1
f = []
for i in range(k): f.append(heavy.heavy(n1, 3 + 5 * i, 1, 458_500, 600))
for i in range(k): f.append(heavy.heavy(n1, 6 + 5 * i, 1, 229_500, 600))
for i in range(k): f.append(heavy.heavy(n2, 3 + 5 * i, 6 + 5 * i, 458_500, 229_500))
open(out, "wb").write(b"".join(f)); print(n1, n2, len(b"".join(f)))
