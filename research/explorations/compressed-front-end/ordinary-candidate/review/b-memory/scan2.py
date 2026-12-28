import subprocess, sys, os, itertools
from chain2 import chain, sizes
w = sys.argv[1]; env = dict(os.environ); res = []
C = [s.split() for s in """7 r r 8 r
7 r r r 8
r r r 8
7 r 8 r r
7 r r 8 r 9
7 r r r 8 r
r r r r r
7 r r r r r
7 r 8 r r 9
7 r r""".splitlines()]
for st in C:
    try: z = sizes(st)
    except AssertionError as e: print("no", st, e); continue
    nr = sum(x[1] > 9 for x in z)
    for ms in (3.2, 4.2, 9.0):
        n = f"files/e.bz2"; open(n, "wb").write(chain(st, 3.6 * (nr + 1) + 3.0, ms))
        l = [subprocess.run(["./bin/tool", "clock", w, r, n], env={**env, **e}, capture_output=True, text=True).stdout.splitlines()[1] for r, e in (("3", {"OWN": "1", "WARM": "8"}), ("15", {}))]
        print(" ".join(st), ms, "| own", l[0][:60], "| clock", l[1][:90], flush=True)
