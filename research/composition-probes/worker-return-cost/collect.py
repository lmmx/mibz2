"""Interleaved stock and diagnostic snapshots. Never use profile clocks for qualification."""

import gzip
import json
import subprocess
import sys
from hashlib import sha256
from pathlib import Path

from physical import HASHES


def collect(work):
    dest = work / "traces"
    dest.mkdir()
    with (dest / "calls.jsonl").open("x") as f:
        for i in range(10):
            for layout in "DJ" if i % 2 == 0 else "JD":
                base = work / ("base/target" if layout == "D" else "J")
                timed = work / ("time" + layout)
                inputs = list(HASHES) if i == 0 else ["wikidata", "wikidata-h06"]
                for corpus in inputs:
                    for rooted in [base, timed] if i % 2 else [timed, base]:
                        ab = rooted / "release/examples/ab"
                        src = work / "corpus" / (corpus + ".bz2")
                        p = subprocess.run(
                            [ab, "child", "mibz2", "10", src], capture_output=True, check=True
                        )
                        info = json.loads(p.stdout)
                        assert info["hash"] == HASHES[corpus] and not info["err"]
                        if rooted == timed:
                            path = dest / f"{layout}-{corpus}-{i}.gz"
                            path.write_bytes(gzip.compress(p.stderr, mtime=0))
                        info.update(
                            corpus=corpus,
                            layout=layout,
                            trial=i,
                            traced=rooted == timed,
                            binary=sha256(ab.read_bytes()).hexdigest(),
                        )
                        print(json.dumps(info, sort_keys=True), file=f, flush=True)


if __name__ == "__main__":
    collect(Path(sys.argv[1]))
