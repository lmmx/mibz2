#!/usr/bin/env python3
"""Generate deterministic Open-regime, real-repo crossover, and guard .bz2 corpora."""

import bz2
import glob
import hashlib
import json
import os
import sys


class Lcg:
    """Deterministic 64-bit linear congruential generator."""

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
    "en", "fr", "de", "es", "it", "pt", "ru", "nl", "pl", "sv",
    "ja", "zh", "ar", "uk", "cs", "ca", "fi", "no", "da", "hu",
]
PROPS = ["P31", "P279", "P17", "P131", "P625", "P569", "P570", "P106", "P27", "P21"]
WORDS = [
    "municipality", "village", "commune", "river", "mountain", "species", "album",
    "film", "journal", "article", "scholar", "politician", "writer", "painter",
    "district", "province", "region", "republic", "kingdom", "station", "church",
    "bridge", "museum", "university", "institute", "society", "northern", "southern",
    "eastern", "western", "central", "upper", "lower", "national", "historic",
]
DESCS = [
    "municipality in France", "village in Poland", "human settlement in Germany",
    "scientific article published in 2018", "species of insect", "commune in Italy",
    "wikimedia disambiguation page", "association football player", "river in Russia",
    "mountain in Switzerland", "taxon of flowering plants", "railway station in Japan",
]
SN_HASHES = [f"{i:040x}" for i in range(1000, 1120)]


def make_entity(rng: Lcg, qid: int, entropy_mode: int) -> bytes:
    """Identical to open-lf-seq-wire/gen_corpora.py for cross-probe comparability."""
    n_langs = rng.rand_int(6, 12)
    base_name = f"{rng.pick(WORDS).title()} {rng.pick(WORDS)}"
    if rng.rand_int(0, 3) == 0:
        base_name += f" {rng.rand_int(1, 99)}"
    labels = {}
    descriptions = {}
    for idx in range(n_langs):
        lang = LANGS[idx % len(LANGS)]
        val = base_name if entropy_mode < 2 else f"{base_name}-{rng.rand_int(100, 9999)}"
        labels[lang] = {"language": lang, "value": val}
        descriptions[lang] = {"language": lang, "value": rng.pick(DESCS)}
    claims = {}
    n_props = rng.rand_int(4, 7)
    for idx in range(n_props):
        prop = PROPS[idx % len(PROPS)]
        target_q = rng.rand_int(1, 20000)
        if entropy_mode == 0:
            h = rng.pick(SN_HASHES)
        elif entropy_mode == 1:
            h = f"{rng.next_u64():016x}{rng.next_u64():016x}{rng.next_u64():08x}"
        else:
            h = f"{rng.next_u64():016x}{rng.next_u64():016x}{rng.next_u64():016x}"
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


def build_raw(seed: int, n_blocks: int, entropy_mode: int) -> bytes:
    rng = Lcg(seed)
    chunks = []
    total = 0
    qid = 10000
    target_bytes = n_blocks * 900_000
    while total < target_bytes:
        line = make_entity(rng, qid, entropy_mode)
        chunks.append(line)
        total += len(line)
        qid += 1
    return b"".join(chunks)


def build_keyed_raw(seed: int, n_blocks: int, hex_words: int) -> bytes:
    """Structured keyed records hitting r/n ~ 0.08 (hex_words=0) or ~ 0.13 (hex_words=2)."""
    rng = Lcg(seed)
    chunks = []
    total = 0
    rec_id = 1
    target_bytes = n_blocks * 900_000
    while total < target_bytes:
        tok = "".join(f"{rng.next_u64():016x}" for _ in range(hex_words))
        line = (
            f'{{"id":"R{rec_id:08d}","kind":"{rng.pick(PROPS)}","lang":"{rng.pick(LANGS)}",'
            f'"label":"{rng.pick(WORDS)} {rng.pick(WORDS)}","desc":"{rng.pick(DESCS)}",'
            f'"tag":"{tok}","v":{rng.rand_int(1, 5000)}}}\n'
        ).encode("ascii")
        chunks.append(line)
        total += len(line)
        rec_id += 1
    return b"".join(chunks)


def build_text_raw(seed: int, n_blocks: int) -> bytes:
    rng = Lcg(seed)
    vocab = [
        "the", "of", "and", "to", "in", "a", "is", "that", "for", "it",
        "as", "was", "with", "be", "by", "on", "not", "he", "this", "are",
        "or", "his", "from", "at", "which", "but", "have", "an", "had", "they",
        "you", "were", "their", "one", "all", "we", "can", "her", "has", "there",
        "been", "if", "more", "when", "will", "would", "decoder", "buffer", "stream", "block",
        "permutation", "interval", "memory", "cache", "latency", "throughput", "sequential",
        "backward", "forward", "anchor", "segment", "algorithm", "construction", "wiring",
        "induction", "table", "stride", "prefix", "suffix", "alphabet", "symbol",
        "entropy", "compressed", "output", "verified",
    ]
    chunks = []
    total = 0
    target_bytes = n_blocks * 900_000
    while total < target_bytes:
        n_words = rng.rand_int(8, 22)
        sent = " ".join(rng.pick(vocab) for _ in range(n_words))
        line = f"{sent} ({rng.rand_int(1, 99999)}).\n".encode("ascii")
        chunks.append(line)
        total += len(line)
    return b"".join(chunks)


