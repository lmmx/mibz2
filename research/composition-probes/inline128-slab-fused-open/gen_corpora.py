#!/usr/bin/env python3
"""Generate deterministic real bzip2 level-9 corpora for inline128-slab-fused-open."""
import bz2
import glob
import hashlib
import random
import sys
from pathlib import Path


def make_open_low_rn(target_bytes: int, seed: int) -> bytes:
    """Wikidata-like structured JSON entity stream (r/n ~ 0.06-0.09, Open outright)."""
    rng = random.Random(seed)
    langs = ["en", "de", "fr", "es", "it", "pt", "nl", "pl", "sv", "ru", "ja", "zh"]
    props = ["P31", "P279", "P17", "P131", "P625", "P569", "P570", "P106", "P18", "P856", "P214", "P227"]
    types = ["Q5", "Q515", "Q486972", "Q16521", "Q11424", "Q482994", "Q532", "Q41176"]
    words = [
        "municipality", "commune", "village", "district", "province", "region",
        "scientist", "writer", "politician", "composer", "painter", "historian",
        "species", "genus", "family", "asteroid", "galaxy", "protein", "gene",
        "university", "institute", "journal", "station", "river", "mountain",
    ]
    out = bytearray()
    qid = 100000
    while len(out) < target_bytes:
        qid += rng.randint(1, 37)
        t = rng.choice(types)
        w1 = rng.choice(words)
        w2 = rng.choice(words)
        yr = rng.randint(1850, 2026)
        mo = rng.randint(1, 12)
        dy = rng.randint(1, 28)
        rec = [
            f'{{"type":"item","id":"Q{qid}","labels":{{',
            ",".join(
                f'"{lg}":{{"language":"{lg}","value":"Entity Q{qid} {w1}"}}'
                for lg in langs[: rng.randint(5, 10)]
            ),
            '},"descriptions":{',
            ",".join(
                f'"{lg}":{{"language":"{lg}","value":"{w1} in {w2} ({yr})"}}'
                for lg in langs[: rng.randint(4, 8)]
            ),
            '},"claims":{',
            f'"P31":[{{"mainsnak":{{"snaktype":"value","property":"P31","datavalue":{{"value":{{"entity-type":"item","numeric-id":{t[1:]},"id":"{t}"}},"type":"wikibase-entityid"}},"datatype":"wikibase-item"}},"type":"statement","id":"Q{qid}$0001","rank":"normal"}}]',
        ]
        for p in rng.sample(props[1:], rng.randint(3, 6)):
            v = rng.randint(1, 999999)
            rec.append(
                f',"{p}":[{{"mainsnak":{{"snaktype":"value","property":"{p}","datavalue":{{"value":"+{yr:04d}-{mo:02d}-{dy:02d}T00:00:00Z/{v}","type":"string"}},"datatype":"string"}},"type":"statement","id":"Q{qid}${p}-{v:06d}","rank":"normal"}}]'
            )
        rec.append("}}\n")
        out.extend("".join(rec).encode("ascii"))
    return bytes(out[:target_bytes])


