#!/usr/bin/env python3
"""Paired rounds of the four arms (INVESTIGATION.md, frozen rules): one child per arm per round,
order shuffled with random.Random(20261207 * 1000 + round); raw rows to stdout as JSON lines."""
import json, random, subprocess, sys

def main():
    binary, corpus, expected, threads, rounds = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5])
    arms = ["real", "bytes", "sumC", "sumR"]
    for r in range(rounds):
        order = arms[:]
        random.Random(20261207 * 1000 + r).shuffle(order)
        for i, a in enumerate(order):
            out = subprocess.run([binary, corpus, str(threads), a, expected], check=True,
                                 capture_output=True, text=True).stdout
            row = json.loads(out.strip().splitlines()[-1])
            row.update(round=r, position=i, loadavg=open("/proc/loadavg").read().split()[0])
            print(json.dumps(row), flush=True)

if __name__ == "__main__":
    main()
