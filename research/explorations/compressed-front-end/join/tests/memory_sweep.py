#!/usr/bin/env python3
"""usage: memory_sweep.py TO [KIND:BLOCKS ..]    Files of so many blocks of a kind, for `memory.py --files`: what do pairs hold beside, and when is it within 5%?

Without KIND:BLOCKS, those of `../../prices/N-memory-forecast.md`. Figures: `../results/memory-sweeps`. The kinds are those that hold the most, each for a reason of its own:
symbols (nz, b64, m18), plans (threes4, ab, fours9, q), both (dna), and the corpora's own blocks again and again (wiki, h06, text)."""
import base64
import bz2
import pathlib
import random
import sys

sys.dont_write_bytecode = True
sys.set_int_max_str_digits(0)
from made_files import bits, file

ROOT = pathlib.Path(__file__).resolve().parents[5]
r = random.Random(11)


def whole(raw):
    s = bits(bz2.compress(raw, 9))
    return s[32 : s.rindex(f"{0x177245385090:048b}")]


def runs(letters, n, times):
    return b"".join(bytes([97 + r.randrange(letters)]) * times for _ in range(n))


def corpus(path):
    return lambda i: bz2.BZ2File(ROOT / path).read(8 * 890_000)[i * 890_000 : (i + 1) * 890_000]


biased = lambda p: (lambda i: bytes(98 if r.random() < p else 97 for _ in range(889_000)))
KINDS = {
    "b64": lambda i: base64.encodebytes(r.randbytes(660_000))[:889_000],
    "nz": lambda i: bytes(r.randrange(1, 256) for _ in range(890_000)),
    "q": lambda i: runs(60, 175_000, 4),
    "m18": lambda i: runs(18, 890_000, 1),
    "m8": lambda i: runs(8, 890_000, 1),
    "twos": lambda i: runs(60, 440_000, 2),
    "dna": lambda i: runs(4, 890_000, 1),
    "ab": lambda i: runs(2, 890_000, 1),
    "threes": lambda i: runs(40, 296_000, 3),
    "threes4": lambda i: runs(6, 296_000, 3),
    "fours9": lambda i: runs(9, 175_000, 4),
    "b20": biased(0.2),
    "b10": biased(0.1),
    "text": corpus("corpora/other/text.bz2"),
    "wiki": corpus("corpora/wikidata.bz2"),
    "h06": corpus("target/cfe-join/in/h06.bz2"),
}
WANTED = [f"{k}:{n}" for k in KINDS for n in (80, 128, 224)]


def main():
    to = pathlib.Path(sys.argv[1])
    to.mkdir(parents=True, exist_ok=True)
    made = {}
    for what in sys.argv[2:] or WANTED:
        kind, n = what.split(":")
        if kind not in made:
            made[kind] = [whole(KINDS[kind](i)) for i in range(4)]
        (to / f"{kind}-{n}.bz2").write_bytes(file([made[kind][i % 4] for i in range(int(n))]))


main()
