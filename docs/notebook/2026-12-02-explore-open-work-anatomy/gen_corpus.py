#!/usr/bin/env python3
"""Generate deterministic OpenCells-regime .bz2 fixtures matching real Wikidata geometry."""

import bz2
import hashlib
import json
import os
import sys


class Lcg:
    def __init__(self, seed: int):
        self.s = seed & 0xFFFFFFFFFFFFFFFF

    def next_u64(self) -> int:
        self.s = (self.s * 6364136223846793005 + 1442695040888963407) & 0xFFFFFFFFFFFFFFFF
        return self.s

    def pick(self, seq):
        return seq[(self.next_u64() >> 16) % len(seq)]

    def rand_int(self, lo: int, hi: int) -> int:
        return lo + ((self.next_u64() >> 16) % (hi - lo + 1))


LANGS = [
    "en",
    "fr",
    "de",
    "es",
    "it",
    "pt",
    "ru",
    "nl",
    "pl",
    "sv",
    "ja",
    "zh",
    "ar",
    "uk",
    "cs",
    "ca",
    "fi",
    "no",
    "da",
    "hu",
]
PROPS = ["P31", "P279", "P17", "P131", "P625", "P569", "P570", "P106", "P27", "P21"]
WORDS = [
    "municipality",
    "village",
    "commune",
    "river",
    "mountain",
    "species",
    "album",
    "film",
    "journal",
    "article",
    "scholar",
    "politician",
    "writer",
    "painter",
    "district",
    "province",
    "region",
    "republic",
    "kingdom",
    "station",
    "church",
    "bridge",
    "museum",
    "university",
    "institute",
    "society",
    "northern",
    "southern",
    "eastern",
    "western",
    "central",
    "upper",
    "lower",
    "national",
    "historic",
]
DESCS = [
    "municipality in France",
    "village in Poland",
    "human settlement in Germany",
    "scientific article published in 2018",
    "species of insect",
    "commune in Italy",
    "wikimedia disambiguation page",
    "association football player",
    "river in Russia",
    "mountain in Switzerland",
    "taxon of flowering plants",
    "railway station in Japan",
]
SN_HASHES = [f"{i:040x}" for i in range(1000, 1120)]


def make_entity(rng: Lcg, qid: int, high_entropy_hash: bool) -> bytes:
    n_langs = rng.rand_int(6, 12)
    base_name = f"{rng.pick(WORDS).title()} {rng.pick(WORDS)}"
    if rng.rand_int(0, 3) == 0:
        base_name += f" {rng.rand_int(1, 99)}"
    labels = {}
    descriptions = {}
    for idx in range(n_langs):
        lang = LANGS[idx % len(LANGS)]
        labels[lang] = {"language": lang, "value": base_name}
        descriptions[lang] = {"language": lang, "value": rng.pick(DESCS)}
    claims = {}
    n_props = rng.rand_int(4, 7)
    for idx in range(n_props):
        prop = PROPS[idx % len(PROPS)]
        target_q = rng.rand_int(1, 20000)
        h = (
            f"{rng.next_u64():016x}{rng.next_u64():016x}{rng.next_u64():08x}"
            if high_entropy_hash
            else rng.pick(SN_HASHES)
        )
        claims[prop] = [
            {
                "mainsnak": {
                    "snaktype": "value",
                    "property": prop,
                    "hash": h,
                    "datavalue": {
                        "value": {
                            "entity-type": "item",
                            "numeric-id": target_q,
                            "id": f"Q{target_q}",
                        },
                        "type": "wikibase-entityid",
                    },
                    "datatype": "wikibase-item",
                },
                "type": "statement",
                "id": f"Q{qid}${prop}-{idx:02d}",
                "rank": "normal",
            }
        ]
    obj = {
        "type": "item",
        "id": f"Q{qid}",
        "labels": labels,
        "descriptions": descriptions,
        "claims": claims,
        "lastrevid": 1500000000 + qid * 17,
        "modified": f"2026-11-{(qid % 28) + 1:02d}T{qid % 24:02d}:{(qid * 7) % 60:02d}:00Z",
    }
    return (json.dumps(obj, separators=(",", ":")) + "\n").encode("ascii")


def build_raw(seed: int, n_blocks: int, high_entropy_hash: bool) -> bytes:
    rng = Lcg(seed)
    chunks = []
    total = 0
    qid = 10000
    target_bytes = n_blocks * 900_000
    while total < target_bytes:
        line = make_entity(rng, qid, high_entropy_hash)
        chunks.append(line)
        total += len(line)
        qid += 1
    return b"".join(chunks)


def write_fixture(path: str, data: bytes):
    with open(path, "wb") as f:
        f.write(data)
    h = hashlib.sha256(data).hexdigest()
    dec = bz2.decompress(data)
    dh = hashlib.sha256(dec).hexdigest()
    print(
        f"{os.path.basename(path):26s}: comp={len(data):8d} raw={len(dec):9d} ratio={len(dec) / len(data):5.2f}x comp_sha256={h[:16]} raw_sha256={dh[:16]}"
    )


def main():
    out_dir = sys.argv[1] if len(sys.argv) > 1 else "target/explore-corpora"
    os.makedirs(out_dir, exist_ok=True)

    # 1. Low r/n (~0.06-0.10, lazy_counts_admit, mirrors primary Wikidata ~17x ratio)
    raw_low = build_raw(0x57494B49_00000001, 12, high_entropy_hash=False)
    write_fixture(os.path.join(out_dir, "open_low_rn.bz2"), bz2.compress(raw_low, compresslevel=9))

    # 2. Same 12 low-r/n blocks interleaved with 12 short <1 KiB multistream runts
    rng_r = Lcg(0x52554E54_00000002)
    parts = []
    pos = 0
    r_idx = 0
    while pos < len(raw_low):
        blk = raw_low[pos : pos + 900_000]
        pos += 900_000
        parts.append(bz2.compress(blk, compresslevel=9))
        if pos < len(raw_low):
            runt = make_entity(rng_r, 9000000 + r_idx, high_entropy_hash=False)[:320]
            parts.append(bz2.compress(runt, compresslevel=9))
            r_idx += 1
    write_fixture(os.path.join(out_dir, "open_low_rn_runts.bz2"), b"".join(parts))

    # 3. Mid r/n (~0.15-0.19, exercises within_cap & denser Open blocks)
    raw_mid = build_raw(0x57494B49_44415441, 12, high_entropy_hash=True)
    write_fixture(os.path.join(out_dir, "open_mid_rn.bz2"), bz2.compress(raw_mid, compresslevel=9))


if __name__ == "__main__":
    main()
