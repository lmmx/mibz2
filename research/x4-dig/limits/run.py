"""Paired, interleaved arm runner (research only). Each arm is one process per round of the
outer loop; arm order is rotated each outer round. Each process times ROUNDS calls and
we keep calls 1.. (call 0 discarded as warm-up). Prints one JSON line per timed call.

usage: python3 -B run.py OUT.jsonl BIN_DIR_LABEL=PATH,... OUTER ROUNDS WORKERS ARM=ENV[;ENV]...
"""
import json, os, subprocess, sys, time, re
out, builds, outer, rounds, workers = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), int(sys.argv[5])
arms = []
for a in sys.argv[6:]:
    name, _, env = a.partition("=")
    arms.append((name, dict(kv.split(":", 1) for kv in env.split(";") if kv)))
builds = [b.split("=", 1) for b in builds.split(",")]
corpus = os.environ.get("CORPUS", "/home/user/mibz2/corpora/wikidata.bz2")
with open(out, "a") as f:
    for o in range(outer):
        order = arms[o % len(arms):] + arms[:o % len(arms)]
        for bname, bpath in builds:
            for name, env in order:
                e = dict(os.environ); e.update(env)
                r = subprocess.run([bpath, corpus, "4", str(workers), str(rounds)], env=e, capture_output=True, text=True)
                if r.returncode != 0:
                    print("FAIL", bname, name, r.stderr[-500:], flush=True); continue
                cur = None
                rows = []
                for line in r.stdout.splitlines():
                    if line.startswith("round "):
                        t = line.split()
                        cur = {"build": bname, "arm": name, "outer": o, "call": int(t[1]), "workers": workers}
                        for k, v in zip(t[2::2], t[3::2]):
                            cur[k] = float(v)
                        cur["core_ms"] = cur["user_ms"] + cur["sys_ms"]
                        cur["stages"] = {}
                        if cur["call"] > 0:
                            rows.append(cur)
                    elif line.strip().startswith("stage ") and cur is not None:
                        t = line.split()
                        cur["stages"][t[1]] = float(t[3])
                for row in rows:
                    f.write(json.dumps(row) + "\n")
                f.flush()
                print(o, bname, name, "done", flush=True)
