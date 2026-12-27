#!/usr/bin/env python3
"""usage: memory_wiki.py TO    Files for `memory.py --files`: a first block that takes long to read, then 44 full blocks of Wikidata, each with a tiny one behind it or none.
Asks whether two lanes, which do not count tiny blocks for the window, hold twice as many large blocks as shipped. They do not hold more bytes: `../../prices/M-memory.md`."""
import pathlib
import sys

sys.dont_write_bytecode = True
sys.set_int_max_str_digits(0)
import bz2
import random

from memory import compressed, file, slow

to = pathlib.Path(sys.argv[1])
r = random.Random(5)
raw = bz2.BZ2File(pathlib.Path(__file__).resolve().parents[5] / "corpora/wikidata.bz2").read(40_000_000)
tiny = compressed(b"the last bytes that a writer had when it flushed")
first = slow(compressed(bytes(r.randrange(1, 256) for _ in range(8400))), 16 << 20)
wiki = [compressed(raw[i * 880_000 : (i + 1) * 880_000]) for i in range(44)]
(to / "wiki-tiny.bz2").write_bytes(file([first] + [x for w in wiki for x in (w, tiny)]))
(to / "wiki-only.bz2").write_bytes(file([first] + wiki))
(to / "wiki-tiny-plain.bz2").write_bytes(file([x for w in wiki for x in (w, tiny)]))
