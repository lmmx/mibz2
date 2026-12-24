#!/usr/bin/env python3
"""Paired rounds of fresh-process decode_parallel calls: run.py OUT.jsonl THREADS ROUNDS DIR INPUT...

DIR holds <arm>-<build>/fresh for arms base, one, both and builds default, jcc32. Every round
runs every (build, arm) once per input, in an order rotated by round and reversed on odd rounds."""
import json
import os
import subprocess
import sys
import time

ARMS = [(b, a) for b in ("default", "jcc32") for a in ("base", "one", "both", "base2")]


def once(exe, path, threads):
    t = time.perf_counter()
    p = subprocess.Popen([exe, path, str(threads)], stdout=subprocess.PIPE)
    out = p.stdout.read()
    _, status, ru = os.wait4(p.pid, 0)
    wall = (time.perf_counter() - t) * 1e3
    p.returncode = status
    if status:
        raise SystemExit(f"{exe} {path}: status {status}")
    row = json.loads(out)
    row.update(wall_ms=wall, cpu_ms=(ru.ru_utime + ru.ru_stime) * 1e3, rss_kb=ru.ru_maxrss, minflt=ru.ru_minflt)
    return row


def main():
    out, threads, rounds, root, inputs = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4], sys.argv[5:]
    want = {}
    with open(out, "w") as f:
        for r in range(rounds):
            for path in inputs:
                order = ARMS[r % len(ARMS):] + ARMS[: r % len(ARMS)]
                for build, arm in order[::-1] if r % 2 else order:
                    exe = f"{root}/{'base' if arm == 'base2' else arm}-{build}/fresh"
                    row = once(exe, path, threads)
                    name = os.path.basename(path).removesuffix(".bz2")
                    key = (row.pop("bytes"), row.pop("hash"))
                    if want.setdefault(name, key) != key:
                        raise SystemExit(f"{name} {build} {arm}: output differs")
                    f.write(json.dumps(dict(round=r, input=name, build=build, arm=arm, threads=threads, **row)) + "\n")
                    f.flush()


if __name__ == "__main__":
    main()
