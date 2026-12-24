"""whole-corpus pass of census.py without LZ77 (vectorised parts only)"""
import json, sys, time
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-tour")
import census as C
import blocks as B
t = time.time()
with open(sys.argv[1], "w") as f:
    for i in B.ids():
        f.write(json.dumps(C.census(i, do_lz=False)) + "\n")
        f.flush()
print("secs", time.time() - t)
