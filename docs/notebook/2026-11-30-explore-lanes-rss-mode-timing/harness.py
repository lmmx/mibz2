"""Run the four cells of rule.txt: {base, lanes} x {fast, slow drain}, 24 shuffled rounds."""

import json, os, random, subprocess, sys

ab = {"base": sys.argv[1], "lanes": sys.argv[2]}
x4, out, rounds = sys.argv[3], sys.argv[4], int(sys.argv[5]) if len(sys.argv) > 5 else 24
cells = [(a, d) for a in ab for d in ("fast", "slow")]
rng = random.Random(20261130)
with open(out, "a") as f:
    for r in range(rounds):
        order = cells[:]
        rng.shuffle(order)
        for arm, drain in order:
            env = dict(os.environ)
            env.pop("AB_SHA256", None)
            if drain == "slow":
                env["AB_SHA256"] = "1"
            p = subprocess.run(
                ["taskset", "-c", "1", ab[arm], "child", "mibz2-workers-lazy", "1", x4],
                env=env,
                capture_output=True,
                text=True,
                check=True,
            )
            rec = json.loads(p.stdout.strip().splitlines()[-1])
            rec.update(round=r, arm=arm, drain=drain)
            f.write(json.dumps(rec) + "\n")
            f.flush()