def build_runs_raw(seed: int, n_blocks: int) -> bytes:
    rng = Lcg(seed)
    out = bytearray()
    target = n_blocks * 900_000
    while len(out) < target:
        b = rng.rand_int(0, 15) + 65
        run_len = rng.rand_int(4, 240)
        out.extend(bytes([b]) * min(run_len, target - len(out)))
    return bytes(out)


def build_random_raw(seed: int, n_blocks: int) -> bytes:
    rng = Lcg(seed)
    target = n_blocks * 900_000
    out = bytearray(target)
    i = 0
    while i + 8 <= target:
        out[i : i + 8] = rng.next_u64().to_bytes(8, "little")
        i += 8
    while i < target:
        out[i] = rng.next_u64() & 0xFF
        i += 1
    return bytes(out)


def collect_repo_files(repo_root: str, patterns: list[str], max_bytes: int) -> bytes:
    paths = []
    for pat in patterns:
        paths.extend(glob.glob(os.path.join(repo_root, pat), recursive=True))
    paths = sorted(set(p for p in paths if os.path.isfile(p)))
    buf = bytearray()
    for p in paths:
        if len(buf) >= max_bytes:
            break
        with open(p, "rb") as f:
            buf.extend(f.read())
    return bytes(buf[:max_bytes])


def write_fixture(path: str, data: bytes):
    with open(path, "wb") as f:
        f.write(data)
    h = hashlib.sha256(data).hexdigest()
    dec = bz2.decompress(data)
    dh = hashlib.sha256(dec).hexdigest()
    print(
        f"{os.path.basename(path):26s}: comp={len(data):8d} raw={len(dec):9d} "
        f"ratio={len(dec) / len(data):5.2f}x comp_sha256={h[:16]} raw_sha256={dh[:16]}"
    )


def main():
    out_dir = sys.argv[1] if len(sys.argv) > 1 else "target/openlf-decoupled-corpora"
    repo_root = os.path.abspath(os.path.join(os.path.dirname(__file__), "../../.."))
    os.makedirs(out_dir, exist_ok=True)

    # 1. Exact open-lf-seq-wire primary & guard fixtures
    raw_low = build_raw(0x1001, 16, 0)
    write_fixture(os.path.join(out_dir, "open_low_rn.bz2"), bz2.compress(raw_low, compresslevel=9))

    parts = []
    step = len(raw_low) // 16
    for i in range(16):
        chunk = raw_low[i * step : (i + 1) * step if i < 15 else len(raw_low)]
        parts.append(bz2.compress(chunk, compresslevel=9))
        parts.append(bz2.compress(f'{{"flush":{i},"ok":true}}\n'.encode("ascii"), compresslevel=9))
    write_fixture(os.path.join(out_dir, "open_low_rn_runts.bz2"), b"".join(parts))

    raw_mid = build_raw(0x2002, 16, 1)
    write_fixture(os.path.join(out_dir, "open_mid_rn.bz2"), bz2.compress(raw_mid, compresslevel=9))

    raw_dense = build_raw(0x3003, 12, 2)
    write_fixture(os.path.join(out_dir, "open_dense_rn.bz2"), bz2.compress(raw_dense, compresslevel=9))

    raw_text = build_text_raw(0x4004, 8)
    write_fixture(os.path.join(out_dir, "text_guard.bz2"), bz2.compress(raw_text, compresslevel=9))

    # 2. Additional structured Open-regime & non-Open guards
    raw_k08 = build_keyed_raw(0x5005, 12, 0)
    write_fixture(os.path.join(out_dir, "keyed_r08.bz2"), bz2.compress(raw_k08, compresslevel=9))

    raw_k13 = build_keyed_raw(0x6006, 12, 1)
    write_fixture(os.path.join(out_dir, "keyed_r13.bz2"), bz2.compress(raw_k13, compresslevel=9))

    raw_runs = build_runs_raw(0x7007, 6)
    write_fixture(os.path.join(out_dir, "runs_guard.bz2"), bz2.compress(raw_runs, compresslevel=9))

    raw_rand = build_random_raw(0x8008, 4)
    write_fixture(os.path.join(out_dir, "random_guard.bz2"), bz2.compress(raw_rand, compresslevel=9))

    # 3. Real repository text corpora (dense Open/Segmented crossover r/n in [0.15, 0.35))
    repo_md = collect_repo_files(repo_root, ["docs/**/*.md", "frontier/deltas/*.md"], 10 * 900_000)
    if len(repo_md) >= 900_000:
        write_fixture(os.path.join(out_dir, "repo_docs_md.bz2"), bz2.compress(repo_md, compresslevel=9))

    repo_rs = collect_repo_files(repo_root, ["src/**/*.rs", "research/**/*.rs"], 8 * 900_000)
    if len(repo_rs) >= 900_000:
        write_fixture(os.path.join(out_dir, "repo_src_rs.bz2"), bz2.compress(repo_rs, compresslevel=9))

    repo_jsonl = collect_repo_files(
        repo_root, ["frontier/**/*.jsonl", "frontier/**/*.toml", "frontier/**/*.tsv"], 6 * 900_000
    )
    if len(repo_jsonl) >= 900_000:
        write_fixture(
            os.path.join(out_dir, "repo_frontier.bz2"), bz2.compress(repo_jsonl, compresslevel=9)
        )


if __name__ == "__main__":
    main()