def make_open_mid_rn(target_bytes: int, seed: int) -> bytes:
    """Wikidata-like structured JSON with richer varying values (r/n ~ 0.11-0.14, mid Open)."""
    rng = random.Random(seed)
    vocab = [
        "algorithm", "bandwidth", "compression", "decoder", "entropy", "frontier",
        "granularity", "hierarchy", "induction", "kernel", "locality", "memory",
        "network", "offset", "permutation", "queue", "register", "segment",
        "throughput", "vector", "window", "anchor", "boundary", "cache",
        "dictionary", "endpoint", "flush", "guard", "header", "interval",
        "jump", "latency", "matrix", "node", "order", "prefix", "quotient",
        "record", "slab", "table", "union", "value", "width", "yield", "zone",
        "alpha", "beta", "gamma", "delta", "epsilon", "lambda", "sigma", "omega",
    ]
    props = ["P31", "P279", "P17", "P131", "P106", "P214"]
    out = bytearray()
    idx = 10000
    while len(out) < target_bytes:
        idx += rng.randint(1, 13)
        k1, k2, k3 = rng.choices(vocab, k=3)
        p = rng.choice(props)
        d1 = " ".join(rng.choices(vocab, k=rng.randint(3, 6)))
        d2 = " ".join(rng.choices(vocab, k=rng.randint(3, 5)))
        yr = rng.randint(1900, 2026)
        line = (
            f'{{"type":"item","id":"Q{idx}","property":"{p}","rank":"normal",'
            f'"en":{{"language":"en","value":"{k1} {d1}"}},'
            f'"de":{{"language":"de","value":"{k2} {d2} ({yr})"}},'
            f'"fr":{{"language":"fr","value":"{k3} {k1} {yr}"}},'
            f'"mainsnak":{{"snaktype":"value","datatype":"wikibase-item","datavalue":{{"type":"string","value":"Q{idx}-{k2}-{rng.randint(100,999)}"}}}}}}\n'
        )
        out.extend(line.encode("ascii"))
    return bytes(out[:target_bytes])


def make_open_dense_rn(target_bytes: int, seed: int) -> bytes:
    """Denser structured JSON/records in the Open dense band (r/n ~ 0.15-0.19)."""
    rng = random.Random(seed)
    vocab = [
        "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel",
        "india", "juliet", "kilo", "lima", "mike", "november", "oscar", "papa",
        "quebec", "romeo", "sierra", "tango", "uniform", "victor", "whiskey", "xray",
        "north", "south", "east", "west", "upper", "lower", "prime", "dense",
    ]
    out = bytearray()
    i = 0
    while len(out) < target_bytes:
        i += 1
        s1 = " ".join(rng.choices(vocab, k=rng.randint(3, 6)))
        s2 = " ".join(rng.choices(vocab, k=rng.randint(2, 5)))
        line = (
            f'{{"type":"entry","id":"E{i:06d}","category":"{rng.choice(vocab)}",'
            f'"title":"{s1}","summary":"{s2}","status":"active","score":{rng.randint(10,999)}}}\n'
        )
        out.extend(line.encode("ascii"))
    return bytes(out[:target_bytes])


def make_real_repo_open(repo_root: Path) -> bytes:
    """Real repository TSV data tables (non-synthetic real-world benchmark)."""
    out = bytearray()
    for p in sorted(glob.glob(str(repo_root / "research/**/*.tsv"), recursive=True)):
        fp = Path(p)
        if fp.is_file():
            out.extend(fp.read_bytes())
    return bytes(out)


def make_guard_text(repo_root: Path) -> bytes:
    """Real repository markdown prose (non-Open text guard, r/n >= 0.22)."""
    out = bytearray()
    for p in sorted(glob.glob(str(repo_root / "docs/**/*.md"), recursive=True)):
        fp = Path(p)
        if fp.is_file():
            out.extend(fp.read_bytes())
            if len(out) >= 6 * 1024 * 1024:
                return bytes(out[: 6 * 1024 * 1024])
    return bytes(out)


def make_guard_runs(target_bytes: int, seed: int) -> bytes:
    """Open-admitted structured blocks with heavy RLE1 runs (shift > 0 expansion stress)."""
    rng = random.Random(seed)
    tags = ["HEADER", "PAYLOAD", "FOOTER", "MARKER"]
    out = bytearray()
    i = 0
    while len(out) < target_bytes:
        i += 1
        tag = rng.choice(tags)
        pad_c = rng.choice(b"0=-_*")
        pad_len = rng.randint(5, 45)
        line = f'{{"type":"run-record","seq":{i:06d},"tag":"{tag}","status":"ok","pad":"'
        out.extend(line.encode("ascii"))
        out.extend(bytes([pad_c]) * pad_len)
        out.extend(f'","end":"done"}}\n'.encode("ascii"))
    return bytes(out[:target_bytes])


def make_guard_onebyte(target_bytes: int) -> bytes:
    """Constant-byte blocks (16-segment RLE1 phase-rotation stress)."""
    return b"A" * target_bytes


