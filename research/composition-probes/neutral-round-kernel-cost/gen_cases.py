"""Drive the committed Python reference (observable_recompression_check.run, itinerary bands) with a
splitmix64 bipartition stream that the Rust kernel replays exactly, and write one case a line:
name|perm|labels|policy|seed|R|D|prods|fb."""
import contextlib, io, os, random, sys
J = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../docs/journal/2026-12-08-routing-and-spelling")
sys.path.insert(0, os.path.abspath(J))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as orc
    import recompression_check as rc
    from binary_family_check import Lk

M64 = (1 << 64) - 1
class SplitMix:
    def __init__(self, seed): self.s = seed
    def random(self):
        self.s = (self.s + 0x9E3779B97F4A7C15) & M64
        z = self.s
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & M64
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & M64
        z ^= z >> 31
        return (z >> 11) * 2.0 ** -53

cases = {}
for M in (16, 32, 64): cases[f"two-storey-M{M}"] = orc.perm_input(orc.two_storey(M))
for k in (4, 8, 12, 16): cases[f"tiers-k{k}"] = orc.tier_double(k)
cases["L25"] = orc.bwt_input(Lk(25)); cases["rotation-k21"] = orc.bwt_input(orc.rotation(21))
C = rc.corpus()
for name in ("random binary 800", "Fibonacci 610", "Thue-Morse 1024", "journal text 2500", "periodic+noise 1500"):
    cases[name.replace(" ", "-")] = orc.bwt_input(C[name])
cases["compounding-c9b36a35"] = orc.bwt_input(tuple([2]*9 + [1]*36 + [0]*35))
R = random.Random(15)
for i in range(40):
    n = R.randint(2, 300); s = R.randint(2, 5)
    col = tuple(R.randrange(s) for _ in range(n)) if i % 2 else tuple(sorted(R.randrange(s) for _ in range(n // 3)) + [R.randrange(s) for _ in range(n - n // 3)])
    cases[f"random-{i}-n{n}-s{s}"] = orc.bwt_input(col)

pols = sys.argv[2].split(",") if len(sys.argv) > 2 else ["c1", "stretch", "full"]
tries = int(sys.argv[3]) if len(sys.argv) > 3 else 16
with open(sys.argv[1], "w") as out:
    for name, (perm, lab) in cases.items():
        for pol in pols:
            seed = 1000 + len(name) * 7 + pols.index(pol)
            o = orc.run(perm, lab, "itin", pol, SplitMix(seed), tries=tries)
            out.write("|".join([name, ",".join(map(str, perm)), ",".join(map(str, lab)), pol, str(seed), str(o["R"]),
                                ",".join(map(str, o["D"])), str(o["prods"]), str(o["fb"]), str(tries)]) + "\n")
            out.flush()
            print(name, pol, o["R"], sum(o["D"]), o["prods"], o["fb"], flush=True)
