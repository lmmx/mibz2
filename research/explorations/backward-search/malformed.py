"""Malformed-input parity: production's error beside every search route's.

    python3 malformed.py BENCH CORPUS OUTDIR > results/malformed.tsv

Each case corrupts a copy of CORPUS (one Wikidata copy) and runs `bwt_search_bench error` with
two patterns: one that makes the corrupted block a candidate (it is decoded) and one absent from
the whole file (the block is filtered unless it is a runt). The parity rule is the error's kind
and block, as production's `decode` reports them.
"""
import subprocess
import sys
from pathlib import Path

B, corpus, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
out.mkdir(parents=True, exist_ok=True)
data = bytearray(corpus.read_bytes())
blocks = []
for line in subprocess.run([B, "bits", str(corpus)], capture_output=True, text=True, check=True).stdout.splitlines():
    i, bit, end, nsyms = map(int, line.split("\t"))
    blocks.append((i, bit, end, nsyms))
big = [b for b in blocks if b[3] > 100_000]
k = big[len(big) // 2]  # a full-size block mid-file


def flip(d: bytearray, bit: int) -> bytearray:
    d = bytearray(d)
    d[bit // 8] ^= 0x80 >> (bit % 8)
    return d


def put(d: bytearray, bit: int, width: int, value: int) -> bytearray:
    d = bytearray(d)
    for j in range(width):
        b = bit + j
        v = (value >> (width - 1 - j)) & 1
        d[b // 8] = (d[b // 8] & ~(0x80 >> (b % 8))) | (v << (7 - b % 8))
    return d


cases = {
    "empty": bytearray(),
    "not_bz2": bytearray(b"PK\x03\x04") + data[4:100],
    "truncated_mid": data[: len(data) // 2],
    "truncated_end": data[:-3],
    "trailing_garbage": data + b"garbage",
    f"block_crc_flip_b{k[0]}": flip(data, k[1] + 48 + 5),
    f"orig_ptr_huge_b{k[0]}": put(data, k[1] + 81, 24, 0xFFFFFF),
    f"huffman_flip_b{k[0]}": flip(data, k[1] + (k[2] - k[1]) // 2),
    f"huffman_flip_late_b{k[0]}": flip(data, k[2] - 200),
    "stream_crc_flip": flip(data, len(data) * 8 - 40),
}
print("case\tpattern\troute\tresult")
for name, d in cases.items():
    path = out / f"{name}.bz2"
    path.write_bytes(bytes(d))
    for pat in ("\"P31\"", "Douglas Adams"):
        r = subprocess.run([B, "error", str(path), pat], capture_output=True, text=True)
        for line in r.stdout.splitlines():
            route, _, rest = line.partition("\t")
            print(f"{name}\t{pat}\t{route}\t{rest}")
        if r.returncode != 0:
            print(f"{name}\t{pat}\tHARNESS\texit {r.returncode}: {r.stderr.strip()[-200:]}")
