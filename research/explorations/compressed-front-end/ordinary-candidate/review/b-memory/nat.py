"""nat.py OUT SEED BLOCKS: one-block streams of the corpora in a random order, of random lengths"""
import bz2, random, sys, functools
@functools.lru_cache(None)
def data(n): return bz2.BZ2File(f"/home/user/mibz2/corpora/{n}.bz2").read(20_000_000)
g = random.Random(int(sys.argv[2])); f = []
for _ in range(int(sys.argv[3])):
    n = g.choice(["wikidata", "wikidata", "other/rustc", "other/cargo", "other/text", "other/records", "other/runs"]); d = data(n)
    m = g.choice([880_000, g.randint(400_000, 890_000), g.randint(600_000, 890_000)]); at = g.randrange(max(1, len(d) - m)); f.append(bz2.compress(d[at:at + m], 9))
open(sys.argv[1], "wb").write(b"".join(f))
