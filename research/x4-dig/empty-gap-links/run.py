"""run.py OUT ROUNDS WORKERS CALLS ARM=BIN[:ENV=V,...] ...: paired interleaved rounds. Each round
runs every arm once, in a rotated order, as a fresh process: one untimed warm call, then CALLS
timed calls; the process's median call is its sample. Appends JSON lines to OUT."""
import json, os, subprocess, sys, statistics
out, rounds, workers, calls = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4]
arms = []
for spec in sys.argv[5:]:
    name, rest = spec.split("=", 1)
    parts = rest.split(":")
    env = dict(kv.split("=", 1) for kv in parts[1:])
    arms.append((name, parts[0], env))
corpus = os.path.join(os.path.dirname(__file__), "../../../corpora/wikidata.bz2")
with open(out, "a") as f:
    for r in range(rounds):
        order = arms[r % len(arms):] + arms[:r % len(arms)]
        for name, binary, env in order:
            e = dict(os.environ, WARM="1", **env)
            res = subprocess.run([binary, corpus, "4", workers, calls], env=e, capture_output=True, text=True, timeout=600)
            rows = [json.loads(l) for l in res.stdout.splitlines() if l.startswith("{")]
            if len(rows) != int(calls):
                print("FAIL", name, res.stderr[-500:], file=sys.stderr); continue
            med = {k: statistics.median(x[k] for x in rows) for k in ("api_ms", "core_ms", "user_ms", "sys_ms", "minflt")}
            med.update(arm=name, round=r, workers=int(workers))
            f.write(json.dumps(med) + "\n"); f.flush()
            print(r, name, f"api {med['api_ms']:.1f} core {med['core_ms']:.1f}", flush=True)
