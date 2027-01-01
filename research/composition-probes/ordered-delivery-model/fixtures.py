"""Fixture construction and untimed structural covariates."""
import bz2
import hashlib
import json
from pathlib import Path
import subprocess as sp

BENCH = "21f17ee6f953542e4b5af5fb3642739f47c90245"
INPUT = Path("work/inputs")
DATA = Path("data")
STOCK = Path("work/stock/target/release/examples/probe")
TRAIN = ("early", "c01")
TEST = ("c03", "c07")


def sha(data):
    return hashlib.sha256(data).hexdigest()


def feed(name):
    return [INPUT / (name + ".blocks.bz2"), INPUT / (name + ".raw")]


def materialize():
    INPUT.mkdir(exist_ok=True, parents=True)
    files = []
    for i in range(6):
        files.append(f"windows/wikidata-20261019/w{i:02}.bin")
    for name in ("c01", *TEST):
        files.append(f"prefix/wikidata-20261214/{name}.bin")
    paths = []
    for path in files:
        p = INPUT / Path(path).name
        p.write_bytes(sp.check_output(["git", "show", BENCH + ":" + path])[:6 << 20])
        paths.append(p)
    sp.run(["../../../target/release/examples/windows", INPUT, *paths], check=True)
    feed("early")[0].write_bytes(b"".join(feed(f"w{i:02}")[0].read_bytes() for i in range(6)))


def block_size(src, start, end):
    # Independent libbzip2 oracle on one original block, with a one-block trailer.
    hi = (end + 7) // 8
    n = end - start
    block = int.from_bytes(src[start // 8:hi], "big") >> (8 * hi - end)
    block &= (1 << n) - 1
    crc = (block >> (n - 80)) & 0xffffffff
    packet = (block << 80) | (0x177245385090 << 32) | crc
    bits = (packet << (-n % 8)).to_bytes((n + 87) // 8, "big")
    return len(bz2.decompress(b"BZh9" + bits))


def prepare():
    DATA.mkdir(exist_ok=True)
    result = {}
    for name in (*TRAIN, *TEST):
        path, raw = feed(name)
        src = path.read_bytes()
        oracle = bz2.decompress(src)
        raw.write_bytes(oracle)
        spans = sp.check_output([STOCK, path, raw, "shape"], text=True)
        blocks = []
        for line in spans.splitlines():
            i, start, end = map(int, line.split())
            assert i == len(blocks)
            blocks.append([start, end, block_size(src, start, end)])
        assert sum(b[2] for b in blocks) == len(oracle)
        result[name] = dict(compressed=sha(src), decoded=sha(oracle), blocks=blocks)
    path = DATA / "shapes.json"
    if path.exists():
        assert result == json.loads(path.read_text())
    else:
        path.write_text(json.dumps(result, sort_keys=True) + "\n")


if __name__ == "__main__":
    materialize()
    prepare()
