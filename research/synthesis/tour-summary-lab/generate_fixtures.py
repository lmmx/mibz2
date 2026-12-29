"""Deterministic generator for realistic Open-admitted structured JSON bzip2 test fixtures.

Matches Wikidata's Open block statistics from `research/cost-map/results/block-costs.tsv`
(n ~ 900 KiB/block, m/n ~ 0.10-0.16, bands ~ 2,500-4,500, rle1_runs ~ 50/blk for low-RLE
and ~350/blk for moderate-RLE), plus an adversarial periodic/short-cycle block.
"""

from __future__ import annotations

import bz2
import hashlib
import json
import random
from pathlib import Path


OUT_DIR = Path(__file__).resolve().parent / "fixtures"


def make_wikidata_like(n_bytes: int, rle_every: int, seed: int) -> bytes:
    rng = random.Random(seed)
    props = ["P31", "P279", "P17", "P131", "P569", "P570", "P106", "P21", "P27", "P625", "P856", "P18"]
    langs = ["en", "de", "fr", "es", "it", "nl", "ru", "pl", "sv", "pt"]
    adjs = ["northern", "southern", "central", "modern", "ancient", "public", "national", "regional", "historic", "minor"]
    nouns = ["village", "river", "mountain", "station", "church", "municipality", "district", "bridge", "school", "museum"]
    countries = ["Q30", "Q142", "Q145", "Q183", "Q38", "Q29", "Q159", "Q55", "Q34", "Q36"]

    buf = bytearray()
    qid = 100000
    rec = 0
    while len(buf) < n_bytes:
        qid += rng.randint(1, 7)
        rec += 1
        noun = nouns[rng.randrange(len(nouns))]
        adj = adjs[rng.randrange(len(adjs))]
        c_id = countries[rng.randrange(len(countries))]
        p1 = props[rng.randrange(len(props))]
        p2 = props[rng.randrange(len(props))]
        # Inject realistic occasional RLE1 quartets (e.g. "0000", "    ", "----") at controlled rate
        extra = ""
        if rle_every > 0 and (rec % rle_every == 0):
            ch = rng.choice(["0", " ", "-", "="])
            extra = ch * rng.randint(4, 18)
        obj = (
            f'{{"type":"item","id":"Q{qid}","labels":{{'
            f'"en":{{"language":"en","value":"{adj} {noun} {qid % 997}{extra}"}},'
            f'"de":{{"language":"de","value":"{noun} {qid % 997}"}},'
            f'"fr":{{"language":"fr","value":"{noun} {adj} {qid % 499}"}}'
            f'}},"descriptions":{{"en":{{"language":"en","value":"{noun} in {c_id}"}}}},'
            f'"claims":{{"{p1}":[{{"mainsnak":{{"snaktype":"value","property":"{p1}","datavalue":{{"value":{{"entity-type":"item","numeric-id":{rng.randint(1,99999)}}},"type":"wikibase-entityid"}}}}}}],'
            f'"{p2}":[{{"mainsnak":{{"snaktype":"value","property":"{p2}","datavalue":{{"value":"{langs[rng.randrange(len(langs))]}-{qid % 8191}","type":"string"}}}}}}]}}}}\n'
        )
        buf.extend(obj.encode("ascii"))
    return bytes(buf[:n_bytes])


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    specs = [
        ("open_wikidata_like.bz2", make_wikidata_like(1_790_000, rle_every=42, seed=20261229)),
        ("open_rle_moderate.bz2", make_wikidata_like(1_790_000, rle_every=6, seed=20261230)),
    ]
    meta = {}
    for fname, raw in specs:
        comp = bz2.compress(raw, compresslevel=9)
        p = OUT_DIR / fname
        p.write_bytes(comp)
        meta[fname] = {
            "raw_bytes": len(raw),
            "compressed_bytes": len(comp),
            "raw_sha256": hashlib.sha256(raw).hexdigest(),
            "comp_sha256": hashlib.sha256(comp).hexdigest(),
        }
        print(f"Generated {p.name}: raw={len(raw):,} B -> bz2={len(comp):,} B (ratio {len(raw)/len(comp):.2f}x)")
    (OUT_DIR / "manifest.json").write_text(json.dumps(meta, indent=2) + "\n")


if __name__ == "__main__":
    main()
