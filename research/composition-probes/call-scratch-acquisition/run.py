"""Paired fresh-process rounds: run.py BINDIR CORPUSDIR BUILD THREADS ROUNDS OUT.tsv INPUT...
Arms base, baseAA (the same binary, copied) and cand, order rotated each round."""
import subprocess, sys

bins, corp, build, threads, rounds, out, *inputs = sys.argv[1:]
arms = ["base", "baseAA", "cand"]
with open(out, "a") as f:
    for r in range(int(rounds)):
        for name in inputs:
            for a in arms[r % 3 :] + arms[: r % 3]:
                p = subprocess.run(
                    [f"{bins}/{a}-{build}", f"{corp}/{name}.bz2", threads],
                    capture_output=True, text=True, check=True,
                )
                f.write("\t".join([build, threads, name, str(r), a, *p.stdout.split()]) + "\n")
