"""Stream trustworthy column inputs into a local fixture. Run at repo root."""
import csv
import hashlib
import json
from pathlib import Path
import struct
import sys

sys.path.insert(0, "research/explorations/ground-up-decoder")
import bz  # noqa: E402

directory = Path(sys.argv[1])
with open("research/cost-map/results/all-corpora-blocks.tsv") as source:
    rows = [r for r in csv.DictReader(source, delimiter="\t") if r["corpus"] == "wikidata"]
i = 0
for window in json.loads((directory / "wikidata.json").read_text())["windows"]:
    data = (directory / (window["name"] + ".bin")).read_bytes()
    assert hashlib.sha256(data).hexdigest() == window["sha256"]
    starts = bz.find_blocks(data)
    assert len(starts) >= window["blocks"]
    for start in starts[:window["blocks"]]:
        b = bz.decode_block(data, start)
        r = rows[i]
        values = [int(r[k]) for k in ("block", "orig_ptr", "n", "huff_syms")]
        assert values == [i, b["orig"], len(b["L"]), b["nsym"]], (values, b["nsym"])
        sys.stdout.buffer.write(struct.pack("<6I", i, b["orig"], len(b["L"]), b["crc"],
                                            int(r["is_open_10t"]), int(r["out_bytes"])))
        sys.stdout.buffer.write(b["L"].tobytes())
        i += 1
assert i == len(rows) == 431
