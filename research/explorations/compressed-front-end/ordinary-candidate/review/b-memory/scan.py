import subprocess, sys, os
from chain import chain
w = sys.argv[1]; env = dict(os.environ)
for k in (3, 6):
    for ms in (2.5, 3.0, 3.6, 4.5):
        n = f"files/c{k}-{ms}.bz2"; open(n, "wb").write(chain(k, 3.6 * (k + 1) + 2.0, ms))
        for own in (True, False):
            e = {**env, "WARM": "10"};
            if own: e["OWN"] = "1"
            print("own  " if own else "clock", subprocess.run(["./bin/tool", "clock", w, "3" if own else "15", n], env=e, capture_output=True, text=True).stdout.splitlines()[1], flush=True)
