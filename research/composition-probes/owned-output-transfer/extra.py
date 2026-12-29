"""Make a known-prefix relocation stressor without recompressing its blocks."""

import sys
from pathlib import Path

root = Path(sys.argv[1])
for suffix in (".bz2", ".raw"):
    with (root / ("lead" + suffix)).open("wb") as out:
        for name in ["logs", "compact", "compact"]:
            out.write((root / (name + suffix)).read_bytes())
import bz2

for ext in ["bz2", "raw"]:
    payload = b"Z" * 31
    if ext == "bz2":
        payload = bz2.compress(payload)
    (root / ("decoy." + ext)).write_bytes((root / ("logs." + ext)).read_bytes() + payload * 256)
