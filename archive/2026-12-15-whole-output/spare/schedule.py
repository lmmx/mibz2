"""Deterministic request and prefix accounting from the existing Rust census. No timing."""
import csv
import hashlib
from pathlib import Path
import sys


ROWS = "research/composition-probes/pool-output-writeback-bounds/blocks_x4.tsv"
DIGEST = "683ced45ff891f178463cfc46077303416e90c311cb93786c8fed341307fc608"


def epochs(sizes, compressed, step=32 << 20):
    cap = min(24 * compressed, len(sizes) << 20, 1 << 30)
    end = min(cap, step, max(1 << 20, 4 * compressed))
    i = at = 0
    while True:
        start = i
        while i < len(sizes) and at + sizes[i] <= end:
            at += sizes[i]
            i += 1
        yield i - start, at, end
        if i == len(sizes):
            break
        need = sizes[i]
        if need > cap - at:
            raise ValueError("speculative bound exceeded")
        end = min(cap, at + max(need, min(step, at + need)))


def main(path):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != DIGEST:
        raise ValueError("wrong census")
    rows = list(csv.DictReader(data.decode().splitlines(), delimiter="\t"))
    if [int(r["block"]) for r in rows] != list(range(1724)):
        raise ValueError("wrong block sequence")
    sizes = [int(r["decoded"]) for r in rows]
    if sum(sizes) != 838800784 or sizes != sizes[:431] * 4:
        raise ValueError("wrong output")
    for copies in [1, 4]:
        result = list(epochs(sizes[:431 * copies], 11854933 * copies))
        _, written, reserved = result[-1]
        expected = {1: (7, 209700196, 233354628), 4: (26, 838800784, 866055216)}
        if (len(result), written, reserved) != expected[copies]:
            raise ValueError("unexpected growth schedule")
        print(f"x{copies}   epochs={len(result)}   used={written}   last_request={reserved}")


if __name__ == "__main__":
    main(Path(sys.argv[1] if len(sys.argv) > 1 else ROWS))
