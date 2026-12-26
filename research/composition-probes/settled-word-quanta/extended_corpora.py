"""F32. Apply the F27 and F30 controls to the remaining pinned block fixtures."""

from direct import C04
from lab import HERE
from latest import CORPORA as EARLIER

CORPORA = {**EARLIER, "c04": C04[-2:]}
for i in range(4):
    key = f"c{i:02}"
    manifest = HERE / f"results/f{26 - 3 * i}/fixture-{key}.txt"
    (a, _, first), (b, _, second) = [
        line.split() for line in manifest.read_text().splitlines()[-2:]
    ]
    assert (a, b) == (key + ".bz2", key + ".raw") and len(first) == len(second) == 64
    CORPORA[key] = (first, second)
