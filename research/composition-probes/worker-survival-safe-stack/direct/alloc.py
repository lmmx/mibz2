"""Separate, instrumented allocator diagnostic, never a timing source."""
import argparse
import os
import re
import subprocess as sp

from geometry import TMP
from fixtures import path, ref


def probe(arm, route, label):
    exe = TMP / arm / "worker"
    env = {**os.environ, "LD_PRELOAD": "/lib/x86_64-linux-gnu/libmemusage.so"}
    r = sp.run([exe, route, path(label)], capture_output=True, env=env, check=True, text=True)
    _, _, length, folded = map(int, r.stdout.split())
    file, times = ref(label)
    assert length == file.stat().st_size * times
    plain = re.sub(r"\x1b\[[0-9;]+m", "", r.stderr)
    summary = re.search(r"heap total: (\d+), heap peak: (\d+), stack peak: (\d+)", plain)
    assert summary, plain[:600]
    fields = [arm, route, label, length, folded, *summary.groups()]
    for kind in ("malloc", "realloc", "calloc"):
        hit = re.search(rf"{kind}\|\s+(\d+)\s+(\d+)\s+(\d+)", plain)
        assert hit and hit.group(3) == "0", plain[:600]
        fields.extend(hit.groups()[:2])
    print(*fields, sep="\t", flush=True)
    return folded


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("arms", nargs="+")
    p.add_argument("--route", default="direct")
    p.add_argument("--data", default="wikidata_x4")
    args = p.parse_args()
    print("arm route data length fold requested peak stack malloc malloc_B realloc realloc_B calloc calloc_B".replace(" ", "\t"))
    assert len({probe(a, args.route, args.data) for a in args.arms}) == 1
