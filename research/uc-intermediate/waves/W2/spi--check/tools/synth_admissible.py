"""spi--check: case 36, an Open-admissible (1/64 <= r/n < 0.21, n = 900,000, single cycle) valid block that carries the
comma-dense section of case 33 (random 1-3 letter words over 'ab') followed by 700,000 B of low-entropy filler, so that
the root frame of the forward walk still holds ~26K root cells. Appends case 36 to DIR/synth/manifest.tsv.
usage: python3 tools/synth_admissible.py DIR
"""
import os, random, sys
import numpy as np
sys.path.insert(0, os.path.dirname(__file__))
import synth_check as SC  # noqa: E402  (functions only)

rng = random.Random(23)
parts, tot = [], 0
while tot < 200000:
    w = bytes(rng.choice(b"ab") for _ in range(rng.randint(1, 3))) + b","
    parts.append(w); tot += len(w)
filler = b"".join(bytes([c]) * rng.randint(40, 400) for c in (rng.choice(b"xyz") for _ in range(4000)))
t = (b"".join(parts)[:200000] + filler)[:900000]
L, p = SC.block_from_text(t)
T = SC.ref_decode(L, p)
assert T == t
d = os.path.join(sys.argv[1], "synth")
open(os.path.join(d, "b0036.L"), "wb").write(L)
open(os.path.join(d, "b0036.T"), "wb").write(T)
Lb = np.frombuffer(L, np.uint8)
r = 1 + int((np.diff(Lb.astype(np.int16)) != 0).sum())
man = [l for l in open(os.path.join(d, "manifest.tsv")).read().splitlines() if not l.startswith("36\t")]
# keep cases 30-35 if synth_overflow.py was run
man.append(f"36\t36\t{len(L)}\t{p}\t0\t{r}\t0")
open(os.path.join(d, "manifest.tsv"), "w").write("\n".join(man) + "\n")
print(f"case 36: n {len(L)} p {p} r {r} r/n {r/len(L):.4f} (Open admission needs 1/64 <= r/n < 0.21) T==text {T == t}")
