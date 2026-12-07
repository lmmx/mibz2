#!/usr/bin/env python3
"""Generate deterministic guard corpora (text, runs, random, records) and print SHA-256."""
import bz2
import hashlib
import random
import sys
from pathlib import Path


def write_bz2(path: Path, raw: bytes) -> str:
    comp = bz2.compress(raw, compresslevel=9)
    path.write_bytes(comp)
    h = hashlib.sha256(comp).hexdigest()
    print(f"{h}  {path.name}  raw={len(raw)}  bz2={len(comp)}")
    return h


def main() -> None:
    out_dir = Path(sys.argv[1])
    out_dir.mkdir(parents=True, exist_ok=True)
    repo = Path(sys.argv[2])

    # 1. guard_text: real markdown/source prose from repo (dense non-Open regime)
    md_files = sorted(repo.glob("docs/**/*.md"))[:120]
    rs_files = sorted(repo.glob("src/**/*.rs"))
    text_buf = bytearray()
    for p in md_files + rs_files:
        text_buf.extend(p.read_bytes())
        text_buf.extend(b"\n")
        if len(text_buf) >= 12 * 1024 * 1024:
            break
    while len(text_buf) < 6 * 1024 * 1024:
        text_buf.extend(text_buf[: 6 * 1024 * 1024 - len(text_buf)])
    write_bz2(out_dir / "guard_text.bz2", bytes(text_buf[: 8 * 1024 * 1024]))

    # 2. guard_runs: long-run Open regime (zero/run-heavy blocks)
    rng = random.Random(20261202)
    runs_buf = bytearray()
    alphabet = b"ABCDEFGH01234567"
    while len(runs_buf) < 8 * 1024 * 1024:
        ch = alphabet[rng.randrange(len(alphabet))]
        run_len = rng.choice([64, 128, 256, 512, 1024, 4096])
        runs_buf.extend(bytes([ch]) * run_len)
    write_bz2(out_dir / "guard_runs.bz2", bytes(runs_buf[: 8 * 1024 * 1024]))

    # 3. guard_random: incompressible random bytes (non-Open fallback)
    rng2 = random.Random(20261203)
    write_bz2(out_dir / "guard_random.bz2", rng2.randbytes(4 * 1024 * 1024))

    # 4. guard_records: structured JSON-like records (mixed/Open regime)
    rng3 = random.Random(20261204)
    langs = ["en", "de", "fr", "es", "ja", "zh", "ru", "it", "pt", "nl"]
    keys = ["label", "description", "alias", "claim", "snak", "datatype"]
    rec_buf = bytearray()
    i = 0
    while len(rec_buf) < 8 * 1024 * 1024:
        lang = langs[i % len(langs)]
        key = keys[(i * 7) % len(keys)]
        qid = 100000 + (rng3.randrange(50000))
        val = f"item_{qid % 997}_{lang}_{key}"
        line = (
            f'{{"id":"Q{qid}","type":"item","{key}":{{"{lang}":{{"language":"{lang}",'
            f'"value":"{val}"}}}},"rank":"normal","hash":"{qid:08x}"}}\n'
        )
        rec_buf.extend(line.encode("ascii"))
        i += 1
    write_bz2(out_dir / "guard_records.bz2", bytes(rec_buf[: 8 * 1024 * 1024]))


if __name__ == "__main__":
    main()
