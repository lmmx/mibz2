import sys, time
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, ".")
import numpy as np, blocks as B, openmirror as OM
for i in map(int, sys.argv[1:]):
    t0 = time.time()
    b = B.load(i)
    o = OM.build(b.L, b.p, 16)
    t1 = time.time()
    out, steps = OM.open_chase(o)
    ok = out == b.T.tobytes()
    print(i, "n", b.n, "m", o["m"], "bands", len(o["bands"]), "final_nodes", o["final_nodes"], "steps", o["steps"],
          "tour_steps", steps, "T_ok", ok, f"build {t1-t0:.1f}s chase {time.time()-t1:.1f}s", flush=True)
