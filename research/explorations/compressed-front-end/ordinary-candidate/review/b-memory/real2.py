"""real2.py WORKERS RUNS LAYOUT.json..: like real.py for a flow {setup, blocks}"""
import json, sys, subprocess, os, made2
w, n = sys.argv[1:3]
for f in sys.argv[3:]:
    x = json.load(open(f)); v = [tuple(b) for b in x["blocks"]]; d, left, ms = made2.fill(v, x["setup"]); o = f[:-5] + ".bz2"; open(o, "wb").write(d)
    r = subprocess.run(["./bin/tool", "clock", w, n, o], env={**os.environ, "ALL": "1"}, capture_output=True, text=True).stdout.splitlines()[-3:]
    print("clock", w, len(d), "short of", left, f"padded {ms:.1f} ms"); print("\n".join(r), flush=True)
