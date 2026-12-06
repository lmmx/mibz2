#!/usr/bin/env python3
"""Interleaved one-process-per-run timing for the frozen PROTOCOL.md. Usage: run.py BIN CORPUS_DIR OUT_DIR"""

import subprocess, sys
from pathlib import Path

ROUNDS = {"wikidata": 7, "text": 7, "runs": 15}


def main():
    binary, corp, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
    arms = subprocess.run(
        [binary, "arms"], capture_output=True, text=True, check=True
    ).stdout.split()
    for corpus, rounds in ROUNDS.items():
        path = corp / f"{corpus}.bz2"
        rows = []
        for r in range(-1, rounds):  # round -1: untimed warm-up, discarded
            k = (r + 1) % len(arms)
            order = arms[k:] + arms[:k]
            for pos, arm in enumerate(order):
                p = subprocess.run(
                    ["taskset", "-c", "2", binary, "run", arm, str(path)],
                    capture_output=True,
                    text=True,
                    check=True,
                )
                a, nbytes, wall, h, hwm = p.stdout.split()
                if r >= 0:
                    rows.append(f"{r}\t{pos}\t{a}\t{nbytes}\t{wall}\t{h}\t{hwm}")
        (out / f"{corpus}.tsv").write_text(
            "round\tpos\tarm\tbytes\twall_ns\thash\tvmhwm_kib\n" + "\n".join(rows) + "\n"
        )
        print(corpus, "done", flush=True)


if __name__ == "__main__":
    main()
