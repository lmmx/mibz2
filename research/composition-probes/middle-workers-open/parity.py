"""Untimed output parity on a checkout with the candidate patches applied."""

import argparse
import bz2
import hashlib
import json
import os
from pathlib import Path
import subprocess

import score


def check(ab, wikidata):
    m = score.PLAN["measure"]
    for file, digest in m["files"].items():
        path = wikidata if file == "corpora/wikidata.bz2" else score.ROOT / file
        corpus = Path(file).stem
        data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"unregistered compressed input {file}")
        output = bz2.decompress(data)
        oracle = hashlib.sha256(output).hexdigest()
        expected = ("", len(output), oracle, score.HASHES[corpus])
        for t in m["threads"]:
            for arm in m["arms"]:
                raw = subprocess.check_output(
                    [ab, "child", arm, str(t), str(path)],
                    env={**os.environ, "AB_SHA256": "1"},
                )
                result = json.loads(raw)
                got = tuple(result[k] for k in ("err", "out", "sha256", "hash"))
                if got != expected:
                    raise ValueError(f"{file} {arm} {t}T: {got} != {expected}")
        print(f"{corpus} {len(output)} {oracle}", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ab", type=Path)
    parser.add_argument("wikidata", type=Path)
    args = parser.parse_args()
    check(args.ab, args.wikidata)