def make_guard_rle_adv(target_bytes: int, seed: int) -> bytes:
    """Open-admitted corpus with ultra-dense 4-byte RLE1 runs forcing frequent anchor straddles."""
    rng = random.Random(seed)
    chars = b"ABCD"
    out = bytearray()
    i = 0
    while len(out) < target_bytes:
        i += 1
        c1 = rng.choice(chars)
        c2 = rng.choice(chars)
        r1 = rng.choice([4, 4, 5, 6, 8, 12])
        r2 = rng.choice([4, 4, 5, 7])
        out.extend(f'{{"key":"K{i%256:03d}","a":"'.encode("ascii"))
        out.extend(bytes([c1]) * r1)
        out.extend(b'","b":"')
        out.extend(bytes([c2]) * r2)
        out.extend(b'","ok":true}\n')
    return bytes(out[:target_bytes])


def make_guard_records(target_bytes: int, seed: int) -> bytes:
    """Open-admitted fixed-width structured records."""
    rng = random.Random(seed)
    states = ["OK  ", "WARN", "ERR ", "INFO", "WAIT", "DONE"]
    nodes = ["node-a01", "node-b02", "node-c03", "node-d04", "node-e05", "node-f06"]
    out = bytearray()
    i = 0
    while len(out) < target_bytes:
        i += 1
        rec = (
            f"REC{i:08d} {rng.choice(nodes)} {rng.choice(states)} "
            f"ts=2026-12-02T{(i%24):02d}:{(i%60):02d}:{(i%60):02d}Z "
            f"lat={rng.randint(100,9999):04d}us code={i%17:02x}\n"
        )
        out.extend(rec.encode("ascii"))
    return bytes(out[:target_bytes])


def make_guard_random(target_bytes: int, seed: int) -> bytes:
    """High-entropy incompressible blocks (non-Open guard)."""
    rng = random.Random(seed)
    return rng.randbytes(target_bytes)


def main() -> None:
    out_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(".corpora")
    out_dir.mkdir(parents=True, exist_ok=True)
    repo_root = Path(__file__).resolve().parents[3]

    specs = [
        ("open_low_rn", lambda: make_open_low_rn(12 * 1024 * 1024, 0x20261202)),
        ("open_mid_rn", lambda: make_open_mid_rn(12 * 1024 * 1024, 0x20261203)),
        ("open_dense_rn", lambda: make_open_dense_rn(9 * 1024 * 1024, 0x20261204)),
        ("real_repo_open", lambda: make_real_repo_open(repo_root)),
        ("guard_text", lambda: make_guard_text(repo_root)),
        ("guard_runs", lambda: make_guard_runs(8 * 1024 * 1024, 0x20261205)),
        ("guard_onebyte", lambda: make_guard_onebyte(4 * 1024 * 1024)),
        ("guard_rle_adv", lambda: make_guard_rle_adv(6 * 1024 * 1024, 0x20261206)),
        ("guard_records", lambda: make_guard_records(6 * 1024 * 1024, 0x20261207)),
        ("guard_random", lambda: make_guard_random(3 * 1024 * 1024, 0x20261208)),
    ]

    manifest_lines = ["corpus\traw_bytes\tbz2_bytes\traw_sha256\tbz2_sha256\n"]
    for name, fn in specs:
        raw = fn()
        comp = bz2.compress(raw, compresslevel=9)
        dst = out_dir / f"{name}.bz2"
        dst.write_bytes(comp)
        r_sha = hashlib.sha256(raw).hexdigest()
        c_sha = hashlib.sha256(comp).hexdigest()
        manifest_lines.append(f"{name}\t{len(raw)}\t{len(comp)}\t{r_sha}\t{c_sha}\n")
        print(f"{name:16s} raw={len(raw):10d} bz2={len(comp):10d} sha256={c_sha[:16]}")

    (out_dir / "corpora_manifest.tsv").write_text("".join(manifest_lines))


if __name__ == "__main__":
    main()
