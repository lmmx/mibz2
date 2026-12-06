#!/usr/bin/env python3
"""Isolated-process VmHWM sweep across thread counts t in {1, 4, 8, 10, 12}."""
import os
import re
import subprocess
import sys


def main():
    binary = sys.argv[1]
    corpus = sys.argv[2]
    out_tsv = sys.argv[3]
    arms = sys.argv[4].split(",")
    threads_list = [1, 4, 8, 10, 12]

    os.makedirs(os.path.dirname(out_tsv), exist_ok=True)
    with open(out_tsv, "w") as f:
        f.write("corpus\tthreads\tarm\tvmhwm_kib\topen_heap_kib\tedges_kib\town_tape_kib\tshared_u16_kib\twall_ms\n")
        for t in threads_list:
            for arm in arms:
                cmd = [binary, "one", arm, corpus, "--threads", str(t)]
                res = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, check=True)
                line = res.stdout.strip()
                m = {k: v for k, v in re.findall(r"(\w+)=([^\s]+)", line)}
                f.write(
                    f"{os.path.basename(corpus)}\t{t}\t{arm}\t{m.get('vmhwm_kib','0')}\t"
                    f"{m.get('open_heap_kib','0')}\t{m.get('edges_kib','0')}\t"
                    f"{m.get('own_tape_kib','0')}\t{m.get('shared_u16_kib','0')}\t{m.get('wall_ms','0')}\n"
                )
                f.flush()
                print(
                    f"[{os.path.basename(corpus)} t={t:>2}] {arm:<24} VmHWM={int(m.get('vmhwm_kib','0')):>7,} KiB "
                    f"open_heap={m.get('open_heap_kib','0'):>6} KiB edges={m.get('edges_kib','0'):>6} KiB "
                    f"tape={m.get('own_tape_kib','0'):>5} KiB sh16={m.get('shared_u16_kib','0'):>5} KiB",
                    flush=True,
                )


if __name__ == "__main__":
    main()
