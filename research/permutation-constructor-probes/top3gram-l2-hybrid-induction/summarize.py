#!/usr/bin/env python3
"""Independent verifier and summary generator for top3gram-l2-hybrid-induction raw TSVs."""

import csv
import hashlib
import statistics
from pathlib import Path

DATA = Path(__file__).resolve().parent / "data"


def load_tsv(path: Path):
    rows = []
    with path.open(newline="") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            rows.append(r)
    return rows


def summarize_file(label: str, path: Path):
    rows = load_tsv(path)
    by_key = {}
    for r in rows:
        k = (r["suite"], r["regime"])
        by_key.setdefault(k, {}).setdefault(r["arm"], []).append(r)
    print(f"\n### {label} ({path.name})")
    for (suite, regime), arms in by_key.items():
        c4_ce = [float(r["ce_cpu_ms"]) for r in arms["ctrl_open_fwd_4lane"]]
        c4_w = [float(r["ce_wall_ms"]) for r in arms["ctrl_open_fwd_4lane"]]
        c4_med = statistics.median(c4_ce)
        c4_spread = max(c4_ce) / max(min(c4_ce), 1e-9)
        c4_w_spread = max(c4_w) / max(min(c4_w), 1e-9)
        valid = "VALID" if c4_spread <= 1.25 else "VOID"
        v4_c = [float(r["c_cpu_ms"]) for r in arms["v4d_endpoint_direct7"]] if "v4d_endpoint_direct7" in arms else []
        v4_med = statistics.median(v4_c) if v4_c else 0.0
        v4_min = min(v4_c) if v4_c else 0.0
        v2_c = [float(r["c_cpu_ms"]) for r in arms["v2_back_trie_mlp4"]] if "v2_back_trie_mlp4" in arms else []
        v2_med = statistics.median(v2_c) if v2_c else 0.0
        print(f"- {suite} [{regime}]: cpu_spread={c4_spread:.4f} ({valid}), wall_spread={c4_w_spread:.4f}")
        for arm, rs in arms.items():
            cs = [float(r["c_cpu_ms"]) for r in rs]
            es = [float(r["e_cpu_ms"]) for r in rs]
            ces = [float(r["ce_cpu_ms"]) for r in rs]
            c_med = statistics.median(cs)
            e_med = statistics.median(es)
            ce_med = statistics.median(ces)
            r_v4 = c_med / v4_med if v4_med > 0 else 0.0
            r_v2 = c_med / v2_med if v2_med > 0 else 0.0
            r_c4 = ce_med / c4_med if c4_med > 0 else 0.0
            zo = max(cs) < v4_min if v4_min > 0 else False
            gap = v4_min - max(cs) if v4_min > 0 else 0.0
            print(
                f"  {arm:22s} C={c_med:7.2f} [{min(cs):6.2f}..{max(cs):6.2f}] E={e_med:6.2f} CE={ce_med:7.2f} "
                f"C/v4d={r_v4:.4f} (zo={str(zo):5s} gap={gap:6.2f}) C/v2={r_v2:.4f} CE/c4={r_c4:.4f}"
            )


def write_manifest():
    files = sorted(
        p for p in DATA.iterdir() if p.is_file() and p.name != "MANIFEST.sha256"
    )
    lines = []
    for p in files:
        h = hashlib.sha256(p.read_bytes()).hexdigest()
        lines.append(f"{h}  {p.name}")
    manifest = DATA / "MANIFEST.sha256"
    manifest.write_text("\n".join(lines) + "\n")
    print(f"\nWrote {manifest} ({len(lines)} files)")


def main():
    for label, name in [
        ("Stage 2 Heldout Baseline", "heldout_base.tsv"),
        ("Stage 2 Heldout JCC-32B", "heldout_jcc32.tsv"),
        ("Stage 2 Heldout Native", "heldout_native.tsv"),
        ("Stage 3 Guards Baseline", "guards_base.tsv"),
        ("Stage 3 Guards JCC-32B", "guards_jcc32.tsv"),
        ("Stage 3 Guards Native", "guards_native.tsv"),
    ]:
        p = DATA / name
        if p.exists():
            summarize_file(label, p)
    write_manifest()


if __name__ == "__main__":
    main()
