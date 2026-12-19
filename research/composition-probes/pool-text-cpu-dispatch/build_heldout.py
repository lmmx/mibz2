#!/usr/bin/env python3
"""Build genuinely held-out corpora (not used to tune any threshold) for Phase 2/3 validation."""
import bz2
import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(sys.argv[1])
OUT.mkdir(parents=True, exist_ok=True)

def write_bz2(name: str, raw: bytes, level: int = 9, concat: int = 1) -> dict:
    comp = bz2.compress(raw, compresslevel=level)
    if concat > 1:
        comp = comp * concat
    path = OUT / f"{name}.bz2"
    path.write_bytes(comp)
    return {
        "name": name,
        "path": str(path),
        "level": level,
        "concat": concat,
        "comp_bytes": len(comp),
        "raw_bytes": len(raw) * concat,
        "ratio": round((len(raw) * concat) / max(len(comp), 1), 3),
        "comp_sha256": hashlib.sha256(comp).hexdigest()[:16],
    }

def collect_glob(patterns: list[str], max_bytes: int | None = None) -> bytes:
    files = []
    for pat in patterns:
        files.extend(ROOT.glob(pat))
    # Sort deterministically by relative path, exclude research/composition-probes/pool-text-cpu-dispatch
    seen = set()
    uniq = []
    for p in sorted(files, key=lambda x: str(x.relative_to(ROOT))):
        if p.is_file() and p not in seen and "pool-text-cpu-dispatch" not in p.parts:
            seen.add(p)
            uniq.append(p)
    buf = bytearray()
    for p in uniq:
        data = p.read_bytes()
        buf.extend(data)
        buf.append(10)
        if max_bytes and len(buf) >= max_bytes:
            break
    return bytes(buf[:max_bytes] if max_bytes else buf)

manifest = []

# 1. Real Rust source code (src + examples, ~8-10 MiB raw, single-stream and x4 multi-stream)
rs_raw = collect_glob(["src/**/*.rs", "examples/**/*.rs"], max_bytes=8_500_000)
manifest.append(write_bz2("heldout_src_rs", rs_raw, level=9, concat=1))
manifest.append(write_bz2("heldout_src_rs_x4", rs_raw, level=9, concat=4))

# 2. Real technical prose / markdown documentation (docs + frontier/deltas, ~15 MiB raw)
md_raw = collect_glob(["docs/**/*.md", "frontier/deltas/**/*.md"], max_bytes=15_000_000)
manifest.append(write_bz2("heldout_docs_md", md_raw, level=9, concat=1))

# 3. Real Python + TOML + JSON repository files (~8 MiB raw)
py_raw = collect_glob(["bench/**/*.py", "python/**/*.py", "frontier/**/*.toml", "bench/**/*.json"], max_bytes=8_000_000)
manifest.append(write_bz2("heldout_py_toml", py_raw, level=9, concat=1))

# 4. Deterministic pseudo-random (incompressible, Column/Segmented, ~7.2 MiB = 8 blocks)
rng = 0x517cc1b727220a95
rand_buf = bytearray(7_200_000)
for i in range(0, len(rand_buf), 8):
    rng ^= (rng << 13) & 0xFFFFFFFFFFFFFFFF
    rng ^= (rng >> 7)
    rng ^= (rng << 17) & 0xFFFFFFFFFFFFFFFF
    rand_buf[i:i+8] = rng.to_bytes(8, "little")
manifest.append(write_bz2("heldout_random", bytes(rand_buf), level=9, concat=1))

# 5. Structured repetitive JSON records (OpenCells-friendly, non-Wikidata, ~18 MiB raw = ~20 blocks)
rows = []
for i in range(120_000):
    rows.append(
        f'{{"id":"Q{100000 + (i % 5000)}","type":"item","lang":"en","rev":{i // 37},'
        f'"claims":{{"P31":[{{"snaktype":"value","property":"P31","datavalue":{{"value":{{"id":"Q{5 + (i % 19)}"}},"type":"wikibase-entityid"}}}}]}}}}\n'
    )
json_struct = "".join(rows).encode("utf-8")
manifest.append(write_bz2("heldout_json_struct", json_struct, level=9, concat=1))
manifest.append(write_bz2("heldout_json_struct_x4", json_struct, level=9, concat=4))

# 6. Repetitive runs / pattern / onebyte (degenerate & RLE-heavy)
runs_buf = bytearray()
for i in range(40_000):
    ch = 65 + (i % 26)
    runs_buf.extend(bytes([ch]) * (10 + (i % 250)))
manifest.append(write_bz2("heldout_runs", bytes(runs_buf), level=9, concat=1))

onebyte_buf = b"A" * 5_000_000
manifest.append(write_bz2("heldout_onebyte", onebyte_buf, level=9, concat=1))

# 7. Level-1 (-1, 100 KB blocks) text (~8.5 MiB -> ~85 blocks of 100 KB)
manifest.append(write_bz2("heldout_level1_rs", rs_raw, level=1, concat=1))

# 8. Small files: 1-block, 2-block, 4-block Rust source
manifest.append(write_bz2("heldout_small_1blk", rs_raw[:850_000], level=9, concat=1))
manifest.append(write_bz2("heldout_small_2blk", rs_raw[:1_750_000], level=9, concat=1))
manifest.append(write_bz2("heldout_small_4blk", rs_raw[:3_550_000], level=9, concat=1))

# 9. Mixed real multi-stream (structured JSON + Rust source + Markdown + random)
mixed_comp = (
    (OUT / "heldout_json_struct.bz2").read_bytes()
    + (OUT / "heldout_src_rs.bz2").read_bytes()
    + (OUT / "heldout_docs_md.bz2").read_bytes()
    + (OUT / "heldout_random.bz2").read_bytes()
)
mixed_path = OUT / "heldout_mixed.bz2"
mixed_path.write_bytes(mixed_comp)
manifest.append({
    "name": "heldout_mixed",
    "path": str(mixed_path),
    "level": 9,
    "concat": 1,
    "comp_bytes": len(mixed_comp),
    "raw_bytes": len(json_struct) + len(rs_raw) + len(md_raw) + len(rand_buf),
    "ratio": round((len(json_struct) + len(rs_raw) + len(md_raw) + len(rand_buf)) / len(mixed_comp), 3),
    "comp_sha256": hashlib.sha256(mixed_comp).hexdigest()[:16],
})

(OUT / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
for m in manifest:
    print(f"{m['name']:<24} comp={m['comp_bytes']:>10,} B  raw={m['raw_bytes']:>11,} B  ratio={m['ratio']:>6.2f}x")
